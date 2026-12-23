// M5Stack Tab5 port of Pyxel's Rust core.
//
// Two directions:
//   C -> Rust : pyxel_c_*    (implemented in rust/src/lib.rs, libpyxel_tab5.a)
//   Rust -> C : pyxel_port_* (implemented in pyxel_port.c, called by
//               pyxel-core/src/platform/esp.rs)
#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include "esp_err.h"

#ifdef __cplusplus
extern "C" {
#endif

// ---- Board ----------------------------------------------------------------

typedef enum {
    TAB5_PANEL_UNKNOWN = 0,
    TAB5_PANEL_ILI9881C,  // early units, GT911 touch
    TAB5_PANEL_ST7123,    // later units, ST7123 touch (0x55)
    TAB5_PANEL_ST7121,
} tab5_panel_t;

// I2C, IO expander, MIPI-DSI panel (auto-detected), backlight, touch.
esp_err_t tab5_board_init(void);
tab5_panel_t tab5_board_panel(void);
const char *tab5_board_panel_name(void);
// RGB565 framebuffer of the panel in its native orientation (720 x 1280).
uint16_t *tab5_board_framebuffer(void);
void tab5_board_framebuffer_flush(void *start, size_t bytes);
void tab5_board_backlight(int percent);
// Native panel coordinates (0..719, 0..1279). Returns true while touched.
bool tab5_board_touch(int *x, int *y);
// Up to `max` touch points in native panel coordinates; returns the count.
int tab5_board_touch_points(int *xs, int *ys, int max);
// Speaker (ES8388). Blocking write of interleaved stereo i16 frames.
esp_err_t tab5_board_audio_init(uint32_t sample_rate);
void tab5_board_audio_write(const int16_t *stereo, size_t frames);
void tab5_board_audio_volume(int percent);   // 0-100, saved in NVS
int tab5_board_audio_get_volume(void);
// e.g. "ST7123/probe RST:BROWNOUT" (panel / how it was found / last reset reason)
const char *tab5_board_boot_info(void);
// The previous boot: "PREV ST7123/probe RST:BOD STG:6"
const char *tab5_board_prev_boot_info(void);
typedef enum {
    TAB5_STAGE_BOOT = 1,     // board init started
    TAB5_STAGE_PANEL = 2,    // panel type decided
    TAB5_STAGE_DISPLAY = 3,  // panel initialized, framebuffer ready
    TAB5_STAGE_TOUCH = 4,    // board init finished
    TAB5_STAGE_FRAME = 5,    // first Pyxel frame shown
    TAB5_STAGE_RUNNING = 6,  // 300 frames shown
} tab5_boot_stage_t;
void tab5_board_mark_stage(tab5_boot_stage_t stage);
// "BAT 7.62V MIN 7.41V@3" (battery rail via INA226), "BAT none (1.01V)" without battery
const char *tab5_board_power_info(void);
const char *tab5_board_prev_power_info(void);
int tab5_board_bus_mv(void);
// Small persistent values (NVS namespace "pyxel_tab5"), e.g. a high score.
uint32_t tab5_board_get_u32(const char *key, uint32_t def);
void tab5_board_set_u32(const char *key, uint32_t value);

#define TAB5_PANEL_W 720
#define TAB5_PANEL_H 1280

// ---- Rust -> C (used by the engine's esp platform) ------------------------

typedef struct {
    bool pressed;
    int32_t x;
    int32_t y;
} pyxel_port_touch_t;

uint32_t pyxel_port_ticks_ms(void);
// 'H' = frames are scaled by the PPA hardware, 'C' = on the CPU, '-' = none yet.
char pyxel_port_present_mode(void);
void pyxel_port_delay_ms(uint32_t ms);
void pyxel_port_display_size(uint32_t *width, uint32_t *height);
void pyxel_port_set_title(const char *title);
void pyxel_port_present(const uint8_t *indices, uint32_t width, uint32_t height,
                        const uint32_t *palette, uint32_t num_colors,
                        int32_t screen_x, int32_t screen_y, float screen_scale);
bool pyxel_port_read_touch(pyxel_port_touch_t *touch);
// Keys held right now (on-screen gamepad), Pyxel key codes; returns the count.
uint32_t pyxel_port_read_keys(uint32_t *keys, uint32_t max);
// On-screen gamepad in the side borders: 0 off, 1 when there is room (default).
void pyxel_port_set_vpad(int mode);
// HOME (gamepad HOME button held 1 s, or top-left corner held 2 s).
bool pyxel_port_exit_requested(void);
void pyxel_port_clear_exit(void);
bool pyxel_port_audio_start(uint32_t sample_rate, uint32_t buffer_size);
void pyxel_port_audio_pause(bool paused);
void pyxel_port_audio_stop(void);
void pyxel_port_audio_lock(void);
void pyxel_port_audio_unlock(void);
// Implemented in Rust: fill `len` mono i16 samples (call with the lock held).
void pyxel_port_audio_fill(int16_t *buf, uint32_t len);

// ---- C -> Rust (Pyxel API subset) -----------------------------------------

typedef void (*pyxel_c_callback_t)(void *ctx);

bool pyxel_c_init(uint32_t width, uint32_t height, const char *title, uint32_t fps);
void pyxel_c_run(pyxel_c_callback_t update, pyxel_c_callback_t draw, void *ctx);
void pyxel_c_flip(void);
void pyxel_c_quit(void);
void pyxel_c_cls(uint8_t col);
void pyxel_c_pset(float x, float y, uint8_t col);
void pyxel_c_line(float x1, float y1, float x2, float y2, uint8_t col);
void pyxel_c_rect(float x, float y, float w, float h, uint8_t col);
void pyxel_c_rectb(float x, float y, float w, float h, uint8_t col);
void pyxel_c_circ(float x, float y, float r, uint8_t col);
void pyxel_c_circb(float x, float y, float r, uint8_t col);
void pyxel_c_tri(float x1, float y1, float x2, float y2, float x3, float y3, uint8_t col);
void pyxel_c_text(float x, float y, const char *s, uint8_t col);
bool pyxel_c_btn(uint32_t key);
bool pyxel_c_btnp(uint32_t key);
int32_t pyxel_c_mouse_x(void);
int32_t pyxel_c_mouse_y(void);
uint32_t pyxel_c_frame_count(void);
uint32_t pyxel_c_mouse_button_left(void);
// Sound: play Pyxel MML on a channel (0-3), stop a channel (-1 = all).
bool pyxel_c_play_mml(uint32_t ch, const char *mml, bool loop);
void pyxel_c_stop(int32_t ch);

// ---- Pyxel Cube (3D), immediate mode (rust/src/cube.rs) --------------------
// Right-handed, +Y up, camera looks along -Z. Angles in degrees.
// Draw calls are valid between pyxel_c_cube_begin() and pyxel_c_cube_end().
void pyxel_c_cube_camera(float ex, float ey, float ez, float tx, float ty, float tz, float fov);
void pyxel_c_cube_light(float dx, float dy, float dz);
void pyxel_c_cube_rebuild_shading(void);
void pyxel_c_cube_shaded(bool on);
void pyxel_c_cube_dither(float alpha);
bool pyxel_c_cube_begin(int32_t x, int32_t y, int32_t w, int32_t h, int32_t clear_col);
void pyxel_c_cube_end(void);
void pyxel_c_cube_box(float x, float y, float z, float sx, float sy, float sz, float rx, float ry, float rz,
                      int32_t col);
void pyxel_c_cube_boxb(float x, float y, float z, float sx, float sy, float sz, float rx, float ry, float rz,
                       int32_t col);
void pyxel_c_cube_sphere(float x, float y, float z, float r, int32_t col);
void pyxel_c_cube_sphereb(float x, float y, float z, float r, int32_t col);
void pyxel_c_cube_line(float x1, float y1, float z1, float x2, float y2, float z2, int32_t col);
void pyxel_c_cube_tri(float x1, float y1, float z1, float x2, float y2, float z2, float x3, float y3, float z3,
                      int32_t col);
void pyxel_c_cube_rect(float x, float y, float z, float w, float h, float rx, float ry, float rz, int32_t col);
void pyxel_c_cube_circ(float x, float y, float z, float r, int32_t col);
void pyxel_c_cube_text(float x, float y, float z, const char *s, int32_t col);

#ifdef __cplusplus
}
#endif
