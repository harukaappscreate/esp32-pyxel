// `_board`: what the launcher needs from the board. And what modpyxel.c, made
// for the Tab5, asks for.
// Copyright (c) 2026 haruka_apps. MIT License.
#include "py/mperrno.h"
#include "py/runtime.h"
#include "extmod/vfs.h"
#include "pyxel_c_ext.h"
#include "tab5_pyxel.h"

esp_err_t tab5_board_init(void) { return ESP_OK; }
const char *tab5_board_boot_info(void) { return "ESP32-S3"; }
const char *tab5_board_power_info(void) { return ""; }
const char *tab5_board_prev_boot_info(void) { return ""; }
const char *tab5_board_prev_power_info(void) { return ""; }

void cube_dash_main(void);                  // the game in C
void port_touch_pad(bool on);               // main.rs: buttons become touches
void port_expect_screen(uint32_t w, uint32_t h);
uint32_t port_sram_free(void);
uint32_t port_large_stack_used(void);     // port.c

// The game in C calls these instead of pyxel_c_init and pyxel_c_run: the
// launcher has started Pyxel already, and BACK must end the game.
bool port_c_init(uint32_t w, uint32_t h, const char *title, uint32_t fps) {
    pyxel_c_quit();
    pyxel_port_clear_exit();
    port_expect_screen(w, h);
    return pyxel_c_reinit(w, h, title, fps);
}
static pyxel_c_callback_t s_update;
static void update_or_quit(void *game) {
    if (pyxel_port_exit_requested()) {
        pyxel_port_clear_exit();
        pyxel_c_quit();
    } else {
        s_update(game);
    }
}
void port_c_run(pyxel_c_callback_t update, pyxel_c_callback_t draw, void *game) {
    s_update = update;
    pyxel_c_run(update_or_quit, draw, game);
}

static mp_obj_t b_cube_dash(void) {
    port_touch_pad(true);
    cube_dash_main();
    port_touch_pad(false);
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_0(b_cube_dash_obj, b_cube_dash);

static mp_obj_t b_sram_free(void) { return mp_obj_new_int(port_sram_free()); }
static MP_DEFINE_CONST_FUN_OBJ_0(b_sram_free_obj, b_sram_free);

// ---- What reads files needs the large stack (see port.c). modpyxel.c and
// modcube.c call these instead of pyxel_c_*.
void on_large_stack(void (*f)(void *), void *arg);
int32_t pyxel_c_image_from_file(const char *path, bool incl_colors);
int32_t pyxel_c_cube_mesh_load(const char *path, int32_t colkey, float fps);

struct load { const char *path; bool a, b, c, d; bool ok; };
static void do_load(void *arg) {
    struct load *l = arg;
    l->ok = pyxel_c_load(l->path, l->a, l->b, l->c, l->d);
}
bool port_l_load(const char *path, bool a, bool b, bool c, bool d) {
    struct load l = { path, a, b, c, d, false };
    on_large_stack(do_load, &l);
    return l.ok;
}
struct image { const char *path; uint32_t img; int32_t x, y; bool colors; int32_t result; };
static void do_image_load(void *arg) {
    struct image *i = arg;
    i->result = pyxel_c_image_load(i->img, i->x, i->y, i->path, i->colors);
}
bool port_l_image_load(uint32_t img, int32_t x, int32_t y, const char *path, bool colors) {
    struct image i = { path, img, x, y, colors, 0 };
    on_large_stack(do_image_load, &i);
    return i.result;
}
static void do_image_from_file(void *arg) {
    struct image *i = arg;
    i->result = pyxel_c_image_from_file(i->path, i->colors);
}
int32_t port_l_image_from_file(const char *path, bool colors) {
    struct image i = { path, 0, 0, 0, colors, 0 };
    on_large_stack(do_image_from_file, &i);
    return i.result;
}
struct mesh { const char *path; int32_t colkey; float fps; int32_t result; };
static void do_mesh_load(void *arg) {
    struct mesh *m = arg;
    m->result = pyxel_c_cube_mesh_load(m->path, m->colkey, m->fps);
}
int32_t port_l_cube_mesh_load(const char *path, int32_t colkey, float fps) {
    struct mesh m = { path, colkey, fps, 0 };
    on_large_stack(do_mesh_load, &m);
    return m.result;
}

static mp_obj_t b_stack_used(void) { return mp_obj_new_int(port_large_stack_used()); }
static MP_DEFINE_CONST_FUN_OBJ_0(b_stack_used_obj, b_stack_used);

// ---- The files of the USB drive, as a block device for vfs.VfsFat.
uint32_t port_files_size(void);             // main.rs; 0 if there is no partition
bool port_files_read(uint32_t offset, void *to, uint32_t len);
_Noreturn void port_usb_drive(void);

#define BLOCK 512
static mp_obj_t files_readblocks(size_t n_args, const mp_obj_t *args) {
    mp_buffer_info_t to;
    mp_get_buffer_raise(args[2], &to, MP_BUFFER_WRITE);
    uint32_t offset = mp_obj_get_int(args[1]) * BLOCK + (n_args > 3 ? mp_obj_get_int(args[3]) : 0);
    return MP_OBJ_NEW_SMALL_INT(port_files_read(offset, to.buf, to.len) ? 0 : -MP_EIO);
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(files_readblocks_obj, 3, 4, files_readblocks);

static mp_obj_t files_ioctl(mp_obj_t self, mp_obj_t op, mp_obj_t arg) {
    switch (mp_obj_get_int(op)) {
        case MP_BLOCKDEV_IOCTL_BLOCK_COUNT: return MP_OBJ_NEW_SMALL_INT(port_files_size() / BLOCK);
        case MP_BLOCKDEV_IOCTL_BLOCK_SIZE: return MP_OBJ_NEW_SMALL_INT(BLOCK);
        default: return MP_OBJ_NEW_SMALL_INT(0);
    }
}
static MP_DEFINE_CONST_FUN_OBJ_3(files_ioctl_obj, files_ioctl);

static const mp_rom_map_elem_t files_table[] = {
    { MP_ROM_QSTR(MP_QSTR_readblocks), MP_ROM_PTR(&files_readblocks_obj) },
    { MP_ROM_QSTR(MP_QSTR_ioctl), MP_ROM_PTR(&files_ioctl_obj) },
};
static MP_DEFINE_CONST_DICT(files_dict, files_table);
static MP_DEFINE_CONST_OBJ_TYPE(files_type, MP_QSTR_Files, MP_TYPE_FLAG_NONE, locals_dict, &files_dict);
static const mp_obj_base_t files_obj = { &files_type };

// Restart as a USB drive.
static mp_obj_t b_usb_drive(void) { port_usb_drive(); }
static MP_DEFINE_CONST_FUN_OBJ_0(b_usb_drive_obj, b_usb_drive);

// Did the last game end because the memory was full? (Told once.)
uint32_t port_last_word(void);
static mp_obj_t b_last_word(void) { return mp_obj_new_int(port_last_word()); }
static MP_DEFINE_CONST_FUN_OBJ_0(b_last_word_obj, b_last_word);
void port_in_game(bool yes);
static mp_obj_t b_in_game(mp_obj_t yes) { port_in_game(mp_obj_is_true(yes)); return mp_const_none; }
static MP_DEFINE_CONST_FUN_OBJ_1(b_in_game_obj, b_in_game);
uint32_t port_psram_free(void);
static mp_obj_t b_psram_free(void) { return mp_obj_new_int(port_psram_free()); }
static MP_DEFINE_CONST_FUN_OBJ_0(b_psram_free_obj, b_psram_free);

static const mp_rom_map_elem_t table[] = {
    { MP_ROM_QSTR(MP_QSTR_last_word), MP_ROM_PTR(&b_last_word_obj) },
    { MP_ROM_QSTR(MP_QSTR_in_game), MP_ROM_PTR(&b_in_game_obj) },
    { MP_ROM_QSTR(MP_QSTR_psram_free), MP_ROM_PTR(&b_psram_free_obj) },
    { MP_ROM_QSTR(MP_QSTR___name__), MP_ROM_QSTR(MP_QSTR__board) },
    { MP_ROM_QSTR(MP_QSTR_cube_dash), MP_ROM_PTR(&b_cube_dash_obj) },
    { MP_ROM_QSTR(MP_QSTR_files), MP_ROM_PTR(&files_obj) },
    { MP_ROM_QSTR(MP_QSTR_usb_drive), MP_ROM_PTR(&b_usb_drive_obj) },
    { MP_ROM_QSTR(MP_QSTR_large_stack_used), MP_ROM_PTR(&b_stack_used_obj) },
    { MP_ROM_QSTR(MP_QSTR_sram_free), MP_ROM_PTR(&b_sram_free_obj) },
};
static MP_DEFINE_CONST_DICT(globals, table);
const mp_obj_module_t board_module = { .base = { &mp_type_module }, .globals = (mp_obj_dict_t *)&globals };
MP_REGISTER_MODULE(MP_QSTR__board, board_module);
