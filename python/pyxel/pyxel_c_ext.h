// The rest of the C ABI in rust/src/lib.rs (tab5_pyxel.h has the original subset).
#pragma once
#include <stdbool.h>
#include <stdint.h>

const char *pyxel_c_last_error(void);
uint32_t pyxel_c_width(void);
uint32_t pyxel_c_height(void);
uint8_t pyxel_c_pget(float x, float y);
void pyxel_c_elli(float x, float y, float w, float h, uint8_t col);
void pyxel_c_ellib(float x, float y, float w, float h, uint8_t col);
void pyxel_c_trib(float x1, float y1, float x2, float y2, float x3, float y3, uint8_t col);
void pyxel_c_fill(float x, float y, uint8_t col);
void pyxel_c_camera(float x, float y, bool reset);
void pyxel_c_clip(float x, float y, float w, float h, bool reset);
void pyxel_c_pal(uint8_t src, uint8_t dst, bool reset);
void pyxel_c_dither(float alpha);
uint32_t pyxel_c_num_images(void);
uint32_t pyxel_c_num_tilemaps(void);
bool pyxel_c_blt(float x, float y, uint32_t img, float u, float v, float w, float h, int32_t colkey,
                 float rotate, float scale);
bool pyxel_c_bltm(float x, float y, uint32_t tm, float u, float v, float w, float h, int32_t colkey,
                  float rotate, float scale);
bool pyxel_c_image_set(uint32_t img, int32_t x, int32_t y, const char *const *rows, uint32_t n);
int32_t pyxel_c_image_pget(uint32_t img, float x, float y);
void pyxel_c_image_pset(uint32_t img, float x, float y, uint8_t col);
bool pyxel_c_tilemap_pget(uint32_t tm, float x, float y, int32_t *tx, int32_t *ty);
void pyxel_c_tilemap_pset(uint32_t tm, float x, float y, int32_t tx, int32_t ty);
bool pyxel_c_load(const char *path, bool excl_images, bool excl_tilemaps, bool excl_sounds, bool excl_musics);
uint32_t pyxel_c_num_colors(void);
uint32_t pyxel_c_get_color(uint32_t i);
void pyxel_c_set_color(uint32_t i, uint32_t rgb);
bool pyxel_c_btnp_ex(uint32_t key, int32_t hold, int32_t repeat);
bool pyxel_c_btnr(uint32_t key);
uint32_t pyxel_c_num_sounds(void);
uint32_t pyxel_c_num_musics(void);
uint32_t pyxel_c_num_channels(void);
bool pyxel_c_sound_set(uint32_t snd, const char *notes, const char *tones, const char *volumes,
                       const char *effects, uint32_t speed);
bool pyxel_c_sound_mml(uint32_t snd, const char *code);
bool pyxel_c_play(uint32_t ch, const uint32_t *seq, uint32_t n, bool loop, bool resume);
bool pyxel_c_playm(uint32_t msc, bool loop);
bool pyxel_c_music_set(uint32_t msc, const uint32_t *data, const uint32_t *lens, uint32_t nseq);
bool pyxel_c_play_pos(uint32_t ch, uint32_t *snd, float *sec);
bool pyxel_c_image_load(uint32_t img, int32_t x, int32_t y, const char *path, bool incl_colors);
bool pyxel_c_reinit(uint32_t width, uint32_t height, const char *title, uint32_t fps);

