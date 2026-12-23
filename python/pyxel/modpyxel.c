// `_pyxel`: MicroPython bindings for Pyxel's Rust core on M5Stack Tab5.
//
// The Python-facing API (`import pyxel`) is the frozen modules/pyxel.py, which
// re-exports the hot drawing/input functions from here unchanged and wraps the
// rest (keyword arguments, images/sounds/colors objects, math helpers).
//
// pyxel.run(update, draw): the Rust main loop calls back into C; each callback
// runs the Python function under nlr_push so an exception never unwinds through
// Rust frames. The exception is kept, the loop is asked to quit, and it is
// re-raised once pyxel_c_run() has returned.
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "py/runtime.h"
#include "py/obj.h"
#include "py/objstr.h"
#include "py/mphal.h"

#include "tab5_pyxel.h"
#include "pyxel_c_ext.h"

void pyxel_vfs_bridge_register(void);

static bool s_board_ready;
static bool s_inited;

enum { RS_UPDATE, RS_DRAW, RS_EXC, RS_N };
MP_REGISTER_ROOT_POINTER(mp_obj_t pyxel_run_state[3]);

#define RUN_STATE(i) (MP_STATE_VM(pyxel_run_state)[i])

static void need_init(void) {
    if (!s_inited) {
        mp_raise_msg(&mp_type_RuntimeError, MP_ERROR_TEXT("call pyxel.init() first"));
    }
}

static void check_ok(bool ok) {
    if (!ok) {
        const char *e = pyxel_c_last_error();
        mp_raise_msg_varg(&mp_type_ValueError, MP_ERROR_TEXT("%s"), e ? e : "pyxel error");
    }
}

static inline float F(mp_obj_t o) {
    return (float)mp_obj_get_float(o);
}
static inline uint8_t C(mp_obj_t o) {
    return (uint8_t)mp_obj_get_int(o);
}
static inline uint32_t K(mp_obj_t o) {
    return (uint32_t)mp_obj_get_int_truncated(o);
}
// The same for btn, btnp and btnr: Pyxel would stop (not only the game) if it
// got an axis or a position.
static inline uint32_t button(mp_obj_t o) {
    uint32_t k = K(o);
    if (k >= 0x50000100 && (k & 0xff) < (k < 0x50000200 ? 4 : 6)) {
        mp_raise_ValueError(MP_ERROR_TEXT("key must be a non-analog key"));
    }
    return k;
}

// A path from pyxel.py ("/mp/<MicroPython path>") for the Rust core.
static const char *bridge_path(mp_obj_t o) {
    const char *p = mp_obj_str_get_str(o);
#ifndef ESP_PLATFORM
    // Host test (MicroPython unix port): "/mp/x" -> "$PYXEL_FAKEROOT/x".
    static char buf[1024];
    const char *root = getenv("PYXEL_FAKEROOT");
    if (strncmp(p, "/mp/", 4) == 0) {
        snprintf(buf, sizeof buf, "%s%s", root ? root : "", p + 3);
        return buf;
    }
#endif
    return p;
}

const char *pyxel_bridge_path(mp_obj_t o) {
    return bridge_path(o);
}

// ---- board / system ---------------------------------------------------------

static mp_obj_t board_init(void) {
    if (!s_board_ready) {
        esp_err_t err = tab5_board_init();
        if (err != ESP_OK) {
            mp_raise_msg_varg(&mp_type_OSError, MP_ERROR_TEXT("tab5 board init failed: %d"), (int)err);
        }
        pyxel_vfs_bridge_register();
        s_board_ready = true;
    }
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_0(board_init_obj, board_init);

// init(width, height, title, fps)
// A second init in the same boot (the launcher, then a game, then the launcher
// again) drops the engine state and starts Pyxel again; the board stays up.
static bool s_running;
static mp_obj_t p_init(size_t n_args, const mp_obj_t *args) {
    if (s_running) {
        mp_raise_msg(&mp_type_RuntimeError, MP_ERROR_TEXT("pyxel.init() inside pyxel.run()"));
    }
    mp_int_t w = mp_obj_get_int(args[0]);
    mp_int_t h = mp_obj_get_int(args[1]);
    if (w < 1 || h < 1 || w > 1280 || h > 1280) {
        mp_raise_ValueError(MP_ERROR_TEXT("screen size must be 1..1280"));
    }
    const char *title = (n_args > 2 && args[2] != mp_const_none) ? mp_obj_str_get_str(args[2]) : "Pyxel";
    mp_int_t fps = (n_args > 3 && args[3] != mp_const_none) ? mp_obj_get_int(args[3]) : 30;
    board_init();
    bool ok;
    if (s_inited) {
        pyxel_c_quit();  // stops pulling audio from the old engine state
        pyxel_port_clear_exit();
        pyxel_port_set_vpad(1);
        ok = pyxel_c_reinit((uint32_t)w, (uint32_t)h, title, (uint32_t)(fps > 0 ? fps : 30));
    } else {
        ok = pyxel_c_init((uint32_t)w, (uint32_t)h, title, (uint32_t)(fps > 0 ? fps : 30));
    }
    if (!ok) {
        mp_raise_msg(&mp_type_RuntimeError, MP_ERROR_TEXT("pyxel init failed"));
    }
    s_inited = true;
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(p_init_obj, 2, 4, p_init);

static mp_obj_t p_is_init(void) {
    return mp_obj_new_bool(s_inited);
}
static MP_DEFINE_CONST_FUN_OBJ_0(p_is_init_obj, p_is_init);

typedef struct {
    bool failed;
    bool home;
} run_flags_t;

static void call_guarded(int which, run_flags_t *rf) {
    if (rf->failed) {
        return;
    }
    if (which == RS_UPDATE && pyxel_port_exit_requested()) {
        pyxel_port_clear_exit();
        rf->home = true;
        rf->failed = true;
        pyxel_c_quit();
        return;
    }
    nlr_buf_t nlr;
    if (nlr_push(&nlr) == 0) {
        mp_call_function_0(RUN_STATE(which));
        nlr_pop();
    } else {
        RUN_STATE(RS_EXC) = MP_OBJ_FROM_PTR(nlr.ret_val);
        rf->failed = true;
        pyxel_c_quit();
    }
}

static void cb_update(void *ctx) {
    call_guarded(RS_UPDATE, ctx);
}
static void cb_draw(void *ctx) {
    call_guarded(RS_DRAW, ctx);
}

// run(update, draw) -> True if left with HOME, False after pyxel.quit()
static mp_obj_t p_run(mp_obj_t update, mp_obj_t draw) {
    need_init();
    if (!mp_obj_is_callable(update) || !mp_obj_is_callable(draw)) {
        mp_raise_TypeError(MP_ERROR_TEXT("update and draw must be callable"));
    }
    RUN_STATE(RS_UPDATE) = update;
    RUN_STATE(RS_DRAW) = draw;
    RUN_STATE(RS_EXC) = MP_OBJ_NULL;
    run_flags_t rf = { 0 };
    s_running = true;
    pyxel_c_run(cb_update, cb_draw, &rf);
    s_running = false;
    mp_obj_t exc = RUN_STATE(RS_EXC);
    RUN_STATE(RS_UPDATE) = MP_OBJ_NULL;
    RUN_STATE(RS_DRAW) = MP_OBJ_NULL;
    RUN_STATE(RS_EXC) = MP_OBJ_NULL;
    if (exc != MP_OBJ_NULL) {
        nlr_raise(exc);
    }
    return mp_obj_new_bool(rf.home);
}
static MP_DEFINE_CONST_FUN_OBJ_2(p_run_obj, p_run);

// flip() -> True when HOME was held (the game should end)
static mp_obj_t p_flip(void) {
    need_init();
    pyxel_c_flip();
    if (pyxel_port_exit_requested()) {
        pyxel_port_clear_exit();
        return mp_const_true;
    }
    return mp_const_false;
}
static MP_DEFINE_CONST_FUN_OBJ_0(p_flip_obj, p_flip);

static mp_obj_t p_quit(void) {
    if (s_inited) {
        pyxel_c_quit();
    }
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_0(p_quit_obj, p_quit);

static mp_obj_t p_exit_requested(void) {
    return mp_obj_new_bool(pyxel_port_exit_requested());
}
static MP_DEFINE_CONST_FUN_OBJ_0(p_exit_requested_obj, p_exit_requested);

static mp_obj_t p_clear_exit(void) {
    pyxel_port_clear_exit();
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_0(p_clear_exit_obj, p_clear_exit);

#define GETTER(name, expr) \
    static mp_obj_t p_##name(void) { need_init(); return mp_obj_new_int(expr); } \
    static MP_DEFINE_CONST_FUN_OBJ_0(p_##name##_obj, p_##name);
GETTER(width, pyxel_c_width())
GETTER(height, pyxel_c_height())
GETTER(frame_count, pyxel_c_frame_count())
GETTER(mouse_x, pyxel_c_mouse_x())
GETTER(mouse_y, pyxel_c_mouse_y())

static mp_obj_t p_vpad(mp_obj_t mode) {
    pyxel_port_set_vpad(mp_obj_get_int(mode));
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_1(p_vpad_obj, p_vpad);

static mp_obj_t p_volume(size_t n_args, const mp_obj_t *args) {
    board_init();
    if (n_args > 0) {
        tab5_board_audio_volume(mp_obj_get_int(args[0]));
    }
    return mp_obj_new_int(tab5_board_audio_get_volume());
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(p_volume_obj, 0, 1, p_volume);

static mp_obj_t p_board_info(void) {
    board_init();
    mp_obj_t t[3] = {
        mp_obj_new_str_from_cstr(tab5_board_boot_info()),
        mp_obj_new_str_from_cstr(tab5_board_power_info()),
        mp_obj_new_str_from_cstr((char[]){ pyxel_port_present_mode(), 0 }),
    };
    return mp_obj_new_tuple(3, t);
}
static MP_DEFINE_CONST_FUN_OBJ_0(p_board_info_obj, p_board_info);

// (previous boot info, previous power info): how the last boot ended.
static mp_obj_t p_prev_boot(void) {
    board_init();
    mp_obj_t t[2] = {
        mp_obj_new_str_from_cstr(tab5_board_prev_boot_info()),
        mp_obj_new_str_from_cstr(tab5_board_prev_power_info()),
    };
    return mp_obj_new_tuple(2, t);
}
static MP_DEFINE_CONST_FUN_OBJ_0(p_prev_boot_obj, p_prev_boot);

// ---- drawing ------------------------------------------------------------------

static mp_obj_t p_cls(mp_obj_t col) {
    need_init();
    pyxel_c_cls(C(col));
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_1(p_cls_obj, p_cls);

static mp_obj_t p_pset(mp_obj_t x, mp_obj_t y, mp_obj_t col) {
    need_init();
    pyxel_c_pset(F(x), F(y), C(col));
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_3(p_pset_obj, p_pset);

static mp_obj_t p_pget(mp_obj_t x, mp_obj_t y) {
    need_init();
    return MP_OBJ_NEW_SMALL_INT(pyxel_c_pget(F(x), F(y)));
}
static MP_DEFINE_CONST_FUN_OBJ_2(p_pget_obj, p_pget);

#define DRAW4(name, cfn) \
    static mp_obj_t p_##name(size_t n, const mp_obj_t *a) { \
        (void)n; need_init(); cfn(F(a[0]), F(a[1]), F(a[2]), F(a[3]), C(a[4])); return mp_const_none; } \
    static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(p_##name##_obj, 5, 5, p_##name);
DRAW4(line, pyxel_c_line)
DRAW4(rect, pyxel_c_rect)
DRAW4(rectb, pyxel_c_rectb)
DRAW4(elli, pyxel_c_elli)
DRAW4(ellib, pyxel_c_ellib)

static mp_obj_t p_circ(size_t n, const mp_obj_t *a) {
    (void)n;
    need_init();
    pyxel_c_circ(F(a[0]), F(a[1]), F(a[2]), C(a[3]));
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(p_circ_obj, 4, 4, p_circ);

static mp_obj_t p_circb(size_t n, const mp_obj_t *a) {
    (void)n;
    need_init();
    pyxel_c_circb(F(a[0]), F(a[1]), F(a[2]), C(a[3]));
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(p_circb_obj, 4, 4, p_circb);

static mp_obj_t p_tri(size_t n, const mp_obj_t *a) {
    (void)n;
    need_init();
    pyxel_c_tri(F(a[0]), F(a[1]), F(a[2]), F(a[3]), F(a[4]), F(a[5]), C(a[6]));
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(p_tri_obj, 7, 7, p_tri);

static mp_obj_t p_trib(size_t n, const mp_obj_t *a) {
    (void)n;
    need_init();
    pyxel_c_trib(F(a[0]), F(a[1]), F(a[2]), F(a[3]), F(a[4]), F(a[5]), C(a[6]));
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(p_trib_obj, 7, 7, p_trib);

static mp_obj_t p_fill(mp_obj_t x, mp_obj_t y, mp_obj_t col) {
    need_init();
    pyxel_c_fill(F(x), F(y), C(col));
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_3(p_fill_obj, p_fill);

// text(x, y, s, col, font=None)
static mp_obj_t p_text(size_t n, const mp_obj_t *a) {
    need_init();
    (void)n;
    const char *s;
    if (mp_obj_is_str(a[2])) {
        s = mp_obj_str_get_str(a[2]);
    } else {
        s = mp_obj_str_get_str(mp_obj_str_make_new(&mp_type_str, 1, 0, &a[2]));
    }
    pyxel_c_text(F(a[0]), F(a[1]), s, C(a[3]));
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(p_text_obj, 4, 5, p_text);

// camera(x, y) / camera()
static mp_obj_t p_camera(size_t n, const mp_obj_t *a) {
    need_init();
    if (n >= 2) {
        pyxel_c_camera(F(a[0]), F(a[1]), false);
    } else {
        pyxel_c_camera(0, 0, true);
    }
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(p_camera_obj, 0, 2, p_camera);

// clip(x, y, w, h) / clip()
static mp_obj_t p_clip(size_t n, const mp_obj_t *a) {
    need_init();
    if (n >= 4) {
        pyxel_c_clip(F(a[0]), F(a[1]), F(a[2]), F(a[3]), false);
    } else {
        pyxel_c_clip(0, 0, 0, 0, true);
    }
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(p_clip_obj, 0, 4, p_clip);

// pal(col1, col2) / pal()
static mp_obj_t p_pal(size_t n, const mp_obj_t *a) {
    need_init();
    if (n >= 2) {
        pyxel_c_pal(C(a[0]), C(a[1]), false);
    } else {
        pyxel_c_pal(0, 0, true);
    }
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(p_pal_obj, 0, 2, p_pal);

static mp_obj_t p_dither(mp_obj_t alpha) {
    need_init();
    pyxel_c_dither(F(alpha));
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_1(p_dither_obj, p_dither);

// An image/tilemap argument: an int or an object with an `_idx` attribute.
static uint32_t res_index(mp_obj_t o) {
    if (mp_obj_is_int(o)) {
        return (uint32_t)mp_obj_get_int(o);
    }
    mp_obj_t dest[2];
    mp_load_method_maybe(o, MP_QSTR__idx, dest);
    if (dest[0] == MP_OBJ_NULL) {
        mp_raise_TypeError(MP_ERROR_TEXT("expected an image/tilemap index"));
    }
    return (uint32_t)mp_obj_get_int(dest[0]);
}

enum { ARG_x, ARG_y, ARG_img, ARG_u, ARG_v, ARG_w, ARG_h, ARG_colkey, ARG_rotate, ARG_scale };
static const mp_arg_t blt_args[] = {
    { MP_QSTR_x, MP_ARG_REQUIRED | MP_ARG_OBJ, { .u_obj = MP_OBJ_NULL } },
    { MP_QSTR_y, MP_ARG_REQUIRED | MP_ARG_OBJ, { .u_obj = MP_OBJ_NULL } },
    { MP_QSTR_img, MP_ARG_REQUIRED | MP_ARG_OBJ, { .u_obj = MP_OBJ_NULL } },
    { MP_QSTR_u, MP_ARG_REQUIRED | MP_ARG_OBJ, { .u_obj = MP_OBJ_NULL } },
    { MP_QSTR_v, MP_ARG_REQUIRED | MP_ARG_OBJ, { .u_obj = MP_OBJ_NULL } },
    { MP_QSTR_w, MP_ARG_REQUIRED | MP_ARG_OBJ, { .u_obj = MP_OBJ_NULL } },
    { MP_QSTR_h, MP_ARG_REQUIRED | MP_ARG_OBJ, { .u_obj = MP_OBJ_NULL } },
    { MP_QSTR_colkey, MP_ARG_OBJ, { .u_obj = mp_const_none } },
    { MP_QSTR_rotate, MP_ARG_KW_ONLY | MP_ARG_OBJ, { .u_obj = mp_const_none } },
    { MP_QSTR_scale, MP_ARG_KW_ONLY | MP_ARG_OBJ, { .u_obj = mp_const_none } },
};

static mp_obj_t blt_common(bool tilemap, size_t n_args, const mp_obj_t *pos, mp_map_t *kw) {
    need_init();
    float x, y, u, v, w, h, rot = 0.0f, sc = 1.0f;
    int32_t colkey = -1;
    uint32_t idx;
    if (kw->used == 0 && n_args >= 7 && n_args <= 8) {
        // fast path: positional only
        x = F(pos[0]); y = F(pos[1]); idx = res_index(pos[2]);
        u = F(pos[3]); v = F(pos[4]); w = F(pos[5]); h = F(pos[6]);
        if (n_args == 8 && pos[7] != mp_const_none) {
            colkey = mp_obj_get_int(pos[7]);
        }
    } else {
        mp_arg_val_t a[MP_ARRAY_SIZE(blt_args)];
        mp_arg_parse_all(n_args, pos, kw, MP_ARRAY_SIZE(blt_args), blt_args, a);
        x = F(a[ARG_x].u_obj); y = F(a[ARG_y].u_obj); idx = res_index(a[ARG_img].u_obj);
        u = F(a[ARG_u].u_obj); v = F(a[ARG_v].u_obj); w = F(a[ARG_w].u_obj); h = F(a[ARG_h].u_obj);
        if (a[ARG_colkey].u_obj != mp_const_none) {
            colkey = mp_obj_get_int(a[ARG_colkey].u_obj);
        }
        if (a[ARG_rotate].u_obj != mp_const_none) {
            rot = F(a[ARG_rotate].u_obj);
        }
        if (a[ARG_scale].u_obj != mp_const_none) {
            sc = F(a[ARG_scale].u_obj);
        }
    }
    bool ok = tilemap ? pyxel_c_bltm(x, y, idx, u, v, w, h, colkey, rot, sc)
                      : pyxel_c_blt(x, y, idx, u, v, w, h, colkey, rot, sc);
    check_ok(ok);
    return mp_const_none;
}

static mp_obj_t p_blt(size_t n_args, const mp_obj_t *pos, mp_map_t *kw) {
    return blt_common(false, n_args, pos, kw);
}
static MP_DEFINE_CONST_FUN_OBJ_KW(p_blt_obj, 7, p_blt);

static mp_obj_t p_bltm(size_t n_args, const mp_obj_t *pos, mp_map_t *kw) {
    return blt_common(true, n_args, pos, kw);
}
static MP_DEFINE_CONST_FUN_OBJ_KW(p_bltm_obj, 7, p_bltm);

// ---- input --------------------------------------------------------------------

static mp_obj_t p_btn(mp_obj_t key) {
    need_init();
    return mp_obj_new_bool(pyxel_c_btn(button(key)));
}
static MP_DEFINE_CONST_FUN_OBJ_1(p_btn_obj, p_btn);

// btnp(key, hold=None, repeat=None)
static mp_obj_t p_btnp(size_t n_args, const mp_obj_t *pos, mp_map_t *kw) {
    need_init();
    if (n_args == 1 && kw->used == 0) {
        return mp_obj_new_bool(pyxel_c_btnp(button(pos[0])));
    }
    static const mp_arg_t allowed[] = {
        { MP_QSTR_key, MP_ARG_REQUIRED | MP_ARG_OBJ, { .u_obj = MP_OBJ_NULL } },
        { MP_QSTR_hold, MP_ARG_OBJ, { .u_obj = mp_const_none } },
        { MP_QSTR_repeat, MP_ARG_OBJ, { .u_obj = mp_const_none } },
    };
    mp_arg_val_t a[3];
    mp_arg_parse_all(n_args, pos, kw, 3, allowed, a);
    int hold = a[1].u_obj == mp_const_none ? 0 : mp_obj_get_int(a[1].u_obj);
    int rep = a[2].u_obj == mp_const_none ? 0 : mp_obj_get_int(a[2].u_obj);
    return mp_obj_new_bool(pyxel_c_btnp_ex(button(a[0].u_obj), hold, rep));
}
static MP_DEFINE_CONST_FUN_OBJ_KW(p_btnp_obj, 1, p_btnp);

static mp_obj_t p_btnr(mp_obj_t key) {
    need_init();
    return mp_obj_new_bool(pyxel_c_btnr(button(key)));
}
static MP_DEFINE_CONST_FUN_OBJ_1(p_btnr_obj, p_btnr);

// ---- resources ------------------------------------------------------------------

// load(path, excl_images, excl_tilemaps, excl_sounds, excl_musics); path is a
// bridge path ("/mp/sd/game/res.pyxres", see vfs_bridge.c).
static mp_obj_t p_load(size_t n, const mp_obj_t *a) {
    need_init();
    bool ex[4] = { false, false, false, false };
    for (size_t i = 1; i < n && i < 5; i++) {
        ex[i - 1] = mp_obj_is_true(a[i]);
    }
    check_ok(pyxel_c_load(bridge_path(a[0]), ex[0], ex[1], ex[2], ex[3]));
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(p_load_obj, 1, 5, p_load);

// image_set(img, x, y, [rows])
static mp_obj_t p_image_set(size_t n, const mp_obj_t *a) {
    (void)n;
    need_init();
    size_t len;
    mp_obj_t *items;
    mp_obj_get_array(a[3], &len, &items);
    const char **rows = m_new(const char *, len ? len : 1);
    for (size_t i = 0; i < len; i++) {
        rows[i] = mp_obj_str_get_str(items[i]);
    }
    bool ok = pyxel_c_image_set(mp_obj_get_int(a[0]), mp_obj_get_int(a[1]), mp_obj_get_int(a[2]), rows, len);
    m_del(const char *, rows, len ? len : 1);
    check_ok(ok);
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(p_image_set_obj, 4, 4, p_image_set);

// image_load(img, x, y, bridge_path, incl_colors)
static mp_obj_t p_image_load(size_t n, const mp_obj_t *a) {
    (void)n;
    need_init();
    check_ok(pyxel_c_image_load(mp_obj_get_int(a[0]), mp_obj_get_int(a[1]), mp_obj_get_int(a[2]),
                                bridge_path(a[3]), mp_obj_is_true(a[4])));
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(p_image_load_obj, 5, 5, p_image_load);

static mp_obj_t p_image_pget(mp_obj_t img, mp_obj_t x, mp_obj_t y) {
    need_init();
    return mp_obj_new_int(pyxel_c_image_pget(mp_obj_get_int(img), F(x), F(y)));
}
static MP_DEFINE_CONST_FUN_OBJ_3(p_image_pget_obj, p_image_pget);

static mp_obj_t p_image_pset(size_t n, const mp_obj_t *a) {
    (void)n;
    need_init();
    pyxel_c_image_pset(mp_obj_get_int(a[0]), F(a[1]), F(a[2]), C(a[3]));
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(p_image_pset_obj, 4, 4, p_image_pset);

static mp_obj_t p_tilemap_pget(mp_obj_t tm, mp_obj_t x, mp_obj_t y) {
    need_init();
    int32_t tx = 0, ty = 0;
    if (!pyxel_c_tilemap_pget(mp_obj_get_int(tm), F(x), F(y), &tx, &ty)) {
        mp_raise_ValueError(MP_ERROR_TEXT("tilemap index out of range"));
    }
    mp_obj_t t[2] = { mp_obj_new_int(tx), mp_obj_new_int(ty) };
    return mp_obj_new_tuple(2, t);
}
static MP_DEFINE_CONST_FUN_OBJ_3(p_tilemap_pget_obj, p_tilemap_pget);

static mp_obj_t p_tilemap_pset(size_t n, const mp_obj_t *a) {
    (void)n;
    need_init();
    pyxel_c_tilemap_pset(mp_obj_get_int(a[0]), F(a[1]), F(a[2]), mp_obj_get_int(a[3]), mp_obj_get_int(a[4]));
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(p_tilemap_pset_obj, 5, 5, p_tilemap_pset);

static mp_obj_t p_num_colors(void) {
    need_init();
    return mp_obj_new_int(pyxel_c_num_colors());
}
static MP_DEFINE_CONST_FUN_OBJ_0(p_num_colors_obj, p_num_colors);

static mp_obj_t p_get_color(mp_obj_t i) {
    need_init();
    return mp_obj_new_int(pyxel_c_get_color(mp_obj_get_int(i)));
}
static MP_DEFINE_CONST_FUN_OBJ_1(p_get_color_obj, p_get_color);

static mp_obj_t p_set_color(mp_obj_t i, mp_obj_t rgb) {
    need_init();
    pyxel_c_set_color(mp_obj_get_int(i), (uint32_t)mp_obj_get_int_truncated(rgb));
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_2(p_set_color_obj, p_set_color);

// ---- sound ----------------------------------------------------------------------

static const char *opt_str(mp_obj_t o) {
    return o == mp_const_none ? "" : mp_obj_str_get_str(o);
}

// sound_set(snd, notes, tones, volumes, effects, speed)
static mp_obj_t p_sound_set(size_t n, const mp_obj_t *a) {
    (void)n;
    need_init();
    check_ok(pyxel_c_sound_set(mp_obj_get_int(a[0]), opt_str(a[1]), opt_str(a[2]), opt_str(a[3]),
                               opt_str(a[4]), mp_obj_get_int(a[5])));
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(p_sound_set_obj, 6, 6, p_sound_set);

static mp_obj_t p_sound_mml(mp_obj_t snd, mp_obj_t code) {
    need_init();
    check_ok(pyxel_c_sound_mml(mp_obj_get_int(snd), mp_obj_str_get_str(code)));
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_2(p_sound_mml_obj, p_sound_mml);

// play(ch, [snd...], loop, resume)
static mp_obj_t p_play(size_t n, const mp_obj_t *a) {
    (void)n;
    need_init();
    size_t len;
    mp_obj_t *items;
    mp_obj_get_array(a[1], &len, &items);
    uint32_t seq[64];
    if (len > 64) {
        mp_raise_ValueError(MP_ERROR_TEXT("too many sounds"));
    }
    for (size_t i = 0; i < len; i++) {
        seq[i] = (uint32_t)mp_obj_get_int(items[i]);
    }
    check_ok(pyxel_c_play(mp_obj_get_int(a[0]), seq, len, mp_obj_is_true(a[2]), mp_obj_is_true(a[3])));
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(p_play_obj, 4, 4, p_play);

static mp_obj_t p_play_mml(mp_obj_t ch, mp_obj_t mml, mp_obj_t loop) {
    need_init();
    if (!pyxel_c_play_mml(mp_obj_get_int(ch), mp_obj_str_get_str(mml), mp_obj_is_true(loop))) {
        mp_raise_ValueError(MP_ERROR_TEXT("bad MML"));
    }
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_3(p_play_mml_obj, p_play_mml);

static mp_obj_t p_playm(mp_obj_t msc, mp_obj_t loop) {
    need_init();
    check_ok(pyxel_c_playm(mp_obj_get_int(msc), mp_obj_is_true(loop)));
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_2(p_playm_obj, p_playm);

// music_set(msc, [[snd...], [snd...], ...])
static mp_obj_t p_music_set(mp_obj_t msc, mp_obj_t seqs) {
    need_init();
    size_t nseq;
    mp_obj_t *s;
    mp_obj_get_array(seqs, &nseq, &s);
    if (nseq > 8) {
        mp_raise_ValueError(MP_ERROR_TEXT("too many channels"));
    }
    uint32_t lens[8];
    size_t total = 0;
    for (size_t i = 0; i < nseq; i++) {
        size_t l;
        mp_obj_t *it;
        mp_obj_get_array(s[i], &l, &it);
        lens[i] = l;
        total += l;
    }
    uint32_t *data = m_new(uint32_t, total ? total : 1);
    size_t k = 0;
    for (size_t i = 0; i < nseq; i++) {
        size_t l;
        mp_obj_t *it;
        mp_obj_get_array(s[i], &l, &it);
        for (size_t j = 0; j < l; j++) {
            data[k++] = (uint32_t)mp_obj_get_int(it[j]);
        }
    }
    bool ok = pyxel_c_music_set(mp_obj_get_int(msc), data, lens, nseq);
    m_del(uint32_t, data, total ? total : 1);
    check_ok(ok);
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_2(p_music_set_obj, p_music_set);

static mp_obj_t p_stop(size_t n, const mp_obj_t *a) {
    need_init();
    pyxel_c_stop((n == 0 || a[0] == mp_const_none) ? -1 : mp_obj_get_int(a[0]));
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(p_stop_obj, 0, 1, p_stop);

static mp_obj_t p_play_pos(mp_obj_t ch) {
    need_init();
    uint32_t snd;
    float sec;
    if (!pyxel_c_play_pos(mp_obj_get_int(ch), &snd, &sec)) {
        return mp_const_none;
    }
    mp_obj_t t[2] = { mp_obj_new_int(snd), mp_obj_new_float(sec) };
    return mp_obj_new_tuple(2, t);
}
static MP_DEFINE_CONST_FUN_OBJ_1(p_play_pos_obj, p_play_pos);

// ---- module -----------------------------------------------------------------------

static const mp_rom_map_elem_t pyxel_globals_table[] = {
    { MP_ROM_QSTR(MP_QSTR___name__), MP_ROM_QSTR(MP_QSTR__pyxel) },
    { MP_ROM_QSTR(MP_QSTR_board_init), MP_ROM_PTR(&board_init_obj) },
    { MP_ROM_QSTR(MP_QSTR_board_info), MP_ROM_PTR(&p_board_info_obj) },
    { MP_ROM_QSTR(MP_QSTR_prev_boot), MP_ROM_PTR(&p_prev_boot_obj) },
    { MP_ROM_QSTR(MP_QSTR_init), MP_ROM_PTR(&p_init_obj) },
    { MP_ROM_QSTR(MP_QSTR_is_init), MP_ROM_PTR(&p_is_init_obj) },
    { MP_ROM_QSTR(MP_QSTR_run), MP_ROM_PTR(&p_run_obj) },
    { MP_ROM_QSTR(MP_QSTR_flip), MP_ROM_PTR(&p_flip_obj) },
    { MP_ROM_QSTR(MP_QSTR_quit), MP_ROM_PTR(&p_quit_obj) },
    { MP_ROM_QSTR(MP_QSTR_exit_requested), MP_ROM_PTR(&p_exit_requested_obj) },
    { MP_ROM_QSTR(MP_QSTR_clear_exit), MP_ROM_PTR(&p_clear_exit_obj) },
    { MP_ROM_QSTR(MP_QSTR_width), MP_ROM_PTR(&p_width_obj) },
    { MP_ROM_QSTR(MP_QSTR_height), MP_ROM_PTR(&p_height_obj) },
    { MP_ROM_QSTR(MP_QSTR_frame_count), MP_ROM_PTR(&p_frame_count_obj) },
    { MP_ROM_QSTR(MP_QSTR_mouse_x), MP_ROM_PTR(&p_mouse_x_obj) },
    { MP_ROM_QSTR(MP_QSTR_mouse_y), MP_ROM_PTR(&p_mouse_y_obj) },
    { MP_ROM_QSTR(MP_QSTR_vpad), MP_ROM_PTR(&p_vpad_obj) },
    { MP_ROM_QSTR(MP_QSTR_volume), MP_ROM_PTR(&p_volume_obj) },
    { MP_ROM_QSTR(MP_QSTR_cls), MP_ROM_PTR(&p_cls_obj) },
    { MP_ROM_QSTR(MP_QSTR_pset), MP_ROM_PTR(&p_pset_obj) },
    { MP_ROM_QSTR(MP_QSTR_pget), MP_ROM_PTR(&p_pget_obj) },
    { MP_ROM_QSTR(MP_QSTR_line), MP_ROM_PTR(&p_line_obj) },
    { MP_ROM_QSTR(MP_QSTR_rect), MP_ROM_PTR(&p_rect_obj) },
    { MP_ROM_QSTR(MP_QSTR_rectb), MP_ROM_PTR(&p_rectb_obj) },
    { MP_ROM_QSTR(MP_QSTR_circ), MP_ROM_PTR(&p_circ_obj) },
    { MP_ROM_QSTR(MP_QSTR_circb), MP_ROM_PTR(&p_circb_obj) },
    { MP_ROM_QSTR(MP_QSTR_elli), MP_ROM_PTR(&p_elli_obj) },
    { MP_ROM_QSTR(MP_QSTR_ellib), MP_ROM_PTR(&p_ellib_obj) },
    { MP_ROM_QSTR(MP_QSTR_tri), MP_ROM_PTR(&p_tri_obj) },
    { MP_ROM_QSTR(MP_QSTR_trib), MP_ROM_PTR(&p_trib_obj) },
    { MP_ROM_QSTR(MP_QSTR_fill), MP_ROM_PTR(&p_fill_obj) },
    { MP_ROM_QSTR(MP_QSTR_text), MP_ROM_PTR(&p_text_obj) },
    { MP_ROM_QSTR(MP_QSTR_camera), MP_ROM_PTR(&p_camera_obj) },
    { MP_ROM_QSTR(MP_QSTR_clip), MP_ROM_PTR(&p_clip_obj) },
    { MP_ROM_QSTR(MP_QSTR_pal), MP_ROM_PTR(&p_pal_obj) },
    { MP_ROM_QSTR(MP_QSTR_dither), MP_ROM_PTR(&p_dither_obj) },
    { MP_ROM_QSTR(MP_QSTR_blt), MP_ROM_PTR(&p_blt_obj) },
    { MP_ROM_QSTR(MP_QSTR_bltm), MP_ROM_PTR(&p_bltm_obj) },
    { MP_ROM_QSTR(MP_QSTR_btn), MP_ROM_PTR(&p_btn_obj) },
    { MP_ROM_QSTR(MP_QSTR_btnp), MP_ROM_PTR(&p_btnp_obj) },
    { MP_ROM_QSTR(MP_QSTR_btnr), MP_ROM_PTR(&p_btnr_obj) },
    { MP_ROM_QSTR(MP_QSTR_load), MP_ROM_PTR(&p_load_obj) },
    { MP_ROM_QSTR(MP_QSTR_image_set), MP_ROM_PTR(&p_image_set_obj) },
    { MP_ROM_QSTR(MP_QSTR_image_load), MP_ROM_PTR(&p_image_load_obj) },
    { MP_ROM_QSTR(MP_QSTR_image_pget), MP_ROM_PTR(&p_image_pget_obj) },
    { MP_ROM_QSTR(MP_QSTR_image_pset), MP_ROM_PTR(&p_image_pset_obj) },
    { MP_ROM_QSTR(MP_QSTR_tilemap_pget), MP_ROM_PTR(&p_tilemap_pget_obj) },
    { MP_ROM_QSTR(MP_QSTR_tilemap_pset), MP_ROM_PTR(&p_tilemap_pset_obj) },
    { MP_ROM_QSTR(MP_QSTR_num_colors), MP_ROM_PTR(&p_num_colors_obj) },
    { MP_ROM_QSTR(MP_QSTR_get_color), MP_ROM_PTR(&p_get_color_obj) },
    { MP_ROM_QSTR(MP_QSTR_set_color), MP_ROM_PTR(&p_set_color_obj) },
    { MP_ROM_QSTR(MP_QSTR_sound_set), MP_ROM_PTR(&p_sound_set_obj) },
    { MP_ROM_QSTR(MP_QSTR_sound_mml), MP_ROM_PTR(&p_sound_mml_obj) },
    { MP_ROM_QSTR(MP_QSTR_play), MP_ROM_PTR(&p_play_obj) },
    { MP_ROM_QSTR(MP_QSTR_play_mml), MP_ROM_PTR(&p_play_mml_obj) },
    { MP_ROM_QSTR(MP_QSTR_playm), MP_ROM_PTR(&p_playm_obj) },
    { MP_ROM_QSTR(MP_QSTR_music_set), MP_ROM_PTR(&p_music_set_obj) },
    { MP_ROM_QSTR(MP_QSTR_stop), MP_ROM_PTR(&p_stop_obj) },
    { MP_ROM_QSTR(MP_QSTR_play_pos), MP_ROM_PTR(&p_play_pos_obj) },
};
static MP_DEFINE_CONST_DICT(pyxel_globals, pyxel_globals_table);

const mp_obj_module_t pyxel_c_module = {
    .base = { &mp_type_module },
    .globals = (mp_obj_dict_t *)&pyxel_globals,
};

MP_REGISTER_MODULE(MP_QSTR__pyxel, pyxel_c_module);
