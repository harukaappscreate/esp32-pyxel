// CUBE DASH: a small touch-controlled 3D runner drawn with Pyxel Cube.
//
// Tap the left third of the screen to move left, the right third to move
// right, the middle to jump. Dodge red blocks (jump over them) and orange
// walls (change lanes), collect yellow coins. The high score is kept in NVS.
#include <math.h>
#include <stdio.h>
#include <string.h>
#include "tab5_pyxel.h"
#include "cube_dash.h"

#define W 256  // 256x144 is 1280x720 at x5: fills the landscape panel
#define H 144

#define LANES      3
#define LANE_W     14.0f
#define SPAWN_Z    -190.0f
#define FADE_LEN   40.0f
#define MAX_OBJ    64
#define MAX_SPARK  64
#define DT         (1.0f / 30.0f)
#define GRAVITY    320.0f
#define JUMP_V     105.0f
#define PLAYER_S   8.0f

enum { ST_TITLE, ST_PLAY, ST_OVER };
enum { OBJ_NONE, OBJ_BLOCK, OBJ_WALL, OBJ_COIN };

typedef struct {
    uint8_t type, lane;
    float z;
} obj_t;

typedef struct {
    float x, y, z, vx, vy, vz;
    int life;
    uint8_t col;
} spark_t;

typedef struct {
    int state, timer;
    int lane;
    float px, py, vy, spin;
    float speed, dist, next_row, scroll;
    int coins, score, best, shake;
    bool new_best;
    obj_t obj[MAX_OBJ];
    spark_t spark[MAX_SPARK];
    uint32_t rng;
    uint32_t fps_t0;
    int fps_frames, fps;
} game_t;

// ---- Sound (original, Pyxel MML) -------------------------------------------

static const char *BGM_LEAD = "T150 @2 V50 Q60 L8 O4 A >C E A E C <A >C <G B >D G D <B G B "
                              "F A >C F C <A F A E G B >E <B G E G";
static const char *BGM_BASS = "T150 @0 V100 Q80 L4 O2 A A A A G G G G F F F F E E E E";
static const char *SE_JUMP = "T240 @1 V70 L32 O4 C G >C G";
static const char *SE_MOVE = "T240 @0 V80 L64 O5 C G";
static const char *SE_COIN = "T240 @1 V70 L32 O6 E B >E";
static const char *SE_CRASH = "T120 @3 V120 L16 O3 C <G E C R";
static const char *SE_START = "T200 @1 V70 L16 O5 C E G >C8";
static const char *SE_TAP = "T240 @2 V70 L32 O6 C G";

static void bgm_start(void)
{
    pyxel_c_play_mml(0, BGM_LEAD, true);
    pyxel_c_play_mml(1, BGM_BASS, true);
}

// ---- Helpers --------------------------------------------------------------

static uint32_t rnd(game_t *g)
{
    uint32_t x = g->rng;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    return g->rng = x;
}

static float rndf(game_t *g)
{
    return (rnd(g) & 0xFFFF) / 65535.0f;
}

static float lane_x(int lane)
{
    return (lane - 1) * LANE_W;
}

static void panel(int y, int h)
{
    pyxel_c_rect(W / 2 - 70, y, 140, h, 0);
    pyxel_c_rectb(W / 2 - 70, y, 140, h, 5);
}

static void text_center(int y, const char *s, int col)
{
    int x = W / 2 - (int)strlen(s) * 2;
    pyxel_c_text(x + 1, y + 1, s, 0);
    pyxel_c_text(x, y, s, col);
}

static void add_obj(game_t *g, int type, int lane, float z)
{
    for (int i = 0; i < MAX_OBJ; i++) {
        if (g->obj[i].type == OBJ_NONE) {
            g->obj[i] = (obj_t){.type = type, .lane = lane, .z = z};
            return;
        }
    }
}

static void burst(game_t *g, float x, float y, float z, int n, uint8_t col, float power)
{
    for (int k = 0; k < n; k++) {
        for (int i = 0; i < MAX_SPARK; i++) {
            spark_t *s = &g->spark[i];
            if (s->life <= 0) {
                *s = (spark_t){
                    .x = x, .y = y, .z = z,
                    .vx = (rndf(g) - 0.5f) * power,
                    .vy = rndf(g) * power * 0.8f + 10,
                    .vz = (rndf(g) - 0.5f) * power,
                    .life = 12 + (int)(rndf(g) * 12),
                    .col = col,
                };
                break;
            }
        }
    }
}

// ---- Game flow --------------------------------------------------------------

static void reset_run(game_t *g)
{
    memset(g->obj, 0, sizeof g->obj);
    memset(g->spark, 0, sizeof g->spark);
    g->lane = 1;
    g->px = 0;
    g->py = g->vy = g->spin = 0;
    g->speed = 70;
    g->dist = 0;
    g->next_row = 60;
    g->coins = g->score = 0;
    g->shake = 0;
    g->timer = 0;
    g->new_best = false;
}

// One row of the course: at most two lanes blocked, coins in a free lane.
static void spawn_row(game_t *g)
{
    int blocked = rnd(g) % 3;  // 0: coins only, 1: one obstacle, 2: two obstacles
    if (g->dist < 150 && blocked == 2) blocked = 1;
    int free_lane = rnd(g) % LANES;
    int others[2], n = 0;
    for (int lane = 0; lane < LANES; lane++) {
        if (lane != free_lane) others[n++] = lane;
    }
    if (rnd(g) % 2) {
        int t = others[0];
        others[0] = others[1];
        others[1] = t;
    }
    for (int k = 0; k < blocked; k++) {
        int type = (rndf(g) < 0.4f && g->dist > 300) ? OBJ_WALL : OBJ_BLOCK;
        add_obj(g, type, others[k], SPAWN_Z);
    }
    if (rnd(g) % 3 != 0) {
        for (int k = 0; k < 3; k++) add_obj(g, OBJ_COIN, free_lane, SPAWN_Z - k * 9.0f);
    }
}

static void crash(game_t *g)
{
    g->state = ST_OVER;
    g->timer = 0;
    g->shake = 14;
    burst(g, g->px, 4 + g->py, 0, 24, 11, 60);
    burst(g, g->px, 4 + g->py, 0, 12, 7, 50);
    pyxel_c_stop(0);
    pyxel_c_stop(1);
    pyxel_c_play_mml(3, SE_CRASH, false);
    if (g->score > g->best) {
        g->best = g->score;
        g->new_best = true;
        tab5_board_set_u32("cd_best", (uint32_t)g->best);
    }
}

// Volume buttons in the top-right corner (screen coordinates).
#define VOL_X 208
#define VOL_Y 2
#define VOL_BW 12
#define VOL_BH 9

static bool volume_tap(int mx, int my)
{
    if (my < VOL_Y || my >= VOL_Y + VOL_BH) return false;
    int vol = tab5_board_audio_get_volume();
    if (mx >= VOL_X && mx < VOL_X + VOL_BW) {
        tab5_board_audio_volume(vol - 10);
    } else if (mx >= VOL_X + 34 && mx < VOL_X + 34 + VOL_BW) {
        tab5_board_audio_volume(vol + 10);
    } else {
        return false;
    }
    pyxel_c_play_mml(3, SE_TAP, false);
    return true;
}

static void update_play(game_t *g, bool tap, int mx)
{
    if (tap) {
        if (mx < W / 3) {
            if (g->lane > 0) {
                g->lane--;
                pyxel_c_play_mml(2, SE_MOVE, false);
            }
        } else if (mx >= W * 2 / 3) {
            if (g->lane < LANES - 1) {
                g->lane++;
                pyxel_c_play_mml(2, SE_MOVE, false);
            }
        } else if (g->py <= 0.0f) {
            g->vy = JUMP_V;
            pyxel_c_play_mml(2, SE_JUMP, false);
        }
    }

    // Player
    g->px += (lane_x(g->lane) - g->px) * 0.35f;
    g->vy -= GRAVITY * DT;
    g->py += g->vy * DT;
    if (g->py <= 0) {
        g->py = 0;
        g->vy = 0;
    }
    g->spin += g->py > 0 ? 12.0f : 0.0f;
    if (g->py <= 0) g->spin = roundf(g->spin / 90.0f) * 90.0f;

    // Course
    g->speed = fminf(70 + g->dist * 0.025f, 170);
    float step = g->speed * DT;
    g->dist += step;
    g->scroll = fmodf(g->scroll + step, 32.0f);
    while (g->dist >= g->next_row) {
        spawn_row(g);
        g->next_row += fmaxf(26.0f, 52.0f - g->dist * 0.004f);
    }

    for (int i = 0; i < MAX_OBJ; i++) {
        obj_t *o = &g->obj[i];
        if (o->type == OBJ_NONE) continue;
        o->z += step;
        if (o->z > 40) {
            o->type = OBJ_NONE;
            continue;
        }
        float dx = fabsf(lane_x(o->lane) - g->px);
        float dz = fabsf(o->z);
        if (o->type == OBJ_COIN) {
            if (dx < 8 && dz < 6 && g->py < 12) {
                o->type = OBJ_NONE;
                g->coins++;
                burst(g, lane_x(o->lane), 5, o->z, 8, 10, 40);
                pyxel_c_play_mml(3, SE_COIN, false);
            }
        } else if (dx < 9 && dz < 5.5f) {
            bool hit = o->type == OBJ_WALL || g->py < 7.0f;
            if (hit) {
                crash(g);
                return;
            }
        }
    }
    g->score = (int)(g->dist / 10) + g->coins * 10;
}

static void update_sparks(game_t *g)
{
    for (int i = 0; i < MAX_SPARK; i++) {
        spark_t *s = &g->spark[i];
        if (s->life <= 0) continue;
        s->x += s->vx * DT;
        s->y += s->vy * DT;
        s->z += s->vz * DT + (g->state == ST_PLAY ? g->speed * DT : 0);
        s->vy -= 120 * DT;
        s->life--;
    }
}

static void update(void *ctx)
{
    game_t *g = ctx;
    bool tap = pyxel_c_btnp(pyxel_c_mouse_button_left());
    int mx = pyxel_c_mouse_x(), my = pyxel_c_mouse_y();
    if (tap && volume_tap(mx, my)) tap = false;
    g->timer++;

    switch (g->state) {
    case ST_TITLE:
        g->spin += 3;
        if (tap) {
            reset_run(g);
            g->state = ST_PLAY;
            pyxel_c_play_mml(3, SE_START, false);
            bgm_start();
        }
        break;
    case ST_PLAY:
        update_play(g, tap, mx);
        break;
    case ST_OVER:
        if (tap && g->timer > 20) {
            reset_run(g);
            g->state = ST_PLAY;
            pyxel_c_play_mml(3, SE_START, false);
            bgm_start();
        }
        break;
    }
    if (g->shake > 0) g->shake--;
    update_sparks(g);
}

// ---- Drawing ----------------------------------------------------------------

typedef struct {
    float ex, ey, ez, tx, ty, tz;
} cam_t;

static cam_t camera_for(game_t *g)
{
    float sx = 0, sy = 0;
    if (g->shake > 0) {
        sx = (rndf(g) - 0.5f) * g->shake * 0.4f;
        sy = (rndf(g) - 0.5f) * g->shake * 0.4f;
    }
    if (g->state == ST_TITLE) {
        float a = g->timer * 0.012f;
        return (cam_t){sinf(a) * 34, 16, cosf(a) * 34 - 6, 0, 4, -6};
    }
    return (cam_t){g->px * 0.6f + sx, 22 + g->py * 0.15f + sy, 34, g->px * 0.6f, 3, -60};
}

// Screen row of the horizon for a camera with a 60-degree vertical view.
static float horizon_y(const cam_t *c)
{
    float dx = c->tx - c->ex, dz = c->tz - c->ez;
    float tilt = (c->ey - c->ty) / sqrtf(dx * dx + dz * dz);  // tan of the downward pitch
    return H / 2.0f - tilt / tanf(30.0f * (float)M_PI / 180.0f) * (H / 2.0f);
}

// The same perspective as Pyxel Cube (look_at with +Y up, 60-degree vertical
// field of view, viewport = whole screen), for shapes drawn in 2D: the road
// and its lane marks. Pyxel's rasterizer tests every pixel of a triangle's
// bounding box, which is costly for long thin shapes like a road; the 2D
// triangle fill is a cheap scanline fill.
typedef struct {
    float ex, ey, ez;
    float r[3], u[3], f[3];
    float focal;
} view_t;

#define NEAR_Z 1.0f

static view_t view_for(const cam_t *c)
{
    view_t v = {.ex = c->ex, .ey = c->ey, .ez = c->ez};
    float f[3] = {c->tx - c->ex, c->ty - c->ey, c->tz - c->ez};
    float n = sqrtf(f[0] * f[0] + f[1] * f[1] + f[2] * f[2]);
    for (int i = 0; i < 3; i++) v.f[i] = f[i] / n;
    // right = forward x up(0,1,0); up = right x forward
    float r[3] = {-v.f[2], 0, v.f[0]};
    n = sqrtf(r[0] * r[0] + r[2] * r[2]);
    v.r[0] = r[0] / n;
    v.r[1] = 0;
    v.r[2] = r[2] / n;
    v.u[0] = v.r[1] * v.f[2] - v.r[2] * v.f[1];
    v.u[1] = v.r[2] * v.f[0] - v.r[0] * v.f[2];
    v.u[2] = v.r[0] * v.f[1] - v.r[1] * v.f[0];
    v.focal = (H / 2.0f) / tanf(30.0f * (float)M_PI / 180.0f);
    return v;
}

typedef struct {
    float x, y, z;  // view space: right, up, forward (depth)
} vpt_t;

static vpt_t to_view(const view_t *v, float x, float y, float z)
{
    float d[3] = {x - v->ex, y - v->ey, z - v->ez};
    return (vpt_t){
        d[0] * v->r[0] + d[1] * v->r[1] + d[2] * v->r[2],
        d[0] * v->u[0] + d[1] * v->u[1] + d[2] * v->u[2],
        d[0] * v->f[0] + d[1] * v->f[1] + d[2] * v->f[2],
    };
}

// Fill a flat convex polygon (world points), clipped at the near plane.
static void fill_poly(const view_t *v, const float (*pts)[3], int n, int col)
{
    vpt_t in[8], out[12];
    int m = 0;
    for (int i = 0; i < n; i++) in[i] = to_view(v, pts[i][0], pts[i][1], pts[i][2]);
    for (int i = 0; i < n; i++) {
        vpt_t a = in[i], b = in[(i + 1) % n];
        bool ain = a.z >= NEAR_Z, bin = b.z >= NEAR_Z;
        if (ain) out[m++] = a;
        if (ain != bin) {
            float t = (NEAR_Z - a.z) / (b.z - a.z);
            out[m++] = (vpt_t){a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, NEAR_Z};
        }
    }
    if (m < 3) return;
    float sx[12], sy[12];
    for (int i = 0; i < m; i++) {
        sx[i] = W / 2.0f + out[i].x / out[i].z * v->focal;
        sy[i] = H / 2.0f - out[i].y / out[i].z * v->focal;
    }
    for (int i = 1; i + 1 < m; i++) pyxel_c_tri(sx[0], sy[0], sx[i], sy[i], sx[i + 1], sy[i + 1], col);
}

static void fill_ground_rect(const view_t *v, float x0, float x1, float z0, float z1, int col)
{
    const float q[4][3] = {{x0, 0, z0}, {x1, 0, z0}, {x1, 0, z1}, {x0, 0, z1}};
    fill_poly(v, q, 4, col);
}

static void draw_road(game_t *g, const cam_t *c)
{
    view_t v = view_for(c);
    const float half = LANE_W * 1.5f + 2;
    fill_ground_rect(&v, -half - 0.6f, half + 0.6f, 30, -230, 14);  // edge rails
    fill_ground_rect(&v, -half, half, 30, -230, 5);                 // road
    for (int i = 0; i < 9; i++) {
        float z = 20 - i * 32 + g->scroll;
        for (int side = -1; side <= 1; side += 2) {
            float x = side * LANE_W * 0.5f;
            fill_ground_rect(&v, x - 0.6f, x + 0.6f, z + 5, z - 5, 6);
        }
    }
}

static void draw_sky(game_t *g, float hy)
{
    // Night sky: bands toward the horizon, fixed stars.
    // Sky bands above the horizon, flat ground below it (2D: far cheaper
    // than a huge 3D ground polygon).
    int h = (int)hy;
    pyxel_c_cls(0);
    pyxel_c_rect(0, h - 22, W, 12, 1);
    pyxel_c_rect(0, h - 10, W, 10, 2);
    pyxel_c_rect(0, h, W, H - h, 1);
    uint32_t s = 12345;
    for (int i = 0; i < 40; i++) {
        s = s * 1103515245u + 12345u;
        int x = (s >> 8) % W, y = (s >> 20) % (h > 26 ? h - 24 : 2);
        pyxel_c_pset(x, y, (i % 5 == 0 && (g->timer / 8 + i) % 4 == 0) ? 7 : 13);
    }
}

static float fade(float z)
{
    float a = (z - SPAWN_Z) / FADE_LEN;
    return a < 0 ? 0 : a > 1 ? 1 : a;
}

static void draw_world(game_t *g, const cam_t *c)
{
    pyxel_c_cube_camera(c->ex, c->ey, c->ez, c->tx, c->ty, c->tz, 60);
    pyxel_c_cube_begin(0, 0, W, H, -1);

    // The road is drawn in 2D before this (draw_road). Posts along the road:
    for (int i = 0; i < 7; i++) {
        float z = 4 - i * 32 + g->scroll;
        pyxel_c_cube_box(-(LANE_W * 1.5f + 6), 5, z, 2.5f, 10, 2.5f, 0, 0, 0, 14);
        pyxel_c_cube_box(LANE_W * 1.5f + 6, 5, z, 2.5f, 10, 2.5f, 0, 0, 0, 14);
    }

    // Course objects (fade in from the distance by dithering)
    for (int i = 0; i < MAX_OBJ; i++) {
        obj_t *o = &g->obj[i];
        if (o->type == OBJ_NONE) continue;
        float x = lane_x(o->lane);
        pyxel_c_cube_dither(fade(o->z));
        switch (o->type) {
        case OBJ_BLOCK:
            pyxel_c_cube_box(x, 3.5f, o->z, 11, 7, 7, 0, 0, 0, 8);
            break;
        case OBJ_WALL:
            pyxel_c_cube_box(x, 9, o->z, 12, 18, 4, 0, 0, 0, 9);
            break;
        case OBJ_COIN:
            pyxel_c_cube_box(x, 5 + sinf((g->timer + o->z) * 0.2f) * 1.2f, o->z, 4, 4, 1.2f, 0,
                             g->timer * 8.0f, 0, 10);
            break;
        }
    }
    pyxel_c_cube_dither(1);

    // Player (rolls while jumping), with a shadow
    if (g->state != ST_OVER) {
        float y = PLAYER_S / 2 + g->py;
        float sh = PLAYER_S * (1.0f - fminf(g->py / 40.0f, 0.5f));
        pyxel_c_cube_shaded(false);
        pyxel_c_cube_rect(g->px, 0.45f, 0, sh, sh, -90, 0, 0, 0);
        pyxel_c_cube_shaded(true);
        if (g->state == ST_TITLE) {
            pyxel_c_cube_box(0, y + sinf(g->timer * 0.1f) * 1.5f, 0, PLAYER_S, PLAYER_S, PLAYER_S, 0, g->spin, 0, 11);
        } else {
            pyxel_c_cube_box(g->px, y, 0, PLAYER_S, PLAYER_S, PLAYER_S, -g->spin, 0, 0, 11);
        }
    }

    // Sparks
    for (int i = 0; i < MAX_SPARK; i++) {
        spark_t *s = &g->spark[i];
        if (s->life > 0) pyxel_c_cube_circ(s->x, s->y, s->z, s->life > 8 ? 1.0f : 0.6f, s->col);
    }

    pyxel_c_cube_end();
}

static void draw_hud(game_t *g)
{
    char buf[40];
    if (g->state != ST_TITLE) {
        snprintf(buf, sizeof buf, "SCORE %d", g->score);
        pyxel_c_text(5, 4, buf, 0);
        pyxel_c_text(4, 3, buf, 7);
        snprintf(buf, sizeof buf, "COIN %d", g->coins);
        pyxel_c_text(4, 11, buf, 10);
        snprintf(buf, sizeof buf, "BEST %d", g->best);
        pyxel_c_text(4, 19, buf, 13);
    }

    // Volume
    pyxel_c_rect(VOL_X, VOL_Y, VOL_BW, VOL_BH, 5);
    pyxel_c_rectb(VOL_X, VOL_Y, VOL_BW, VOL_BH, 6);
    pyxel_c_text(VOL_X + 5, VOL_Y + 2, "-", 7);
    snprintf(buf, sizeof buf, "%3d", tab5_board_audio_get_volume());
    pyxel_c_text(VOL_X + 15, VOL_Y + 2, buf, 10);
    pyxel_c_rect(VOL_X + 34, VOL_Y, VOL_BW, VOL_BH, 5);
    pyxel_c_rectb(VOL_X + 34, VOL_Y, VOL_BW, VOL_BH, 6);
    pyxel_c_text(VOL_X + 39, VOL_Y + 2, "+", 7);

    // Frame rate (for checking speed on the device)
    snprintf(buf, sizeof buf, "%2dFPS %c", g->fps, pyxel_port_present_mode());
    pyxel_c_text(W - 30, H - 8, buf, g->fps >= 28 ? 3 : 8);

    switch (g->state) {
    case ST_TITLE:
        panel(20, 26);
        panel(94, 40);
        text_center(26, "C U B E   D A S H", (g->timer / 4) % 2 ? 10 : 9);
        text_center(36, "a Pyxel Cube game", 6);
        if ((g->timer / 15) % 2 == 0) text_center(100, "TAP TO START", 7);
        text_center(112, "LEFT/RIGHT: MOVE   MIDDLE: JUMP", 13);
        snprintf(buf, sizeof buf, "BEST %d", g->best);
        text_center(122, buf, 10);
        break;
    case ST_PLAY:
        if (g->dist < 200) {
            // Tap zone hints for the first seconds
            pyxel_c_line(W / 3, 40, W / 3, H - 10, 13);
            pyxel_c_line(W * 2 / 3, 40, W * 2 / 3, H - 10, 13);
            pyxel_c_text(W / 6 - 4, H - 16, "<<", 7);
            pyxel_c_text(W / 2 - 8, H - 16, "JUMP", 7);
            pyxel_c_text(W * 5 / 6 - 4, H - 16, ">>", 7);
        }
        break;
    case ST_OVER:
        panel(42, 58);
        text_center(48, "GAME OVER", 8);
        snprintf(buf, sizeof buf, "SCORE %d", g->score);
        text_center(62, buf, 7);
        if (g->new_best) text_center(72, "NEW BEST!", (g->timer / 4) % 2 ? 10 : 14);
        if (g->timer > 20 && (g->timer / 15) % 2 == 0) text_center(90, "TAP TO RETRY", 7);
        break;
    }
}

static void draw(void *ctx)
{
    game_t *g = ctx;
    cam_t cam = camera_for(g);
    draw_sky(g, horizon_y(&cam));
    draw_road(g, &cam);
    draw_world(g, &cam);
    draw_hud(g);

    g->fps_frames++;
    uint32_t now = pyxel_port_ticks_ms();
    if (now - g->fps_t0 >= 1000) {
        g->fps = (int)(g->fps_frames * 1000 / (now - g->fps_t0));
        g->fps_frames = 0;
        g->fps_t0 = now;
    }
}

void cube_dash_main(void)
{
    if (!pyxel_c_init(W, H, "CUBE DASH", 30)) return;
    static game_t game;
    memset(&game, 0, sizeof game);
    game.rng = 0x1234567u ^ pyxel_port_ticks_ms();
    game.best = (int)tab5_board_get_u32("cd_best", 0);
    game.state = ST_TITLE;
    reset_run(&game);
    game.fps_t0 = pyxel_port_ticks_ms();
    pyxel_c_run(update, draw, &game);
}
