// The functions of ../rust/src/more.rs and objects.rs for Python (module _pyxelmore).
// Copyright (c) 2026 haruka_apps. MIT License.
#include <math.h>
#include <stdlib.h>
#include <string.h>

#include "py/gc.h"
#include "py/obj.h"
#include "py/objarray.h"
#include "py/objlist.h"
#include "py/objstr.h"
#include "py/runtime.h"

const char *pyxel_c_last_error(void);
void pyxel_c_set_num_colors(uint32_t n);
bool pyxel_c_image_draw(uint32_t img, uint32_t op, const float *a, uint32_t n, uint8_t col);

static void check(bool ok) {
    if (!ok) mp_raise_msg_varg(&mp_type_ValueError, MP_ERROR_TEXT("%s"), pyxel_c_last_error());
}

static mp_obj_t m_set_num_colors(mp_obj_t n) {
    pyxel_c_set_num_colors(mp_obj_get_int(n));
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_1(m_set_num_colors_obj, m_set_num_colors);

// image_draw(img, op, col, *numbers). op: 0 cls, 1 line, 2 rect, 3 rectb, 4 circ,
// 5 circb, 6 elli, 7 ellib, 8 tri, 9 trib, 10 fill, 11 dither, 12 clip, 13 camera, 14 pal
static mp_obj_t m_image_draw(size_t n, const mp_obj_t *a) {
    float v[7];
    if (n > 3 + MP_ARRAY_SIZE(v)) mp_raise_TypeError(MP_ERROR_TEXT("too many arguments"));
    for (size_t i = 3; i < n; i++) v[i - 3] = mp_obj_get_float(a[i]);
    check(pyxel_c_image_draw(mp_obj_get_int(a[0]), mp_obj_get_int(a[1]), v, n - 3, mp_obj_get_int(a[2])));
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(m_image_draw_obj, 3, 10, m_image_draw);

// ---- Objects of the engine: an int (the place in pyxel.sounds, ...) or what
// has an attribute _idx. The kinds are those of objects.rs.
enum { IMAGE = 0, TILEMAP = 4, SOUND, MUSIC, CHANNEL, TONE, FONT };

int32_t pyxel_c_obj_new(uint32_t kind, uint32_t a, uint32_t b, uint32_t img);
int32_t pyxel_c_obj_open(uint32_t kind, const char *path, float number);
int32_t pyxel_c_obj_pin(uint32_t kind, uint32_t h);
bool pyxel_c_bank_set(uint32_t kind, const uint32_t *handles, uint32_t n);
uint32_t pyxel_c_bank_len(uint32_t kind);
uint32_t pyxel_c_num_get(uint32_t kind, uint32_t h, uint32_t which, float *out);
bool pyxel_c_num_set(uint32_t kind, uint32_t h, uint32_t which, float v);
int32_t pyxel_c_list_get(uint32_t kind, uint32_t h, uint32_t which, int32_t *out, uint32_t room);
bool pyxel_c_list_set(uint32_t kind, uint32_t h, uint32_t which, const int32_t *v, uint32_t n);
void pyxel_c_music_clear(uint32_t h);
bool pyxel_c_sound_put(uint32_t h, uint32_t what, const char *s);
bool pyxel_c_play_on(uint32_t ch, const uint32_t *seq, uint32_t n, const char *mml, float sec, bool loop, bool resume);
bool pyxel_c_playm_from(uint32_t m, float sec, bool loop);
bool pyxel_c_channel_stop(uint32_t h);
uint32_t pyxel_c_channel_pos(uint32_t h, uint32_t *snd, float *sec);
const char *pyxel_c_gen_bgm(int32_t preset, int32_t transp, int32_t instr, uint32_t seed, bool play);
bool pyxel_c_tilemap_draw(uint32_t h, uint32_t op, const float *a, uint32_t n, uint32_t tx, uint32_t ty);
bool pyxel_c_tilemap_set(uint32_t h, int32_t x, int32_t y, const char *const *rows, uint32_t n);
bool pyxel_c_tilemap_load(uint32_t h, int32_t x, int32_t y, const char *path, uint32_t layer);
bool pyxel_c_tilemap_collide(uint32_t h, float *a, const uint8_t *walls, uint32_t n);
bool pyxel_c_tilemap_blt(uint32_t h, uint32_t from, const float *a, int32_t key);
bool pyxel_c_image_put(uint32_t h, uint32_t what, uint32_t from, const float *a, int32_t colkey);
bool pyxel_c_image_write(uint32_t h, float x, float y, const char *s, uint8_t col, int32_t font);
int32_t pyxel_c_text_width(uint32_t font, const char *s);
bool pyxel_c_load_pal(const char *path);
uint8_t *pyxel_c_data(uint32_t kind, uint32_t h, uint32_t *n);
void pyxel_c_seed(bool noise, uint32_t seed);
float pyxel_c_noise(float x, float y, float z);
int32_t pyxel_c_rndi(int32_t a, int32_t b);
float pyxel_c_rndf(float a, float b);
void pyxel_c_set_btn(uint32_t key, int32_t value);
void pyxel_c_set_mouse(float x, float y);
void pyxel_c_text(float x, float y, const char *s, uint8_t col);

#define F(i) mp_obj_get_float(a[i])
#define I(i) mp_obj_get_int(a[i])
#define VAR(name, from, to) static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(name##_obj, from, to, name)

static uint32_t handle(mp_obj_t o) {
    if (mp_obj_is_int(o)) return mp_obj_get_int(o);
    mp_obj_t dest[2];
    mp_load_method_maybe(o, MP_QSTR__idx, dest);
    if (dest[0] == MP_OBJ_NULL) {
        mp_raise_msg_varg(&mp_type_TypeError, MP_ERROR_TEXT("unexpected %s"), mp_obj_get_type_str(o));
    }
    return mp_obj_get_int(dest[0]);
}
static mp_obj_t new_handle(int32_t h) {
    check(h >= 0);
    return mp_obj_new_int(h);
}
static void floats(const mp_obj_t *a, size_t n, float *v) {
    for (size_t i = 0; i < n; i++) v[i] = mp_obj_get_float(a[i]);
}
static int32_t key_or_none(mp_obj_t o) { return o == mp_const_none ? -1 : mp_obj_get_int(o); }

// What reads files, or thinks for long, needs the large stack (port.c).
void on_large_stack(void (*f)(void *), void *arg);
enum { OPEN, PCM, LOAD_TMX, LOAD_PAL, GEN_BGM };
struct big { int what; uint32_t kind, h; int32_t x, y, z; float number; bool flag; const char *s; int32_t result; };
static void big(void *arg) {
    struct big *b = arg;
    switch (b->what) {
        case OPEN: b->result = pyxel_c_obj_open(b->kind, b->s, b->number); break;
        case PCM: b->result = pyxel_c_sound_put(b->h, 5, b->s); break;
        case LOAD_TMX: b->result = pyxel_c_tilemap_load(b->h, b->x, b->y, b->s, b->z); break;
        case LOAD_PAL: b->result = pyxel_c_load_pal(b->s); break;
        case GEN_BGM: b->s = pyxel_c_gen_bgm(b->x, b->y, b->z, b->h, b->flag); break;
    }
}

// obj_new(kind[, width, height, image]), obj_open(kind, path, layer or size)
static mp_obj_t m_obj_new(size_t n, const mp_obj_t *a) {
    return new_handle(pyxel_c_obj_new(I(0), n > 1 ? I(1) : 0, n > 2 ? I(2) : 0, n > 3 ? handle(a[3]) : 0));
}
VAR(m_obj_new, 1, 4);
static mp_obj_t m_obj_open(mp_obj_t kind, mp_obj_t path, mp_obj_t number) {
    struct big b = { OPEN, .kind = mp_obj_get_int(kind), .s = mp_obj_str_get_str(path), .number = mp_obj_get_float(number) };
    on_large_stack(big, &b);
    return new_handle(b.result);
}
static MP_DEFINE_CONST_FUN_OBJ_3(m_obj_open_obj, m_obj_open);
static mp_obj_t m_obj_pin(mp_obj_t kind, mp_obj_t h) { return new_handle(pyxel_c_obj_pin(mp_obj_get_int(kind), handle(h))); }
static MP_DEFINE_CONST_FUN_OBJ_2(m_obj_pin_obj, m_obj_pin);

static mp_obj_t m_bank_set(mp_obj_t kind, mp_obj_t list) {
    size_t n;
    mp_obj_t *o;
    mp_obj_get_array(list, &n, &o);
    uint32_t *h = m_new(uint32_t, n + 1);
    for (size_t i = 0; i < n; i++) h[i] = handle(o[i]);
    check(pyxel_c_bank_set(mp_obj_get_int(kind), h, n));
    m_del(uint32_t, h, n + 1);
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_2(m_bank_set_obj, m_bank_set);
static mp_obj_t m_bank_len(mp_obj_t kind) { return mp_obj_new_int(pyxel_c_bank_len(mp_obj_get_int(kind))); }
static MP_DEFINE_CONST_FUN_OBJ_1(m_bank_len_obj, m_bank_len);

// num(kind, obj, which[, new value]): see pyxel_c_num_get
static mp_obj_t m_num(size_t n, const mp_obj_t *a) {
    float v;
    if (n > 3) {
        check(pyxel_c_num_set(I(0), handle(a[1]), I(2), F(3)));
        return mp_const_none;
    }
    uint32_t what = pyxel_c_num_get(I(0), handle(a[1]), I(2), &v);
    check(what);
    return what == 1 ? mp_obj_new_float(v) : what == 2 ? mp_obj_new_int((mp_int_t)v) : mp_const_none;
}
VAR(m_num, 3, 4);

// nums(kind, obj, which[, new list]): see pyxel_c_list_get
static mp_obj_t m_nums(size_t n, const mp_obj_t *a) {
    int32_t some[128], *v = some;
    uint32_t kind = I(0), h = handle(a[1]), which = I(2);
    if (n > 3) {
        size_t len;
        mp_obj_t *o;
        mp_obj_get_array(a[3], &len, &o);
        if (len > MP_ARRAY_SIZE(some)) v = m_new(int32_t, len);
        for (size_t i = 0; i < len; i++) v[i] = mp_obj_get_int(o[i]);
        check(pyxel_c_list_set(kind, h, which, v, len));
        return mp_const_none;
    }
    int32_t len = pyxel_c_list_get(kind, h, which, v, MP_ARRAY_SIZE(some));
    check(len >= 0);
    if ((size_t)len > MP_ARRAY_SIZE(some)) {
        v = m_new(int32_t, len);
        pyxel_c_list_get(kind, h, which, v, len);
    }
    mp_obj_t list = mp_obj_new_list(len, NULL);
    for (int32_t i = 0; i < len; i++) ((mp_obj_list_t *)MP_OBJ_TO_PTR(list))->items[i] = mp_const_none;
    for (int32_t i = 0; i < len; i++) ((mp_obj_list_t *)MP_OBJ_TO_PTR(list))->items[i] = mp_obj_new_int(v[i]);
    return list;
}
VAR(m_nums, 3, 4);

static mp_obj_t m_music_clear(mp_obj_t m) { pyxel_c_music_clear(handle(m)); return mp_const_none; }
static MP_DEFINE_CONST_FUN_OBJ_1(m_music_clear_obj, m_music_clear);

// ---- Sound

// sound_put(snd, what, text or None): see pyxel_c_sound_put
static mp_obj_t m_sound_put(mp_obj_t snd, mp_obj_t what, mp_obj_t s) {
    struct big b = { PCM, .h = handle(snd), .s = s == mp_const_none ? NULL : mp_obj_str_get_str(s) };
    if (mp_obj_get_int(what) == 5 && b.s) {
        on_large_stack(big, &b);
        check(b.result);
    } else {
        check(pyxel_c_sound_put(b.h, mp_obj_get_int(what), b.s));
    }
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_3(m_sound_put_obj, m_sound_put);

// play(ch, snd, sec, loop, resume)
static mp_obj_t m_play(size_t n, const mp_obj_t *a) {
    uint32_t some[32], *seq = some;
    size_t len = 1;
    const char *mml = NULL;
    if (mp_obj_is_str(a[1])) {
        mml = mp_obj_str_get_str(a[1]);
    } else if (mp_obj_is_type(a[1], &mp_type_list) || mp_obj_is_type(a[1], &mp_type_tuple)) {
        mp_obj_t *o;
        mp_obj_get_array(a[1], &len, &o);
        if (len > MP_ARRAY_SIZE(some)) seq = m_new(uint32_t, len);
        for (size_t i = 0; i < len; i++) seq[i] = handle(o[i]);
    } else {
        seq[0] = handle(a[1]);
    }
    check(pyxel_c_play_on(handle(a[0]), seq, len, mml, a[2] == mp_const_none ? 0 : F(2), mp_obj_is_true(a[3]),
                          mp_obj_is_true(a[4])));
    return mp_const_none;
}
VAR(m_play, 5, 5);
static mp_obj_t m_playm(mp_obj_t m, mp_obj_t sec, mp_obj_t loop) {
    check(pyxel_c_playm_from(mp_obj_get_int(m), sec == mp_const_none ? 0 : mp_obj_get_float(sec), mp_obj_is_true(loop)));
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_3(m_playm_obj, m_playm);
static mp_obj_t m_stop(mp_obj_t ch) { check(pyxel_c_channel_stop(handle(ch))); return mp_const_none; }
static MP_DEFINE_CONST_FUN_OBJ_1(m_stop_obj, m_stop);
static mp_obj_t m_play_pos(mp_obj_t ch) {
    uint32_t snd;
    float sec;
    uint32_t r = pyxel_c_channel_pos(handle(ch), &snd, &sec);
    check(r);
    if (r == 1) return mp_const_none;
    mp_obj_t t[2] = { mp_obj_new_int(snd), mp_obj_new_float(sec) };
    return mp_obj_new_tuple(2, t);
}
static MP_DEFINE_CONST_FUN_OBJ_1(m_play_pos_obj, m_play_pos);

// gen_bgm(preset, transp, instr, seed, play=False)
static mp_obj_t m_gen_bgm(size_t n, const mp_obj_t *a, mp_map_t *kw) {
    static const mp_arg_t args[] = {
        { MP_QSTR_preset, MP_ARG_REQUIRED | MP_ARG_INT }, { MP_QSTR_transp, MP_ARG_REQUIRED | MP_ARG_INT },
        { MP_QSTR_instr, MP_ARG_REQUIRED | MP_ARG_INT }, { MP_QSTR_seed, MP_ARG_REQUIRED | MP_ARG_INT },
        { MP_QSTR_play, MP_ARG_OBJ, { .u_obj = mp_const_none } },
    };
    mp_arg_val_t v[MP_ARRAY_SIZE(args)];
    mp_arg_parse_all(n, a, kw, MP_ARRAY_SIZE(args), args, v);
    struct big b = { GEN_BGM, .h = v[3].u_int, .x = v[0].u_int, .y = v[1].u_int, .z = v[2].u_int, .flag = mp_obj_is_true(v[4].u_obj) };
    on_large_stack(big, &b);
    mp_obj_t list = mp_obj_new_list(0, NULL);
    for (const char *s = b.s; *s;) {
        size_t len = strcspn(s, "\n");
        mp_obj_list_append(list, mp_obj_new_str(s, len));
        s += len + (s[len] != 0);
    }
    return list;
}
static MP_DEFINE_CONST_FUN_OBJ_KW(m_gen_bgm_obj, 0, m_gen_bgm);

// ---- Tilemaps

static uint32_t tile(mp_obj_t o) {  // tx + 256 * ty
    mp_obj_t *t;
    mp_obj_get_array_fixed_n(o, 2, &t);
    return (mp_obj_get_int(t[0]) & 255) | (mp_obj_get_int(t[1]) & 255) << 8;
}
// tilemap_draw(tm, op, tile or None, *numbers): the op of image_draw
static mp_obj_t m_tilemap_draw(size_t n, const mp_obj_t *a) {
    float v[7];
    if (n > 3 + MP_ARRAY_SIZE(v)) mp_raise_TypeError(MP_ERROR_TEXT("too many arguments"));
    floats(a + 3, n - 3, v);
    uint32_t t = a[2] == mp_const_none ? 0 : tile(a[2]);
    check(pyxel_c_tilemap_draw(handle(a[0]), I(1), v, n - 3, t & 255, t >> 8));
    return mp_const_none;
}
VAR(m_tilemap_draw, 3, 10);
static mp_obj_t m_tilemap_set(size_t n, const mp_obj_t *a) {
    size_t len;
    mp_obj_t *o;
    mp_obj_get_array(a[3], &len, &o);
    const char **rows = m_new(const char *, len + 1);
    for (size_t i = 0; i < len; i++) rows[i] = mp_obj_str_get_str(o[i]);
    check(pyxel_c_tilemap_set(handle(a[0]), I(1), I(2), rows, len));
    m_del(const char *, rows, len + 1);
    return mp_const_none;
}
VAR(m_tilemap_set, 4, 4);
static mp_obj_t m_tilemap_load(size_t n, const mp_obj_t *a) {
    struct big b = { LOAD_TMX, .h = handle(a[0]), .x = I(1), .y = I(2), .s = mp_obj_str_get_str(a[3]), .z = I(4) };
    on_large_stack(big, &b);
    check(b.result);
    return mp_const_none;
}
VAR(m_tilemap_load, 5, 5);
// collide(tm, x, y, w, h, dx, dy, walls) -> (dx, dy)
static mp_obj_t m_collide(size_t n, const mp_obj_t *a) {
    float v[6];
    floats(a + 1, 6, v);
    size_t len;
    mp_obj_t *o;
    mp_obj_get_array(a[7], &len, &o);
    uint16_t some[256], *walls = len > MP_ARRAY_SIZE(some) ? m_new(uint16_t, len) : some;
    for (size_t i = 0; i < len; i++) walls[i] = tile(o[i]);
    check(pyxel_c_tilemap_collide(handle(a[0]), v, (uint8_t *)walls, len));
    if (walls != some) m_del(uint16_t, walls, len);
    mp_obj_t t[2] = { mp_obj_new_float(v[4]), mp_obj_new_float(v[5]) };
    return mp_obj_new_tuple(2, t);
}
VAR(m_collide, 8, 8);
// tilemap_blt(tm, from, tilekey, x, y, u, v, w, h, rotate, scale)
static mp_obj_t m_tilemap_blt(size_t n, const mp_obj_t *a) {
    float v[8];
    floats(a + 3, 8, v);
    check(pyxel_c_tilemap_blt(handle(a[0]), handle(a[1]), v, a[2] == mp_const_none ? -1 : (int32_t)tile(a[2])));
    return mp_const_none;
}
VAR(m_tilemap_blt, 11, 11);

// ---- Images

// image_put(img, what, from, colkey, *numbers): see pyxel_c_image_put
static mp_obj_t m_image_put(size_t n, const mp_obj_t *a) {
    float v[11] = { 0 };
    floats(a + 4, n - 4, v);
    check(pyxel_c_image_put(handle(a[0]), I(1), handle(a[2]), v, key_or_none(a[3])));
    return mp_const_none;
}
VAR(m_image_put, 12, 15);

static const char *text(mp_obj_t o) {
    return mp_obj_str_get_str(mp_obj_is_str(o) ? o : mp_obj_str_make_new(&mp_type_str, 1, 0, &o));
}
#define SCREEN 0xfffd  // pyxel.screen (lib.rs)
static void write(uint32_t h, const mp_obj_t *a, mp_obj_t font) {
    int32_t f = font == mp_const_none ? -1 : (int32_t)handle(font);
    check(pyxel_c_image_write(h, F(0), F(1), text(a[2]), I(3), f));
}
static mp_obj_t m_text(size_t n, const mp_obj_t *a, mp_map_t *kw) {
    if (n == 4 && !kw->used) {
        pyxel_c_text(F(0), F(1), text(a[2]), I(3));
        return mp_const_none;
    }
    static const mp_arg_t args[] = {
        { MP_QSTR_x, MP_ARG_REQUIRED | MP_ARG_OBJ }, { MP_QSTR_y, MP_ARG_REQUIRED | MP_ARG_OBJ },
        { MP_QSTR_s, MP_ARG_REQUIRED | MP_ARG_OBJ }, { MP_QSTR_col, MP_ARG_REQUIRED | MP_ARG_OBJ },
        { MP_QSTR_font, MP_ARG_OBJ, { .u_obj = mp_const_none } },
    };
    mp_arg_val_t v[MP_ARRAY_SIZE(args)];
    mp_arg_parse_all(n, a, kw, MP_ARRAY_SIZE(args), args, v);
    mp_obj_t o[4] = { v[0].u_obj, v[1].u_obj, v[2].u_obj, v[3].u_obj };
    write(SCREEN, o, v[4].u_obj);
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_KW(m_text_obj, 0, m_text);
// image_text(img, x, y, s, col, font)
static mp_obj_t m_image_text(size_t n, const mp_obj_t *a) {
    write(handle(a[0]), a + 1, a[5]);
    return mp_const_none;
}
VAR(m_image_text, 6, 6);
static mp_obj_t m_text_width(mp_obj_t font, mp_obj_t s) { return mp_obj_new_int(pyxel_c_text_width(handle(font), text(s))); }
static MP_DEFINE_CONST_FUN_OBJ_2(m_text_width_obj, m_text_width);
static mp_obj_t m_load_pal(mp_obj_t path) {
    struct big b = { LOAD_PAL, .s = mp_obj_str_get_str(path) };
    on_large_stack(big, &b);
    check(b.result);
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_1(m_load_pal_obj, m_load_pal);
// data(kind, obj): a memoryview of the pixels or tiles. (Only while the object lives.)
static mp_obj_t m_data(mp_obj_t kind, mp_obj_t h) {
    uint32_t n;
    uint8_t *p = pyxel_c_data(mp_obj_get_int(kind), handle(h), &n);
    check(p);
    return mp_obj_new_memoryview('B' | MP_OBJ_ARRAY_TYPECODE_FLAG_RW, n, p);
}
static MP_DEFINE_CONST_FUN_OBJ_2(m_data_obj, m_data);

// ---- Numbers

#define RAD(o) (mp_obj_get_float(o) * 0.017453292519943295f)
#define MATH1(name, expr) \
    static mp_obj_t m_##name(mp_obj_t x) { return expr; } \
    static MP_DEFINE_CONST_FUN_OBJ_1(m_##name##_obj, m_##name);
#define MATH2(name, expr) \
    static mp_obj_t m_##name(mp_obj_t x, mp_obj_t y) { return expr; } \
    static MP_DEFINE_CONST_FUN_OBJ_2(m_##name##_obj, m_##name);
MATH1(sin, mp_obj_new_float(sinf(RAD(x))))
MATH1(cos, mp_obj_new_float(cosf(RAD(x))))
MATH1(ceil, mp_obj_new_int((mp_int_t)ceilf(mp_obj_get_float(x))))
MATH1(floor, mp_obj_new_int((mp_int_t)floorf(mp_obj_get_float(x))))
MATH1(rseed, (pyxel_c_seed(false, mp_obj_get_int_truncated(x)), mp_const_none))
MATH1(nseed, (pyxel_c_seed(true, mp_obj_get_int_truncated(x)), mp_const_none))
MATH2(atan2, mp_obj_new_float(atan2f(mp_obj_get_float(x), mp_obj_get_float(y)) * 57.29577951308232f))
MATH2(rndi, mp_obj_new_int(pyxel_c_rndi(mp_obj_get_int(x), mp_obj_get_int(y))))
MATH2(rndf, mp_obj_new_float(pyxel_c_rndf(mp_obj_get_float(x), mp_obj_get_float(y))))
MATH2(set_btn, (pyxel_c_set_btn(mp_obj_get_int_truncated(x), mp_obj_get_int(y)), mp_const_none))
MATH2(set_mouse, (pyxel_c_set_mouse(mp_obj_get_float(x), mp_obj_get_float(y)), mp_const_none))
static mp_obj_t m_sqrt(mp_obj_t x) {
    float v = mp_obj_get_float(x);
    return mp_obj_new_float(v < 0 ? NAN : __builtin_sqrtf(v));
}
static MP_DEFINE_CONST_FUN_OBJ_1(m_sqrt_obj, m_sqrt);
static mp_obj_t m_sgn(mp_obj_t x) {
    if (mp_obj_is_small_int(x)) {
        mp_int_t i = MP_OBJ_SMALL_INT_VALUE(x);
        return MP_OBJ_NEW_SMALL_INT((i > 0) - (i < 0));
    }
    float v = mp_obj_get_float(x);
    return mp_obj_new_float((v > 0) - (v < 0));
}
static MP_DEFINE_CONST_FUN_OBJ_1(m_sgn_obj, m_sgn);
static mp_obj_t m_clamp(mp_obj_t x, mp_obj_t lo, mp_obj_t hi) {
    if (mp_obj_is_small_int(x) && mp_obj_is_small_int(lo) && mp_obj_is_small_int(hi)) {
        mp_int_t v = MP_OBJ_SMALL_INT_VALUE(x), l = MP_OBJ_SMALL_INT_VALUE(lo), h = MP_OBJ_SMALL_INT_VALUE(hi);
        if (l > h) { mp_int_t t = l; l = h; h = t; }
        return MP_OBJ_NEW_SMALL_INT(v < l ? l : v > h ? h : v);
    }
    float v = mp_obj_get_float(x), l = mp_obj_get_float(lo), h = mp_obj_get_float(hi);
    if (l > h) { float t = l; l = h; h = t; }
    return mp_obj_new_float(v < l ? l : v > h ? h : v);
}
static MP_DEFINE_CONST_FUN_OBJ_3(m_clamp_obj, m_clamp);
static mp_obj_t m_noise(size_t n, const mp_obj_t *a) {
    return mp_obj_new_float(pyxel_c_noise(F(0), n > 1 && a[1] != mp_const_none ? F(1) : 0, n > 2 && a[2] != mp_const_none ? F(2) : 0));
}
VAR(m_noise, 1, 3);

// Owner(free, handle, size): lets go of something of the engine when Python
// has no use for the object any more. (MicroPython calls __del__ of objects of
// its own types only, not of a class written in Python.)
void pyxel_c_image_free(uint32_t h);
void pyxel_c_cube_shading_free(int32_t h);
void pyxel_c_cube_prim_free(int32_t h);
void pyxel_c_cube_mesh_free(int32_t h);
void pyxel_c_obj_free(uint32_t kind, uint32_t h);
void pyxel_c_phys_free(int32_t h);

typedef struct {
    mp_obj_base_t base;
    int32_t kind, handle;
} owner_t;

static uint32_t engine_bytes;  // what the engine got since the last collection

static void let_go(int kind, int32_t h) {
    switch (kind) {
        case 0: pyxel_c_image_free(h); break;
        case 1: pyxel_c_cube_shading_free(h); break;
        case 2: pyxel_c_cube_prim_free(h); break;
        case 3: pyxel_c_cube_mesh_free(h); break;
        case 10: pyxel_c_phys_free(h); break;
        default: pyxel_c_obj_free(kind, h);
    }
}

// Garbage found while the engine is in the middle of something: for later.
bool port_is_rescuing(void);
#define LATER 1024
static owner_t *later;
static size_t n_later;
static void let_go_later(void) {
    while (n_later) {
        n_later--;
        let_go(later[n_later].kind, later[n_later].handle);
    }
}

static mp_obj_t owner_del(mp_obj_t self) {
    owner_t *o = MP_OBJ_TO_PTR(self);
    if (o->handle < 0) return mp_const_none;
    if (port_is_rescuing()) {
        if (later && n_later < LATER) later[n_later++] = *o;
    } else {
        let_go(o->kind, o->handle);
    }
    o->handle = -1;
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_1(owner_del_obj, owner_del);

static const mp_rom_map_elem_t owner_table[] = {
    { MP_ROM_QSTR(MP_QSTR___del__), MP_ROM_PTR(&owner_del_obj) },
};
static MP_DEFINE_CONST_DICT(owner_dict, owner_table);
static MP_DEFINE_CONST_OBJ_TYPE(owner_type, MP_QSTR_Owner, MP_TYPE_FLAG_NONE, locals_dict, &owner_dict);

// owner(kind, handle, size). The engine's memory is not Python's: without
// counting it, Python would not know that it is time to collect.
static mp_obj_t m_owner(mp_obj_t kind, mp_obj_t handle, mp_obj_t size) {
    if (!later) later = malloc(LATER * sizeof(owner_t));
    let_go_later();
    engine_bytes += mp_obj_get_int(size);
    owner_t *o = mp_obj_malloc_with_finaliser(owner_t, &owner_type);
    o->kind = mp_obj_get_int(kind);
    o->handle = mp_obj_get_int(handle);
    if (engine_bytes > 512 * 1024) {
        engine_bytes = 0;
        gc_collect();
    }
    return MP_OBJ_FROM_PTR(o);
}
static MP_DEFINE_CONST_FUN_OBJ_3(m_owner_obj, m_owner);

// arith(op, a, b): a new list with a[i] op b[i], for numpy.py. a and b are
// lists of the same length; b may be a number. op: 0 +, 1 -, 2 *, 3 /, 4 //,
// 5 %, 6 **, 7 <, 8 <=, 9 >, 10 >=, 11 ==, 12 !=, 13 &, 14 |, 15 ^, 16 the
// larger, 17 the smaller; + 32: b op a.
static mp_obj_t m_arith(mp_obj_t op_in, mp_obj_t a_in, mp_obj_t b_in) {
    static const uint8_t ops[] = {
        MP_BINARY_OP_ADD, MP_BINARY_OP_SUBTRACT, MP_BINARY_OP_MULTIPLY, MP_BINARY_OP_TRUE_DIVIDE,
        MP_BINARY_OP_FLOOR_DIVIDE, MP_BINARY_OP_MODULO, MP_BINARY_OP_POWER, MP_BINARY_OP_LESS, MP_BINARY_OP_LESS_EQUAL,
        MP_BINARY_OP_MORE, MP_BINARY_OP_MORE_EQUAL, MP_BINARY_OP_EQUAL, MP_BINARY_OP_NOT_EQUAL, MP_BINARY_OP_AND,
        MP_BINARY_OP_OR, MP_BINARY_OP_XOR,
    };
    mp_int_t op = mp_obj_get_int(op_in) & 31;
    bool swap = mp_obj_get_int(op_in) & 32;
    size_t n, m;
    mp_obj_t *a, *b = NULL;
    mp_obj_get_array(a_in, &n, &a);
    if (mp_obj_is_type(b_in, &mp_type_list)) {
        mp_obj_get_array(b_in, &m, &b);
        if (m != n) mp_raise_ValueError(MP_ERROR_TEXT("shapes do not fit together"));
    }
    mp_obj_t list = mp_obj_new_list(n, NULL);
    mp_obj_list_t *l = MP_OBJ_TO_PTR(list);
    for (size_t i = 0; i < n; i++) l->items[i] = mp_const_none;
    for (size_t i = 0; i < n; i++) {
        mp_obj_t x = a[i], y = b ? b[i] : b_in;
        if (swap) {
            mp_obj_t t = x;
            x = y;
            y = t;
        }
        if (op >= 16) {
            bool more = mp_obj_is_true(mp_binary_op(MP_BINARY_OP_MORE, x, y));
            l->items[i] = more == (op == 16) ? x : y;
        } else {
            l->items[i] = mp_binary_op(ops[op], x, y);
        }
    }
    return list;
}
static MP_DEFINE_CONST_FUN_OBJ_3(m_arith_obj, m_arith);

uint32_t port_psram_free(void);
static mp_obj_t m_psram_free(void) { return mp_obj_new_int(port_psram_free()); }
static MP_DEFINE_CONST_FUN_OBJ_0(m_psram_free_obj, m_psram_free);

// deflate(data): made smaller (zlib format), or None if that saves too little.
size_t pyxel_c_deflate(const uint8_t *data, size_t n, uint8_t *out, size_t size);
static mp_obj_t m_deflate(mp_obj_t data) {
    mp_buffer_info_t b;
    mp_get_buffer_raise(data, &b, MP_BUFFER_READ);
    size_t size = b.len - b.len / 4, n = 0;
    uint8_t *out = m_new_maybe(uint8_t, size + 1);
    if (out && size) n = pyxel_c_deflate(b.buf, b.len, out, size);
    mp_obj_t r = n ? mp_obj_new_bytes(out, n) : mp_const_none;
    m_del(uint8_t, out, size + 1);
    return r;
}
static MP_DEFINE_CONST_FUN_OBJ_1(m_deflate_obj, m_deflate);

// inflate(data, n): the n bytes that deflate() made smaller. (As bytes: a
// BytesIO uses them where they are, but would copy a bytearray.)
bool pyxel_c_inflate(const uint8_t *data, size_t n, uint8_t *out, size_t size);
static mp_obj_t m_inflate(mp_obj_t data, mp_obj_t n) {
    mp_buffer_info_t b;
    mp_get_buffer_raise(data, &b, MP_BUFFER_READ);
    vstr_t v;
    vstr_init_len(&v, mp_obj_get_int(n));
    if (!pyxel_c_inflate(b.buf, b.len, (uint8_t *)v.buf, v.len)) mp_raise_ValueError(NULL);
    return mp_obj_new_bytes_from_vstr(&v);
}
static MP_DEFINE_CONST_FUN_OBJ_2(m_inflate_obj, m_inflate);

// psram_largest(): the largest piece of PSRAM in one part, about.
void *port_try_malloc(size_t size);
static mp_obj_t m_psram_largest(void) {
    size_t yes = 0;
    for (size_t step = 4 << 20; step >= 16384; step /= 2) {
        void *p = port_try_malloc(yes + step);
        if (p) yes += step;
        free(p);
    }
    return mp_obj_new_int(yes);
}
static MP_DEFINE_CONST_FUN_OBJ_0(m_psram_largest_obj, m_psram_largest);

int32_t pyxel_c_btnv(uint32_t key);
static mp_obj_t m_btnv(mp_obj_t key) { return mp_obj_new_int(pyxel_c_btnv(mp_obj_get_int_truncated(key))); }
static MP_DEFINE_CONST_FUN_OBJ_1(m_btnv_obj, m_btnv);

// Between two games: memory that the engine would keep.
void pyxel_c_release(void);
static mp_obj_t m_release(void) { let_go_later(); pyxel_c_release(); return mp_const_none; }
static MP_DEFINE_CONST_FUN_OBJ_0(m_release_obj, m_release);

static const mp_rom_map_elem_t table[] = {
    { MP_ROM_QSTR(MP_QSTR_release), MP_ROM_PTR(&m_release_obj) },
    { MP_ROM_QSTR(MP_QSTR_btnv), MP_ROM_PTR(&m_btnv_obj) },
    { MP_ROM_QSTR(MP_QSTR_deflate), MP_ROM_PTR(&m_deflate_obj) },
    { MP_ROM_QSTR(MP_QSTR_inflate), MP_ROM_PTR(&m_inflate_obj) },
    { MP_ROM_QSTR(MP_QSTR_psram_largest), MP_ROM_PTR(&m_psram_largest_obj) },
    { MP_ROM_QSTR(MP_QSTR_psram_free), MP_ROM_PTR(&m_psram_free_obj) },
    { MP_ROM_QSTR(MP_QSTR_arith), MP_ROM_PTR(&m_arith_obj) },
    { MP_ROM_QSTR(MP_QSTR_owner), MP_ROM_PTR(&m_owner_obj) },
    { MP_ROM_QSTR(MP_QSTR___name__), MP_ROM_QSTR(MP_QSTR__pyxelmore) },
    { MP_ROM_QSTR(MP_QSTR_set_num_colors), MP_ROM_PTR(&m_set_num_colors_obj) },
    { MP_ROM_QSTR(MP_QSTR_image_draw), MP_ROM_PTR(&m_image_draw_obj) },
    { MP_ROM_QSTR(MP_QSTR_obj_new), MP_ROM_PTR(&m_obj_new_obj) },
    { MP_ROM_QSTR(MP_QSTR_obj_open), MP_ROM_PTR(&m_obj_open_obj) },
    { MP_ROM_QSTR(MP_QSTR_obj_pin), MP_ROM_PTR(&m_obj_pin_obj) },
    { MP_ROM_QSTR(MP_QSTR_bank_set), MP_ROM_PTR(&m_bank_set_obj) },
    { MP_ROM_QSTR(MP_QSTR_bank_len), MP_ROM_PTR(&m_bank_len_obj) },
    { MP_ROM_QSTR(MP_QSTR_num), MP_ROM_PTR(&m_num_obj) },
    { MP_ROM_QSTR(MP_QSTR_nums), MP_ROM_PTR(&m_nums_obj) },
    { MP_ROM_QSTR(MP_QSTR_music_clear), MP_ROM_PTR(&m_music_clear_obj) },
    { MP_ROM_QSTR(MP_QSTR_sound_put), MP_ROM_PTR(&m_sound_put_obj) },
    { MP_ROM_QSTR(MP_QSTR_play), MP_ROM_PTR(&m_play_obj) },
    { MP_ROM_QSTR(MP_QSTR_playm), MP_ROM_PTR(&m_playm_obj) },
    { MP_ROM_QSTR(MP_QSTR_stop), MP_ROM_PTR(&m_stop_obj) },
    { MP_ROM_QSTR(MP_QSTR_play_pos), MP_ROM_PTR(&m_play_pos_obj) },
    { MP_ROM_QSTR(MP_QSTR_gen_bgm), MP_ROM_PTR(&m_gen_bgm_obj) },
    { MP_ROM_QSTR(MP_QSTR_tilemap_draw), MP_ROM_PTR(&m_tilemap_draw_obj) },
    { MP_ROM_QSTR(MP_QSTR_tilemap_set), MP_ROM_PTR(&m_tilemap_set_obj) },
    { MP_ROM_QSTR(MP_QSTR_tilemap_load), MP_ROM_PTR(&m_tilemap_load_obj) },
    { MP_ROM_QSTR(MP_QSTR_collide), MP_ROM_PTR(&m_collide_obj) },
    { MP_ROM_QSTR(MP_QSTR_tilemap_blt), MP_ROM_PTR(&m_tilemap_blt_obj) },
    { MP_ROM_QSTR(MP_QSTR_image_put), MP_ROM_PTR(&m_image_put_obj) },
    { MP_ROM_QSTR(MP_QSTR_text), MP_ROM_PTR(&m_text_obj) },
    { MP_ROM_QSTR(MP_QSTR_image_text), MP_ROM_PTR(&m_image_text_obj) },
    { MP_ROM_QSTR(MP_QSTR_text_width), MP_ROM_PTR(&m_text_width_obj) },
    { MP_ROM_QSTR(MP_QSTR_load_pal), MP_ROM_PTR(&m_load_pal_obj) },
    { MP_ROM_QSTR(MP_QSTR_data), MP_ROM_PTR(&m_data_obj) },
    { MP_ROM_QSTR(MP_QSTR_sin), MP_ROM_PTR(&m_sin_obj) },
    { MP_ROM_QSTR(MP_QSTR_cos), MP_ROM_PTR(&m_cos_obj) },
    { MP_ROM_QSTR(MP_QSTR_ceil), MP_ROM_PTR(&m_ceil_obj) },
    { MP_ROM_QSTR(MP_QSTR_floor), MP_ROM_PTR(&m_floor_obj) },
    { MP_ROM_QSTR(MP_QSTR_rseed), MP_ROM_PTR(&m_rseed_obj) },
    { MP_ROM_QSTR(MP_QSTR_nseed), MP_ROM_PTR(&m_nseed_obj) },
    { MP_ROM_QSTR(MP_QSTR_atan2), MP_ROM_PTR(&m_atan2_obj) },
    { MP_ROM_QSTR(MP_QSTR_rndi), MP_ROM_PTR(&m_rndi_obj) },
    { MP_ROM_QSTR(MP_QSTR_rndf), MP_ROM_PTR(&m_rndf_obj) },
    { MP_ROM_QSTR(MP_QSTR_set_btn), MP_ROM_PTR(&m_set_btn_obj) },
    { MP_ROM_QSTR(MP_QSTR_set_mouse), MP_ROM_PTR(&m_set_mouse_obj) },
    { MP_ROM_QSTR(MP_QSTR_sqrt), MP_ROM_PTR(&m_sqrt_obj) },
    { MP_ROM_QSTR(MP_QSTR_sgn), MP_ROM_PTR(&m_sgn_obj) },
    { MP_ROM_QSTR(MP_QSTR_clamp), MP_ROM_PTR(&m_clamp_obj) },
    { MP_ROM_QSTR(MP_QSTR_noise), MP_ROM_PTR(&m_noise_obj) },
};
static MP_DEFINE_CONST_DICT(globals, table);
const mp_obj_module_t more_module = { .base = { &mp_type_module }, .globals = (mp_obj_dict_t *)&globals };
MP_REGISTER_MODULE(MP_QSTR__pyxelmore, more_module);
