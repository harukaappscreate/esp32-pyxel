// The triangles of models, for processors with a small FPU (the ESP32-S3).
//
// The inner part of cube/fast.rs in C, because GCC makes much better use of
// the registers of this processor. The same rules as draw.rs and raster.rs:
// which dots belong to a triangle is computed quickly, and wherever that is too
// close to be sure, the exact test of raster.rs decides (pyxel_tri_exact).
//
// Copyright (c) 2026 haruka_apps. MIT License.
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>

#ifdef __XTENSA__
static inline __attribute__((always_inline)) int FLOOR(float x) { int i; __asm__("floor.s %0, %1, 0" : "=a"(i) : "f"(x)); return i; }
static inline __attribute__((always_inline)) int FIX16(float x) { int i; __asm__("trunc.s %0, %1, 15" : "=a"(i) : "f"(x + x)); return i; }
// (No asm where it is not needed: GCC makes no "loop" of something with asm.)
static inline __attribute__((always_inline)) float MADD(float a, float b, float c) { return a + b * c; }
static inline __attribute__((always_inline)) float DIV(float a, float b) {  // the steps of libgcc
    float q, f2, f3, f4, f5, f6, f7, f8;
    __asm__("div0.s %[f3], %[b]\n nexp01.s %[f4], %[b]\n const.s %[f5], 1\n maddn.s %[f5], %[f4], %[f3]\n"
            "mov.s %[f6], %[f3]\n mov.s %[f7], %[b]\n nexp01.s %[f2], %[a]\n maddn.s %[f6], %[f5], %[f6]\n"
            "const.s %[f5], 1\n const.s %[q], 0\n neg.s %[f8], %[f2]\n maddn.s %[f5], %[f4], %[f6]\n"
            "maddn.s %[q], %[f8], %[f3]\n mkdadj.s %[f7], %[a]\n maddn.s %[f6], %[f5], %[f6]\n maddn.s %[f8], %[f4], %[q]\n"
            "const.s %[f3], 1\n maddn.s %[f3], %[f4], %[f6]\n maddn.s %[q], %[f8], %[f6]\n neg.s %[f2], %[f2]\n"
            "maddn.s %[f6], %[f3], %[f6]\n maddn.s %[f2], %[f4], %[q]\n addexpm.s %[q], %[f7]\n addexp.s %[f6], %[f7]\n"
            "divn.s %[q], %[f2], %[f6]"
            : [q] "=&f"(q), [f2] "=&f"(f2), [f3] "=&f"(f3), [f4] "=&f"(f4), [f5] "=&f"(f5), [f6] "=&f"(f6),
              [f7] "=&f"(f7), [f8] "=&f"(f8)
            : [a] "f"(a), [b] "f"(b));
    return q;
}
static inline __attribute__((always_inline)) float RCP(float b) {  // 1 / b (the steps of libgcc's __recipsf2)
    float q, e;
    __asm__("recip0.s %0, %2\n const.s %1, 1\n msub.s %1, %2, %0\n madd.s %0, %0, %1\n"
            "const.s %1, 1\n msub.s %1, %2, %0\n madd.s %0, %0, %1" : "=&f"(q), "=&f"(e) : "f"(b));
    return q;
}
#else
#include <math.h>
static inline float RCP(float b) { return 1.0f / b; }
static inline int FLOOR(float x) { return (int)floorf(x); }
static inline int FIX16(float x) { return (int)(x * 65536.0f); }
static inline float MADD(float a, float b, float c) { return fmaf(b, c, a); }
static inline float DIV(float a, float b) { return a / b; }
#endif
static inline int BITS(float x) { int i; __builtin_memcpy(&i, &x, 4); return i; }
static inline int MAX(int a, int b) { return a > b ? a : b; }
static inline int MIN(int a, int b) { return a < b ? a : b; }
static inline float LOW(float a, float b) { return a < b ? a : b; }
static inline float HIGH(float a, float b) { return a > b ? a : b; }
static inline float ABS(float a) { return __builtin_fabsf(a); }
#define UNLIKELY(x) __builtin_expect(!!(x), 0)
#define INLINE static inline __attribute__((always_inline))

// ---- what fast.rs fills in (the same order there)
typedef struct {
    float x, y, z;
    // Outside of the screen: 1 left, 2 right, 4 above, 8 below, 32 before the
    // near plane. 16: the face needs clipping (also far away).
    uint32_t code;
    uint32_t name;  // its number + job.first
} vertex_t;
typedef struct {
    float x[4], y[4], z[4], w[4], front[4];
    float shift_z, shift_w, mid_x, mid_y, half_x, half_y, near, left, right, top, bottom;
    int32_t front_is_w, shifted;
} way_t;
#ifdef SMALL_DEPTH
typedef uint16_t cell_t;
#else
typedef float cell_t;
#endif
typedef struct job {
    const float *positions;
    uint32_t n;
    const int32_t *indices;  // or NULL
    uint32_t count;          // of faces
    const float *normals, *normal_mat;
    const float *uvs;
    int32_t cull;            // 0 no, 1 back, 2 front
    int32_t lit;
    float light[3];
    const uint8_t *flat;     // two colours for each brightness
    const uint8_t *texels;   // or NULL
    int32_t tw, th, colkey;  // -1: none
    const uint8_t *lut[8];   // 2 x 256 colours for each brightness, or NULL
    uint8_t *dots;
    int32_t width;
    cell_t *depth;
    int32_t depth_w;
    int32_t left, top, right, bottom;
    uint32_t pattern[4];     // which dots of a row are drawn (dither)
    int32_t simple;          // all dots, with depth test and depth write
    int32_t depth_test, depth_write;
    float k, s;              // depth: (k - z) * s
    uint32_t unsure;         // 1/65536 dots, for something on the screen
    uint32_t first;
    uint32_t face;
} job_t;

const uint8_t *pyxel_tri_lut(job_t *j, int level);
// The dots of row y that belong to the triangle, exactly: true if there are any
bool pyxel_tri_exact(const float *p, const int32_t *box, int y, int32_t *from, int32_t *to);
float pyxel_tri_area(const float *p);
// Clips and draws a face at the near plane. False: the general way has to.
bool pyxel_tri_clip(job_t *j, uint32_t i0, uint32_t i1, uint32_t i2, const float *uv, int level);

way_t pyxel_tri_way;
#define KEPT 256
static vertex_t kept[KEPT];
void pyxel_tri_forget(void) { for (int i = 0; i < KEPT; i++) kept[i].name = 0; }

// ---- depth
#ifdef SMALL_DEPTH
INLINE float even(const job_t *j, float z) { return (j->k - z) * j->s; }
INLINE int cell(float e) { return BITS(e) >> 11 & 0xFFFF; }  // (e is from 2^-15 to 2)
#define NEARER(new, old) ((new) > (int)(old))
typedef int new_t;
#else
INLINE float even(const job_t *j, float z) { return z; }
INLINE float cell(float e) { return e; }
#define NEARER(new, old) ((new) < (old))
typedef float new_t;
#endif

// ---- vertices
INLINE float at(const float *r, float x, float y, float z) { return MADD(MADD(MADD(r[3], r[0], x), r[1], y), r[2], z); }

static __attribute__((noinline)) void tri_on_screen(const float *p, vertex_t *v) {
    const way_t *way = &pyxel_tri_way;
    float x = p[0], y = p[1], z = p[2];
    float w = at(way->w, x, y, z);
    float front = UNLIKELY(!way->front_is_w) ? at(way->front, x, y, z) : w;
    if (UNLIKELY(!(front >= way->near && front > 0.0f))) {
        v->x = v->y = v->z = 0;
        v->code = 32 | 16;
        return;
    }
    float r = RCP(w);
    float sx = MADD(way->mid_x, at(way->x, x, y, z) * r, way->half_x);
    float sy = MADD(way->mid_y, at(way->y, x, y, z) * r, -way->half_y);
    float sz = at(way->z, x, y, z);
    sz = UNLIKELY(way->shifted) ? DIV(sz + way->shift_z, w + way->shift_w) : sz * r;
    v->x = sx;
    v->y = sy;
    v->z = sz;
    uint32_t code = 0;
    // (The other way round, not a number would be inside.)
    if (UNLIKELY(!(sx >= way->left))) code = 1;
    else if (UNLIKELY(!(sx <= way->right))) code = 2;
    if (UNLIKELY(!(sy >= way->top))) code |= 4;
    else if (UNLIKELY(!(sy <= way->bottom))) code |= 8;
    if (code && !(ABS(sx) < 4096.0f && ABS(sy) < 4096.0f)) code |= 16;
    if (UNLIKELY(!(ABS(sz) <= 1.000001f))) code |= 16;
    v->code = code;
}

// ---- rows
typedef struct {
    float x, y;            // the first corner
    float z, dz, dz_down;  // there; per dot to the right; per row
    float u, du, du_down, v, dv, dv_down;
    const uint8_t *colours;
    bool inside;           // no place outside of the texture
} paint_t;

// Everything that can be asked for
static __attribute__((noinline)) void tri_row_careful(const job_t *j, const paint_t *p, int y, int from, int to) {
    float right = from + 0.5f - p->x, down = y + 0.5f - p->y;
    float z = MADD(MADD(p->z, right, p->dz), down, p->dz_down);
    float u = MADD(MADD(p->u, right, p->du), down, p->du_down), v = MADD(MADD(p->v, right, p->dv), down, p->dv_down);
    uint32_t pattern = j->pattern[y & 3];  // repeats every 4 dots
    pattern = pattern >> (from & 3) | pattern << 4 << (28 - (from & 3));
    cell_t *d = j->depth + y * j->depth_w + from;
    uint8_t *dot = j->dots + y * j->width + from;
    unsigned side = (from + y) & 1;
    for (int x = from; x <= to; x++, d++, dot++, side ^= 1, z += p->dz, u += p->du, v += p->dv) {
        bool allowed = pattern & 1;
        pattern = pattern >> 1 | pattern << 31;
        new_t new = cell(z);
        if (!allowed || (j->depth_test && !NEARER(new, *d))) continue;
        if (j->texels) {
            int tx = MIN(MAX((int)u, 0), j->tw - 1), ty = MIN(MAX((int)v, 0), j->th - 1);
            int texel = j->texels[ty * j->tw + tx];
            if (texel == j->colkey) continue;
            *dot = p->colours[side << 8 | texel];
        } else {
            *dot = p->colours[side];
        }
        if (j->depth_write) *d = new;
    }
}

static void row_flat(const job_t *j, const paint_t *p, int y, int from, int to) {
    float z = MADD(MADD(p->z, from + 0.5f - p->x, p->dz), y + 0.5f - p->y, p->dz_down), dz = p->dz;
    cell_t *d = j->depth + y * j->depth_w + from;
    uint8_t *dot = j->dots + y * j->width + from;
    unsigned side = (from + y) & 1;
    unsigned c = p->colours[side], other = p->colours[side ^ 1];
    for (int n = to - from + 1; n > 0; n--) {
        new_t new = cell(z);
        cell_t old = *d;
        z += dz;
        if (NEARER(new, old)) {
            *d = new;
            *dot = c;
        }
        d++;
        dot++;
        unsigned t = c; c = other; other = t;
    }
}

INLINE void row_texture(const job_t *j, const paint_t *p, int y, int from, int to) {
    float right = from + 0.5f - p->x, down = y + 0.5f - p->y;
    float z = MADD(MADD(p->z, right, p->dz), down, p->dz_down), dz = p->dz;
    float u = MADD(MADD(p->u, right, p->du), down, p->du_down), v = MADD(MADD(p->v, right, p->dv), down, p->dv_down);
    int n = to - from + 1, tw = j->tw;
    if (UNLIKELY(!p->inside)) {
        float m = n - 1;
        float eu = MADD(u, m, p->du), ev = MADD(v, m, p->dv);
        if (j->colkey >= 0 || !(LOW(LOW(u, eu), LOW(v, ev)) >= 0.01f && HIGH(u, eu) <= tw - 0.01f && HIGH(v, ev) <= j->th - 0.01f)) {
            tri_row_careful(j, p, y, from, to);
            return;
        }
    }
    cell_t *d = j->depth + y * j->depth_w + from;
    uint8_t *dot = j->dots + y * j->width + from;
    const uint8_t *texels = j->texels;
    unsigned side = (from + y) & 1;
    uintptr_t c = (uintptr_t)p->colours + (side << 8);
    uintptr_t change = c ^ ((uintptr_t)p->colours + ((side ^ 1) << 8));
    int fu = FIX16(u), fv = FIX16(v), du = FIX16(p->du), dv = FIX16(p->dv);
#if defined(__XTENSA__) && defined(SMALL_DEPTH)
    int t;
    __asm__ volatile("loopnez %[n], 2f\n"
            " rfr %[t], %[z]\n l16ui %[n], %[d], 0\n add.s %[z], %[z], %[dz]\n extui %[t], %[t], 11, 16\n bgeu %[n], %[t], 1f\n"
            " srai %[n], %[fv], 16\n s16i %[t], %[d], 0\n mull %[n], %[n], %[tw]\n srai %[t], %[fu], 16\n"
            " add.n %[n], %[n], %[t]\n add.n %[n], %[n], %[texels]\n l8ui %[n], %[n], 0\n"
            " add.n %[n], %[n], %[c]\n l8ui %[n], %[n], 0\n s8i %[n], %[dot], 0\n"
            "1: add.n %[fu], %[fu], %[du]\n add.n %[fv], %[fv], %[dv]\n"
            " addi.n %[d], %[d], 2\n addi.n %[dot], %[dot], 1\n xor %[c], %[c], %[change]\n2:"
            : [n] "+&a"(n), [t] "=&a"(t), [z] "+&f"(z), [d] "+&a"(d), [dot] "+&a"(dot), [fu] "+&a"(fu), [fv] "+&a"(fv), [c] "+&a"(c)
            : [dz] "f"(dz), [du] "a"(du), [dv] "a"(dv), [tw] "a"(tw), [texels] "a"(texels), [change] "a"(change) : "memory");
#else
    for (; n > 0; n--) {
        new_t new = cell(z);
        cell_t old = *d;
        z += dz;
        if (NEARER(new, old)) {
            unsigned texel = texels[(fv >> 16) * tw + (fu >> 16)];
            *d = new;
            *dot = ((const uint8_t *)c)[texel];
        }
        fu += du;
        fv += dv;
        d++;
        dot++;
        c ^= change;
    }
#endif
}

static void row(const job_t *j, const paint_t *p, int y, int from, int to) {
    if (UNLIKELY(!j->simple)) tri_row_careful(j, p, y, from, to);
    else if (j->texels) tri_row_careful(j, p, y, from, to);  // (rare)
    else row_flat(j, p, y, from, to);
}

// ---- triangles
static __attribute__((noinline)) void tri_prepare(job_t *j, const vertex_t *a, const vertex_t *b, const vertex_t *c, const float *uv, float area, int level, paint_t *t) {
    float inv = RCP(area);
    float x0 = a->x, y0 = a->y, z0 = even(j, a->z);
    float x1 = (b->x - x0) * inv, y1 = (b->y - y0) * inv, x2 = (c->x - x0) * inv, y2 = (c->y - y0) * inv;
    float d1 = even(j, b->z) - z0, d2 = even(j, c->z) - z0;
    t->x = x0;
    t->y = y0;
    t->z = z0;
    t->dz = d1 * y2 - d2 * y1;
    t->dz_down = d2 * x1 - d1 * x2;
    if (!j->texels) {
        t->colours = j->flat + level * 2;
        return;
    }
    float tw = j->tw, th = j->th;
    d1 = uv[2] - uv[0];
    d2 = uv[4] - uv[0];
    t->u = uv[0] * tw;
    t->du = (d1 * y2 - d2 * y1) * tw;
    t->du_down = (d2 * x1 - d1 * x2) * tw;
    d1 = uv[3] - uv[1];
    d2 = uv[5] - uv[1];
    t->v = uv[1] * th;
    t->dv = (d1 * y2 - d2 * y1) * th;
    t->dv_down = (d2 * x1 - d1 * x2) * th;
    const uint8_t *lut = j->lut[level];
    if (UNLIKELY(!lut)) lut = pyxel_tri_lut(j, level);
    t->colours = lut;
    float lo = 0.02f, hu = tw - lo, hv = th - lo;
    float lu = LOW(LOW(uv[0], uv[2]), uv[4]), lv = LOW(LOW(uv[1], uv[3]), uv[5]);
    float mu = HIGH(HIGH(uv[0], uv[2]), uv[4]), mv = HIGH(HIGH(uv[1], uv[3]), uv[5]);
    t->inside = j->colkey < 0 && lu * tw >= lo && lv * th >= lo && mu * tw <= hu && mv * th <= hv;
}

// The way of the general one: corners p = x, y, z of three.
static __attribute__((noinline)) void tri_large(const job_t *j, const float *p, const int32_t *box, float area, const paint_t *t) {
    float top = LOW(LOW(p[1], p[4]), p[7]), bottom = HIGH(HIGH(p[1], p[4]), p[7]);
    float left = LOW(LOW(p[0], p[3]), p[6]), right = HIGH(HIGH(p[0], p[3]), p[6]);
    bool positive = area > 0.0f;
    // For each edge: where a row crosses it, minus half a dot. One or two on
    // the left, one or two on the right.
    float e[4][3];
    int lefts = 0, rights = 0;
    for (int k = 0; k < 3; k++) {
        const float *a = p + (k == 0 ? 3 : k == 1 ? 6 : 0), *b = p + (k == 0 ? 6 : k == 1 ? 0 : 3);
        float dy = b[1] - a[1];
        if (dy == 0.0f) continue;
        float *o = (dy > 0.0f) == positive ? e[2 + rights++] : e[lefts++];
        o[0] = a[0] - 0.5f;
        o[1] = 0.5f - a[1];
        o[2] = DIV(b[0] - a[0], dy);
        if (lefts > 2 || rights > 2) return;
    }
    if (!lefts || !rights) return;
    float unsure = 2e-6f * HIGH(HIGH(right, -left), HIGH(bottom, -top)) + 2e-5f, sure = 1.0f - unsure;
    for (int y = box[1]; y <= box[3]; y++) {
        float fy = y, l = MADD(e[0][0], fy + e[0][1], e[0][2]), r = MADD(e[2][0], fy + e[2][1], e[2][2]);
        if (lefts > 1) l = HIGH(l, MADD(e[1][0], fy + e[1][1], e[1][2]));
        if (rights > 1) r = LOW(r, MADD(e[3][0], fy + e[3][1], e[3][2]));
        int ld = FLOOR(l), rd = FLOOR(r);
        float l_rest = l - ld, r_rest = r - rd, middle = fy + 0.5f;
        int from = MAX(ld + 1, box[0]), to = MIN(rd, box[2]);
        if (UNLIKELY(LOW(l_rest, r_rest) < unsure || HIGH(l_rest, r_rest) > sure || middle <= top || middle >= bottom)) {
            if (!pyxel_tri_exact(p, box, y, (int32_t *)&from, (int32_t *)&to)) continue;
        }
        if (from <= to) row(j, t, y, from, to);
    }
}

static __attribute__((noinline)) bool tri_box(const job_t *j, const vertex_t *const *v, float *p, int32_t *box) {
    float x0 = v[0]->x, y0 = v[0]->y, x1 = v[1]->x, y1 = v[1]->y, x2 = v[2]->x, y2 = v[2]->y;
    p[0] = x0; p[1] = y0; p[2] = v[0]->z;
    p[3] = x1; p[4] = y1; p[5] = v[1]->z;
    p[6] = x2; p[7] = y2; p[8] = v[2]->z;
    box[0] = MAX(-FLOOR(0.5f - LOW(LOW(x0, x1), x2)), j->left);
    box[1] = MAX(-FLOOR(0.5f - LOW(LOW(y0, y1), y2)), j->top);
    box[2] = MIN(FLOOR(HIGH(HIGH(x0, x1), x2) - 0.5f), j->right);
    box[3] = MIN(FLOOR(HIGH(HIGH(y0, y1), y2) - 0.5f), j->bottom);
    return box[0] <= box[2] && box[1] <= box[3];
}

// Too close to be sure
static __attribute__((noinline)) bool tri_unsure(const job_t *j, const vertex_t *const *v, int y, int32_t *span) {
    float p[9];
    int32_t box[4];
    return tri_box(j, v, p, box) && pyxel_tri_exact(p, box, y, &span[0], &span[1]);
}
static __attribute__((noinline)) void tri_ties(const job_t *j, const vertex_t *const *v, float area, const paint_t *t) {
    float p[9];
    int32_t box[4];
    if (tri_box(j, v, p, box)) tri_large(j, p, box, area, t);
}

enum { FLAT, TEXTURE, CAREFUL };

// Rows from the upper to the lower corner. The middle one divides them into
// two parts; in each a side is one edge, along which whole numbers (1/65536 of
// a dot) go down.
INLINE void walk(const job_t *j, const vertex_t *const *v, const vertex_t *a, const vertex_t *b, const vertex_t *c,
                 int top, int bottom, bool long_left, unsigned unsure, float area, const paint_t *t, int kind) {
    float first = top + 0.5f;
    if (UNLIKELY(first <= a->y || bottom + 0.5f >= c->y)) {  // whose is a row exactly there?
        tri_ties(j, v, area, t);
        return;
    }
    float slope = (c->x - a->x) * RCP(c->y - a->y);
    unsigned along = FIX16(MADD(a->x - 0.5f, first - a->y, slope)), along_by = FIX16(slope);
    int y = top, middle = MIN(-FLOOR(0.5f - b->y), bottom + 1);
    float dz = t->dz, down = t->dz_down, z0 = t->z, left_by = 0.5f - t->x, down_by = 0.5f - t->y;
    cell_t *d_row = j->depth + top * j->depth_w;
    uint8_t *dot_row = j->dots + top * j->width;
    unsigned c0 = t->colours[0], change = t->colours[1] ^ c0;
    unsure += bottom - top;
    if (middle <= y) goto lower;
    slope = (b->x - a->x) * RCP(b->y - a->y);
    unsigned other = FIX16(MADD(a->x - 0.5f, first - a->y, slope)), other_by = FIX16(slope);
    int end = middle;
    for (;;) {
        for (; y < end; y++) {
            int l = long_left ? along : other, r = long_left ? other : along;
            along += along_by;
            other += other_by;
            int32_t span[2] = { (l >> 16) + 1, r >> 16 };
            int from = MAX(span[0], j->left), to = MIN(span[1], j->right);
            if (UNLIKELY(((l + unsure) & 0xFFFF) < 2 * unsure || ((r + unsure) & 0xFFFF) < 2 * unsure)) {
                span[0] = from;
                span[1] = to;
                if (!tri_unsure(j, v, y, span)) from = 1, to = 0;
                else from = span[0], to = span[1];
            }
            if (kind == FLAT) {
                int n = to - from + 1;
                if (n > 0) {
                    float z = MADD(MADD(z0, y + down_by, down), from + left_by, dz);
                    cell_t *d = d_row + from;
                    uint8_t *dot = dot_row + from;
                    unsigned colour = (from + y) & 1 ? c0 ^ change : c0;
#if defined(__XTENSA__) && defined(SMALL_DEPTH)
                    int t;
                    __asm__ volatile("loop %[n], 2f\n"
                            " rfr %[t], %[z]\n l16ui %[n], %[d], 0\n add.s %[z], %[z], %[dz]\n extui %[t], %[t], 11, 16\n"
                            " bgeu %[n], %[t], 1f\n s16i %[t], %[d], 0\n s8i %[c], %[dot], 0\n"
                            "1: addi.n %[d], %[d], 2\n addi.n %[dot], %[dot], 1\n xor %[c], %[c], %[change]\n2:"
                            : [n] "+&a"(n), [t] "=&a"(t), [z] "+&f"(z), [d] "+&a"(d), [dot] "+&a"(dot), [c] "+&a"(colour)
                            : [dz] "f"(dz), [change] "a"(change) : "memory");
#else
                    do {
                        new_t new = cell(z);
                        cell_t old = *d;
                        z += dz;
                        if (NEARER(new, old)) {
                            *d = new;
                            *dot = colour;
                        }
                        d++;
                        dot++;
                        colour ^= change;
                    } while (--n);
#endif
                }
                d_row += j->depth_w;
                dot_row += j->width;
            } else if (from <= to) {
                if (kind == TEXTURE) row_texture(j, t, y, from, to);
                else tri_row_careful(j, t, y, from, to);
            }
        }
        if (y > bottom) return;
    lower:
        slope = (c->x - b->x) * RCP(c->y - b->y);
        other = FIX16(MADD(b->x - 0.5f, y + 0.5f - b->y, slope));
        other_by = FIX16(slope);
        end = bottom + 1;
    }
}
#define ARGS const job_t *j, const vertex_t *const *v, const vertex_t *a, const vertex_t *b, const vertex_t *c, int top, int bottom, bool long_left, unsigned unsure, float area, const paint_t *t
#define PASS j, v, a, b, c, top, bottom, long_left, unsure, area, t
static __attribute__((noinline)) void tri_flat(ARGS) { walk(PASS, FLAT); }
static __attribute__((noinline)) void tri_texture(ARGS) { walk(PASS, TEXTURE); }
static __attribute__((noinline)) void tri_careful(ARGS) { walk(PASS, CAREFUL); }

INLINE void draw(job_t *j, const vertex_t *const *v, const float *uv, float area, int level, unsigned any) {
    if (UNLIKELY(ABS(area) < 1e-6f)) return;
    const vertex_t *a = v[0], *b = v[1], *c = v[2], *t;
    bool long_left = area > 0.0f;
    // From above to below; each change of two changes the side
    if (b->y < a->y) { t = a; a = b; b = t; long_left ^= 1; }
    if (c->y < b->y) {
        t = b; b = c; c = t; long_left ^= 1;
        if (b->y < a->y) { t = a; a = b; b = t; long_left ^= 1; }
    }
    int top = MAX(-FLOOR(0.5f - a->y), j->top), bottom = MIN(FLOOR(c->y - 0.5f), j->bottom);
    if (top > bottom) return;  // between the dots
    paint_t paint;
    tri_prepare(j, v[0], v[1], v[2], uv, area, level, &paint);
    unsigned unsure = any & 15 ? 540 : j->unsure;
    if (UNLIKELY(!j->simple)) tri_careful(j, v, a, b, c, top, bottom, long_left, unsure, area, &paint);
    else if (j->texels) tri_texture(j, v, a, b, c, top, bottom, long_left, unsure, area, &paint);
    else tri_flat(j, v, a, b, c, top, bottom, long_left, unsure, area, &paint);
}

// A triangle of a clipped face (and for the test)
void pyxel_tri_draw(job_t *j, const float *p, const float *uv, float area, int level) {
    vertex_t v[3];
    const vertex_t *corners[3] = { &v[0], &v[1], &v[2] };
    for (int k = 0; k < 3; k++) {
        v[k].x = p[k * 3];
        v[k].y = p[k * 3 + 1];
        v[k].z = p[k * 3 + 2];
    }
    draw(j, corners, uv, area, level, 15);
}

static const float LIMITS[7] = {  // squares of the brightness for shade 1, 2... (rounded)
#define L(i) ((i + 0.5f) / 7.0f) * ((i + 0.5f) / 7.0f)
    L(0), L(1), L(2), L(3), L(4), L(5), L(6)
};

// Draws the faces from j->face on. 0: done; 1: j->face needs the general way;
// 2: an index is wrong.
int pyxel_tri_faces(job_t *j) {
    uint32_t face = j->face, count = j->count, n = j->n;
    const int32_t *index = j->indices ? j->indices + face * 3 : NULL;
    int result = 0;
    if (face >= count) return 0;
    if (j->lit && !j->normal_mat) return 1;
    // Turned and made larger or smaller by the same in all directions?
    float light[3] = { 0, 0, 0 }, size = 0;
    bool even_mat = false;
    if (j->lit) {
        const float *m = j->normal_mat;
        float g[6];
        for (int k = 0; k < 3; k++) {
            light[k] = m[k] * j->light[0] + m[4 + k] * j->light[1] + m[8 + k] * j->light[2];
            int l = (k + 1) % 3;
            g[k] = m[k] * m[k] + m[4 + k] * m[4 + k] + m[8 + k] * m[8 + k];
            g[3 + k] = m[k] * m[l] + m[4 + k] * m[4 + l] + m[8 + k] * m[8 + l];
        }
        size = g[0];
        float most = size * 3e-6f;
        even_mat = ABS(g[1] - size) <= most && ABS(g[2] - size) <= most && ABS(g[3]) <= most && ABS(g[4]) <= most && ABS(g[5]) <= most;
    }
    for (; face < count; face++) {
        uint32_t i0, i1, i2;
        if (index) {
            i0 = index[0];
            i1 = index[1];
            i2 = index[2];
            index += 3;
            if (UNLIKELY(i0 >= n || i1 >= n || i2 >= n)) {
                result = 2;
                break;
            }
        } else {
            i0 = face * 3;
            i1 = i0 + 1;
            i2 = i0 + 2;
        }
        uint32_t n0 = i0 + j->first, n1 = i1 + j->first, n2 = i2 + j->first;
        const vertex_t *a = &kept[i0 % KEPT], *b = &kept[i1 % KEPT], *c = &kept[i2 % KEPT];
        vertex_t copy[2];
        if (a->name != n0 || b->name != n1 || c->name != n2) {
            const float *q = j->positions;
#define GET(v, i, n) if (v->name != n) { tri_on_screen(q + i * 3, (vertex_t *)v); ((vertex_t *)v)->name = n; }
            GET(a, i0, n0)
            GET(b, i1, n1)
            GET(c, i2, n2)
            if (UNLIKELY(a->name != n0)) {  // another one took its place
                tri_on_screen(q + i0 * 3, &copy[0]);
                a = &copy[0];
            }
            if (UNLIKELY(b->name != n1)) {
                tri_on_screen(q + i1 * 3, &copy[1]);
                b = &copy[1];
            }
        }
        uint32_t any = a->code | b->code | c->code;
        if (a->code & b->code & c->code & 47) continue;  // beyond one side of the screen
        float area = 0;
        const vertex_t *v[3] = { a, b, c };
        if (!(any & 16)) {
            float x0 = a->x, y0 = a->y, x1 = b->x, y1 = b->y, x2 = c->x, y2 = c->y;
            float l = (x1 - x0) * (y2 - y0), r = (y1 - y0) * (x2 - x0);
            area = l - r;
            if (UNLIKELY(ABS(area) <= MADD(1e-6f, ABS(l) + ABS(r), 1e-6f))) {
                float p[9] = { x0, y0, 0, x1, y1, 0, x2, y2, 0 };
                area = pyxel_tri_area(p);
            }
            if ((j->cull == 1 && area >= 0.0f) || (j->cull == 2 && area <= 0.0f)) continue;
        }
        int level = 0;
        if (j->lit) {
            const float *m;
            float x, y, z, square, bright;
            if (j->normals) {
                const float *q = j->normals + face * 3;
                x = q[0];
                y = q[1];
                z = q[2];
            } else {  // from the corners
                const float *p = j->positions + i0 * 3, *q = j->positions + i1 * 3, *r = j->positions + i2 * 3;
                float ax = q[0] - p[0], ay = q[1] - p[1], az = q[2] - p[2];
                float bx = r[0] - p[0], by = r[1] - p[1], bz = r[2] - p[2];
                x = ay * bz - az * by;
                y = az * bx - ax * bz;
                z = ax * by - ay * bx;
            }
            if (even_mat) {  // the light as the model sees it
                square = MADD(MADD(x * x, y, y), z, z) * size;
                bright = MADD(MADD(x * light[0], y, light[1]), z, light[2]);
            } else {
                m = j->normal_mat;
                float nx = MADD(MADD(m[0] * x, m[1], y), m[2], z);
                float ny = MADD(MADD(m[4] * x, m[5], y), m[6], z);
                float nz = MADD(MADD(m[8] * x, m[9], y), m[10], z);
                square = MADD(MADD(nx * nx, ny, ny), nz, nz);
                bright = MADD(MADD(nx * j->light[0], ny, j->light[1]), nz, j->light[2]);
            }
            if (UNLIKELY(!(square >= 1e-30f && square < 1e30f))) {
                result = 1;
                break;
            }
            // The brightness is bright / sqrt(square), from 0 to 1. No root:
            // its square is compared with those of the limits.
            if (bright > 0.0f) {
                bright *= bright;
                if (bright >= LIMITS[3] * square) level = 4;
                if (bright >= LIMITS[level + 1] * square) level += 2;
                if (bright >= LIMITS[level] * square) level += 1;
            }
        }
        float uv[6];
        if (j->texels) {
            const float *q = j->uvs + i0 * 2;
            uv[0] = q[0]; uv[1] = q[1];
            q = j->uvs + i1 * 2;
            uv[2] = q[0]; uv[3] = q[1];
            q = j->uvs + i2 * 2;
            uv[4] = q[0]; uv[5] = q[1];
            float most = 0;
            for (int k = 0; k < 6; k++) most = HIGH(most, ABS(uv[k]));
            if (UNLIKELY(!(most < 1000.0f))) {
                result = 1;
                break;
            }
        }
        if (!(any & 16)) {
            draw(j, v, uv, area, level, any);
        } else if (!pyxel_tri_clip(j, i0, i1, i2, uv, level)) {
            result = 1;
            break;
        }
    }
    j->face = face;
    return result;
}

// How far the quick 1 / x is from the exact one (for the log at the start)
float pyxel_tri_check(void) {
    float worst = 0;
    for (int i = 1; i < 200; i++) {
        float x = i * i * 0.37f, e = ABS(RCP(x) * x - 1.0f);
        if (!(e <= worst)) worst = e;
    }
    return worst;
}
