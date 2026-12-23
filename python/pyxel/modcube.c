// `_pyxelcube`: the C side of the frozen `pyxel.cube` package (pyxel/cube.py).
//
// The Node tree, Camera and the Vec3/Quat/Mat4 classes live in Python; the
// renderer and the math are pyxel-core's (rust/src/cube.rs). Vectors,
// quaternions and matrices cross the boundary as floats: any argument may be
// a number, a tuple/list, a float buffer (array('f')), or an object with
// `_m` (Mat4, a float buffer) or x/y/z[/w] attributes (Vec3/Quat).
#include <string.h>

#include "py/runtime.h"
#include "py/obj.h"
#include "py/objstr.h"

#include "pyxel_c_ext.h"

const char *pyxel_bridge_path(mp_obj_t o);

#define MAXF 64

// ---- Rust ABI (rust/src/cube.rs, rust/src/lib.rs) --------------------------
int32_t pyxel_c_cube_shading_new(const uint32_t *colors, uint32_t n);
void pyxel_c_cube_shading_free(int32_t h);
void pyxel_c_cube_shading_build(int32_t h, const uint32_t *colors, uint32_t n);
void pyxel_c_cube_shading_dir(int32_t h, bool set, float x, float y, float z, float *out);
bool pyxel_c_cube_shading_entry(int32_t h, int32_t col, int32_t level, bool set, int32_t *a, int32_t *b);
int32_t pyxel_c_cube_prim_new(int32_t mode, int32_t cull, const float *pos, uint32_t npos, const int32_t *idx,
                              uint32_t nidx, const float *nrm, uint32_t nnrm, const float *uvs, uint32_t nuvs);
int32_t pyxel_c_cube_prim_factory(int32_t kind, float a, float b, float c);
void pyxel_c_cube_prim_free(int32_t h);
void pyxel_c_cube_prim_compute_normals(int32_t h);
int32_t pyxel_c_cube_prim_attr(int32_t h, int32_t which, bool set, int32_t value);
int32_t pyxel_c_cube_prim_array(int32_t h, int32_t which, float *out, uint32_t cap);
bool pyxel_c_cube_prim_set_array(int32_t h, int32_t which, const float *data, uint32_t n);
bool pyxel_c_cube_pass_begin(const float *cam, float fov, float near, float far, float ortho, int32_t clear_col,
                             int32_t x, int32_t y, int32_t w, int32_t h, int32_t target);
void pyxel_c_cube_pass_end(void);
void pyxel_c_cube_node(float opacity, int32_t shading);
void pyxel_c_cube_state(int32_t which, float value);
bool pyxel_c_cube_cmd(int32_t kind, const float *m, const float *p, uint32_t np, int32_t col, int32_t img,
                      int32_t colkey, const char *s);
bool pyxel_c_cube_draw_prim(const float *m, int32_t h, int32_t col, int32_t img, int32_t colkey);
int32_t pyxel_c_cube_math(int32_t op, const float *a, const float *b, float s, float *out);
int32_t pyxel_c_image_new(uint32_t w, uint32_t h);
int32_t pyxel_c_image_from_file(const char *path, bool incl_colors);
void pyxel_c_image_free(uint32_t idx);
bool pyxel_c_image_size(uint32_t idx, uint32_t *w, uint32_t *h);
int32_t pyxel_c_cube_mesh_load(const char *path, int32_t colkey, float fps);
void pyxel_c_cube_mesh_free(int32_t h);
int32_t pyxel_c_cube_mesh_count(int32_t h, int32_t which);
int32_t pyxel_c_cube_mesh_part(int32_t h, int32_t i, float *mat, int32_t *parent);
bool pyxel_c_cube_mesh_material(int32_t h, int32_t i, int32_t *col, int32_t *img, int32_t *colkey);
int32_t pyxel_c_cube_mesh_str(int32_t h, int32_t kind, int32_t i, char *buf, uint32_t cap);
float pyxel_c_cube_motion_value(int32_t h, int32_t i, int32_t which, float frame, bool looping);
int32_t pyxel_c_cube_motion_sample(int32_t h, int32_t i, float frame, bool looping, int32_t *idx, float *mats,
                                   uint32_t cap);

// ---- float marshalling -----------------------------------------------------

static size_t put(float *dst, size_t n, size_t cap, float v) {
    if (n >= cap) {
        mp_raise_ValueError(MP_ERROR_TEXT("too many values"));
    }
    dst[n] = v;
    return n + 1;
}

// Append the floats of `o` to dst[n..]; returns the new count.
static size_t flatten(mp_obj_t o, float *dst, size_t n, size_t cap) {
    if (mp_obj_is_int(o) || mp_obj_is_float(o) || mp_obj_is_bool(o)) {
        return put(dst, n, cap, (float)mp_obj_get_float(o));
    }
    if (mp_obj_is_type(o, &mp_type_tuple) || mp_obj_is_type(o, &mp_type_list)) {
        size_t len;
        mp_obj_t *items;
        mp_obj_get_array(o, &len, &items);
        for (size_t i = 0; i < len; i++) {
            n = flatten(items[i], dst, n, cap);
        }
        return n;
    }
    mp_buffer_info_t bi;
    if (mp_get_buffer(o, &bi, MP_BUFFER_READ) && bi.typecode == 'f') {
        size_t len = bi.len / sizeof(float);
        if (n + len > cap) {
            mp_raise_ValueError(MP_ERROR_TEXT("too many values"));
        }
        memcpy(dst + n, bi.buf, len * sizeof(float));
        return n + len;
    }
    mp_obj_t dest[2];
    mp_load_method_maybe(o, MP_QSTR__m, dest);
    if (dest[0] != MP_OBJ_NULL) {
        return flatten(dest[0], dst, n, cap);
    }
    static const qstr comps[] = {MP_QSTR_x, MP_QSTR_y, MP_QSTR_z, MP_QSTR_w};
    size_t got = 0;
    for (size_t i = 0; i < 4; i++) {
        mp_load_method_maybe(o, comps[i], dest);
        if (dest[0] == MP_OBJ_NULL) {
            break;
        }
        n = put(dst, n, cap, (float)mp_obj_get_float(dest[0]));
        got++;
    }
    if (got < 3) {
        mp_raise_TypeError(MP_ERROR_TEXT("expected a number, Vec3, Quat or Mat4"));
    }
    return n;
}

// A Mat4 argument (16 floats) into m; None/omitted gives the identity.
static void get_mat(mp_obj_t o, float *m) {
    if (o == mp_const_none) {
        static const float id[16] = {1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1};
        memcpy(m, id, sizeof id);
        return;
    }
    mp_buffer_info_t bi;
    if (mp_get_buffer(o, &bi, MP_BUFFER_READ) && bi.typecode == 'f' && bi.len == 16 * sizeof(float)) {
        memcpy(m, bi.buf, 16 * sizeof(float));
        return;
    }
    mp_obj_t dest[2];
    mp_load_method_maybe(o, MP_QSTR__m, dest);
    mp_obj_t src = dest[0] != MP_OBJ_NULL ? dest[0] : o;
    if (mp_get_buffer(src, &bi, MP_BUFFER_READ) && bi.typecode == 'f' && bi.len == 16 * sizeof(float)) {
        memcpy(m, bi.buf, 16 * sizeof(float));
        return;
    }
    if (flatten(src, m, 0, 16) != 16) {
        mp_raise_TypeError(MP_ERROR_TEXT("expected a Mat4"));
    }
}

static float *out_buf(mp_obj_t o, size_t need) {
    mp_buffer_info_t bi;
    mp_get_buffer_raise(o, &bi, MP_BUFFER_WRITE);
    if (bi.typecode != 'f' || bi.len < need * sizeof(float)) {
        mp_raise_ValueError(MP_ERROR_TEXT("output must be array('f') of 16"));
    }
    return (float *)bi.buf;
}

static int32_t opt_int(mp_obj_t o) {
    return o == mp_const_none ? -1 : mp_obj_get_int(o);
}

// An image argument: None -> -1, int, or an object with `_idx`.
static int32_t img_arg(mp_obj_t o) {
    if (o == mp_const_none) {
        return -1;
    }
    if (mp_obj_is_int(o)) {
        return mp_obj_get_int(o);
    }
    mp_obj_t dest[2];
    mp_load_method_maybe(o, MP_QSTR__idx, dest);
    if (dest[0] == MP_OBJ_NULL) {
        mp_raise_TypeError(MP_ERROR_TEXT("expected a pyxel.Image"));
    }
    return mp_obj_get_int(dest[0]);
}

static void raise_last(const char *fallback) {
    const char *e = pyxel_c_last_error();
    mp_raise_msg_varg(&mp_type_ValueError, MP_ERROR_TEXT("%s"), (e && *e) ? e : fallback);
}

// ---- math ------------------------------------------------------------------

// math(op, out, a, b=None, s=0.0) -> number of floats written to out
static mp_obj_t c_math(size_t n_args, const mp_obj_t *args) {
    float a[MAXF], b[MAXF];
    memset(a, 0, sizeof a);
    memset(b, 0, sizeof b);
    float *out = out_buf(args[1], 16);
    flatten(args[2], a, 0, MAXF);
    if (n_args > 3 && args[3] != mp_const_none) {
        flatten(args[3], b, 0, MAXF);
    }
    float s = n_args > 4 ? (float)mp_obj_get_float(args[4]) : 0.0f;
    int32_t n = pyxel_c_cube_math(mp_obj_get_int(args[0]), a, b, s, out);
    if (n < 0) {
        mp_raise_ValueError(MP_ERROR_TEXT("bad math op"));
    }
    return MP_OBJ_NEW_SMALL_INT(n);
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(c_math_obj, 3, 5, c_math);

// ---- pass / node / draw ----------------------------------------------------

// begin(cam_mat, fov, near, far, ortho(None), clear(None), x, y, w, h, target(None))
static mp_obj_t c_begin(size_t n_args, const mp_obj_t *a) {
    (void)n_args;
    float cam[16];
    get_mat(a[0], cam);
    float ortho = a[4] == mp_const_none ? 0.0f : (float)mp_obj_get_float(a[4]);
    bool ok = pyxel_c_cube_pass_begin(cam, (float)mp_obj_get_float(a[1]), (float)mp_obj_get_float(a[2]),
                                      (float)mp_obj_get_float(a[3]), ortho, opt_int(a[5]), mp_obj_get_int(a[6]),
                                      mp_obj_get_int(a[7]), mp_obj_get_int(a[8]), mp_obj_get_int(a[9]),
                                      img_arg(a[10]));
    return mp_obj_new_bool(ok);
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(c_begin_obj, 11, 11, c_begin);

static mp_obj_t c_end(void) {
    pyxel_c_cube_pass_end();
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_0(c_end_obj, c_end);

// node(opacity, shading_handle)
static mp_obj_t c_node(mp_obj_t op, mp_obj_t sh) {
    pyxel_c_cube_node((float)mp_obj_get_float(op), mp_obj_get_int(sh));
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_2(c_node_obj, c_node);

// state(which, value); value None means NaN (decal off)
static mp_obj_t c_state(mp_obj_t w, mp_obj_t v) {
    float f = v == mp_const_none ? __builtin_nanf("") : (float)mp_obj_get_float(v);
    pyxel_c_cube_state(mp_obj_get_int(w), f);
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_2(c_state_obj, c_state);

// cmd(kind, mat, col, img, colkey, text, *values)
static mp_obj_t c_cmd(size_t n_args, const mp_obj_t *a) {
    float m[16], p[MAXF];
    get_mat(a[1], m);
    size_t np = 0;
    for (size_t i = 6; i < n_args; i++) {
        np = flatten(a[i], p, np, MAXF);
    }
    const char *s = a[5] == mp_const_none ? "" : mp_obj_str_get_str(a[5]);
    if (!pyxel_c_cube_cmd(mp_obj_get_int(a[0]), m, p, np, mp_obj_get_int(a[2]), img_arg(a[3]), opt_int(a[4]), s)) {
        mp_raise_ValueError(MP_ERROR_TEXT("invalid cube draw arguments"));
    }
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(c_cmd_obj, 6, 32, c_cmd);

// prim(mat, handle, col, img, colkey)
static mp_obj_t c_prim(size_t n_args, const mp_obj_t *a) {
    (void)n_args;
    float m[16];
    get_mat(a[0], m);
    if (!pyxel_c_cube_draw_prim(m, mp_obj_get_int(a[1]), mp_obj_get_int(a[2]), img_arg(a[3]), opt_int(a[4]))) {
        raise_last("invalid primitive");
    }
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(c_prim_obj, 5, 5, c_prim);

// ---- shading ---------------------------------------------------------------

static uint32_t *colors_arg(mp_obj_t o, size_t *n) {
    if (o == mp_const_none) {
        *n = 0;
        return NULL;
    }
    mp_obj_t it = mp_getiter(o, NULL);
    size_t cap = 16, len = 0;
    uint32_t *v = m_new(uint32_t, cap);
    mp_obj_t x;
    while ((x = mp_iternext(it)) != MP_OBJ_STOP_ITERATION) {
        if (len == cap) {
            v = m_renew(uint32_t, v, cap, cap * 2);
            cap *= 2;
        }
        v[len++] = (uint32_t)mp_obj_get_int_truncated(x);
    }
    *n = len;
    return v;
}

static mp_obj_t c_shading_new(mp_obj_t colors) {
    size_t n;
    uint32_t *v = colors_arg(colors, &n);
    return MP_OBJ_NEW_SMALL_INT(pyxel_c_cube_shading_new(v, n));
}
static MP_DEFINE_CONST_FUN_OBJ_1(c_shading_new_obj, c_shading_new);

static mp_obj_t c_shading_build(mp_obj_t h, mp_obj_t colors) {
    size_t n;
    uint32_t *v = colors_arg(colors, &n);
    pyxel_c_cube_shading_build(mp_obj_get_int(h), v, n);
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_2(c_shading_build_obj, c_shading_build);

static mp_obj_t c_shading_free(mp_obj_t h) {
    pyxel_c_cube_shading_free(mp_obj_get_int(h));
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_1(c_shading_free_obj, c_shading_free);

// shading_dir(h[, vec]) -> (x, y, z)
static mp_obj_t c_shading_dir(size_t n_args, const mp_obj_t *a) {
    float v[MAXF] = {0}, out[3] = {0};
    bool set = n_args > 1;
    if (set) {
        if (flatten(a[1], v, 0, MAXF) < 3) {
            mp_raise_TypeError(MP_ERROR_TEXT("expected a Vec3"));
        }
    }
    pyxel_c_cube_shading_dir(mp_obj_get_int(a[0]), set, v[0], v[1], v[2], out);
    mp_obj_t t[3] = {mp_obj_new_float(out[0]), mp_obj_new_float(out[1]), mp_obj_new_float(out[2])};
    return mp_obj_new_tuple(3, t);
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(c_shading_dir_obj, 1, 2, c_shading_dir);

// shading_entry(h, col, level[, (a, b)]) -> (a, b)
static mp_obj_t c_shading_entry(size_t n_args, const mp_obj_t *a) {
    int32_t x = 0, y = 0;
    bool set = n_args > 3;
    if (set) {
        mp_obj_t *items;
        mp_obj_get_array_fixed_n(a[3], 2, &items);
        x = mp_obj_get_int(items[0]);
        y = mp_obj_get_int(items[1]);
    }
    if (!pyxel_c_cube_shading_entry(mp_obj_get_int(a[0]), mp_obj_get_int(a[1]), mp_obj_get_int(a[2]), set, &x,
                                    &y)) {
        mp_raise_msg(&mp_type_IndexError, MP_ERROR_TEXT("shading index out of range"));
    }
    mp_obj_t t[2] = {MP_OBJ_NEW_SMALL_INT(x), MP_OBJ_NEW_SMALL_INT(y)};
    return mp_obj_new_tuple(2, t);
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(c_shading_entry_obj, 3, 4, c_shading_entry);

// ---- primitives ------------------------------------------------------------

static float *floats_arg(mp_obj_t o, size_t *n) {
    size_t len;
    mp_obj_t *items;
    mp_buffer_info_t bi;
    if (o == mp_const_none) {
        *n = 0;
        return NULL;
    }
    if (mp_get_buffer(o, &bi, MP_BUFFER_READ) && bi.typecode == 'f') {
        *n = bi.len / sizeof(float);
        return (float *)bi.buf;
    }
    mp_obj_get_array(o, &len, &items);
    float *v = m_new(float, len ? len : 1);
    for (size_t i = 0; i < len; i++) {
        v[i] = (float)mp_obj_get_float(items[i]);
    }
    *n = len;
    return v;
}

static bool is_float_buffer(mp_obj_t o) {
    mp_buffer_info_t bi;
    return mp_get_buffer(o, &bi, MP_BUFFER_READ) && bi.typecode == 'f';
}

// prim_new(mode, cull, positions, indices, normals, uvs) -> handle
static mp_obj_t c_prim_new(size_t n_args, const mp_obj_t *a) {
    (void)n_args;
    size_t npos, nnrm, nuvs, nidx = 0;
    float *pos = floats_arg(a[2], &npos);
    float *nrm = floats_arg(a[4], &nnrm);
    float *uvs = floats_arg(a[5], &nuvs);
    int32_t *idx = NULL;
    if (a[3] != mp_const_none) {
        mp_obj_t *items;
        mp_obj_get_array(a[3], &nidx, &items);
        idx = m_new(int32_t, nidx ? nidx : 1);
        for (size_t i = 0; i < nidx; i++) {
            idx[i] = mp_obj_get_int(items[i]);
        }
    }
    int32_t h = pyxel_c_cube_prim_new(mp_obj_get_int(a[0]), mp_obj_get_int(a[1]), pos, npos, idx, nidx, nrm, nnrm,
                                      uvs, nuvs);
    // Large, and not needed any more: do not wait for the garbage collection.
    // (An array('f') is used as it is and stays the caller's.)
    if (pos && !is_float_buffer(a[2])) m_del(float, pos, npos ? npos : 1);
    if (nrm && !is_float_buffer(a[4])) m_del(float, nrm, nnrm ? nnrm : 1);
    if (uvs && !is_float_buffer(a[5])) m_del(float, uvs, nuvs ? nuvs : 1);
    if (idx) m_del(int32_t, idx, nidx ? nidx : 1);
    return MP_OBJ_NEW_SMALL_INT(h);
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(c_prim_new_obj, 6, 6, c_prim_new);

// prim_factory(kind, a, b, c) -> handle
static mp_obj_t c_prim_factory(size_t n_args, const mp_obj_t *a) {
    (void)n_args;
    return MP_OBJ_NEW_SMALL_INT(pyxel_c_cube_prim_factory(mp_obj_get_int(a[0]), (float)mp_obj_get_float(a[1]),
                                                          (float)mp_obj_get_float(a[2]),
                                                          (float)mp_obj_get_float(a[3])));
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(c_prim_factory_obj, 4, 4, c_prim_factory);

static mp_obj_t c_prim_free(mp_obj_t h) {
    pyxel_c_cube_prim_free(mp_obj_get_int(h));
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_1(c_prim_free_obj, c_prim_free);

static mp_obj_t c_prim_normals(mp_obj_t h) {
    pyxel_c_cube_prim_compute_normals(mp_obj_get_int(h));
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_1(c_prim_normals_obj, c_prim_normals);

// prim_attr(h, which[, value]) -> value  (which: 0 mode, 1 cull)
static mp_obj_t c_prim_attr(size_t n_args, const mp_obj_t *a) {
    bool set = n_args > 2;
    return MP_OBJ_NEW_SMALL_INT(
        pyxel_c_cube_prim_attr(mp_obj_get_int(a[0]), mp_obj_get_int(a[1]), set, set ? mp_obj_get_int(a[2]) : 0));
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(c_prim_attr_obj, 2, 3, c_prim_attr);

// prim_array(h, which) -> list  (0 positions 1 normals 2 uvs 3 indices)
static mp_obj_t c_prim_array(mp_obj_t h, mp_obj_t w) {
    int32_t hh = mp_obj_get_int(h), which = mp_obj_get_int(w);
    int32_t n = pyxel_c_cube_prim_array(hh, which, NULL, 0);
    if (n < 0) {
        mp_raise_ValueError(MP_ERROR_TEXT("invalid primitive"));
    }
    float *v = m_new(float, n ? n : 1);
    pyxel_c_cube_prim_array(hh, which, v, n);
    mp_obj_t list = mp_obj_new_list(n, NULL);
    mp_obj_list_t *l = MP_OBJ_TO_PTR(list);
    for (int32_t i = 0; i < n; i++) {
        l->items[i] = which == 3 ? MP_OBJ_NEW_SMALL_INT((int32_t)v[i]) : mp_obj_new_float(v[i]);
    }
    m_del(float, v, n ? n : 1);
    return list;
}
static MP_DEFINE_CONST_FUN_OBJ_2(c_prim_array_obj, c_prim_array);

// prim_set_array(h, which, values)
static mp_obj_t c_prim_set_array(mp_obj_t h, mp_obj_t w, mp_obj_t vals) {
    size_t n;
    float *v = floats_arg(vals, &n);
    if (!pyxel_c_cube_prim_set_array(mp_obj_get_int(h), mp_obj_get_int(w), v, n)) {
        mp_raise_ValueError(MP_ERROR_TEXT("invalid primitive"));
    }
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_3(c_prim_set_array_obj, c_prim_set_array);

// ---- standalone images -----------------------------------------------------

static mp_obj_t c_image_new(mp_obj_t w, mp_obj_t h) {
    int32_t r = pyxel_c_image_new(mp_obj_get_int(w), mp_obj_get_int(h));
    if (r < 0) {
        raise_last("image allocation failed");
    }
    return MP_OBJ_NEW_SMALL_INT(r);
}
static MP_DEFINE_CONST_FUN_OBJ_2(c_image_new_obj, c_image_new);

// image_from_file(bridge_path, incl_colors) -> handle (path already mapped by pyxel.py)
static mp_obj_t c_image_from_file(mp_obj_t path, mp_obj_t incl) {
    int32_t r = pyxel_c_image_from_file(pyxel_bridge_path(path), mp_obj_is_true(incl));
    if (r < 0) {
        raise_last("image load failed");
    }
    return MP_OBJ_NEW_SMALL_INT(r);
}
static MP_DEFINE_CONST_FUN_OBJ_2(c_image_from_file_obj, c_image_from_file);

static mp_obj_t c_image_free(mp_obj_t h) {
    pyxel_c_image_free(mp_obj_get_int(h));
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_1(c_image_free_obj, c_image_free);

static mp_obj_t c_image_size(mp_obj_t h) {
    uint32_t w = 0, hh = 0;
    if (!pyxel_c_image_size(mp_obj_get_int(h), &w, &hh)) {
        mp_raise_ValueError(MP_ERROR_TEXT("invalid image"));
    }
    mp_obj_t t[2] = {MP_OBJ_NEW_SMALL_INT(w), MP_OBJ_NEW_SMALL_INT(hh)};
    return mp_obj_new_tuple(2, t);
}
static MP_DEFINE_CONST_FUN_OBJ_1(c_image_size_obj, c_image_size);

// ---- Mesh (GLB) / Motion --------------------------------------------------

static mp_obj_t none_if_neg(int32_t v) {
    return v < 0 ? mp_const_none : MP_OBJ_NEW_SMALL_INT(v);
}

// mesh_load(bridge_path, colkey(None), fps) -> handle (path already mapped by cube.py)
static mp_obj_t c_mesh_load(mp_obj_t path, mp_obj_t colkey, mp_obj_t fps) {
    int32_t r = pyxel_c_cube_mesh_load(pyxel_bridge_path(path), opt_int(colkey), (float)mp_obj_get_float(fps));
    if (r < 0) {
        raise_last("GLB load failed");
    }
    return MP_OBJ_NEW_SMALL_INT(r);
}
static MP_DEFINE_CONST_FUN_OBJ_3(c_mesh_load_obj, c_mesh_load);

static mp_obj_t c_mesh_free(mp_obj_t h) {
    pyxel_c_cube_mesh_free(mp_obj_get_int(h));
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_1(c_mesh_free_obj, c_mesh_free);

// mesh_count(h, which) -> parts (0) / motions (1)
static mp_obj_t c_mesh_count(mp_obj_t h, mp_obj_t which) {
    int32_t n = pyxel_c_cube_mesh_count(mp_obj_get_int(h), mp_obj_get_int(which));
    if (n < 0) {
        mp_raise_ValueError(MP_ERROR_TEXT("invalid mesh"));
    }
    return MP_OBJ_NEW_SMALL_INT(n);
}
static MP_DEFINE_CONST_FUN_OBJ_2(c_mesh_count_obj, c_mesh_count);

// mesh_part(h, i, out_mat) -> (primitive handle or None, parent)
static mp_obj_t c_mesh_part(mp_obj_t h, mp_obj_t i, mp_obj_t out) {
    int32_t parent = -1;
    int32_t p = pyxel_c_cube_mesh_part(mp_obj_get_int(h), mp_obj_get_int(i), out_buf(out, 16), &parent);
    if (p < -1) {
        mp_raise_ValueError(MP_ERROR_TEXT("invalid mesh part"));
    }
    mp_obj_t t[2] = {none_if_neg(p), MP_OBJ_NEW_SMALL_INT(parent)};
    return mp_obj_new_tuple(2, t);
}
static MP_DEFINE_CONST_FUN_OBJ_3(c_mesh_part_obj, c_mesh_part);

// mesh_material(h, i) -> (col, image handle or None, colkey or None); i < 0: the mesh's own.
// None for a part without its own material (it uses the mesh's).
static mp_obj_t c_mesh_material(mp_obj_t h, mp_obj_t i) {
    int32_t col = 7, img = -1, ck = -1;
    if (!pyxel_c_cube_mesh_material(mp_obj_get_int(h), mp_obj_get_int(i), &col, &img, &ck)) {
        mp_raise_ValueError(MP_ERROR_TEXT("invalid mesh part"));
    }
    if (col == INT32_MIN) {
        return mp_const_none;
    }
    mp_obj_t t[3] = {MP_OBJ_NEW_SMALL_INT(col), none_if_neg(img), none_if_neg(ck)};
    return mp_obj_new_tuple(3, t);
}
static MP_DEFINE_CONST_FUN_OBJ_2(c_mesh_material_obj, c_mesh_material);

// mesh_str(h, kind, i) -> part name (0) / motion name (1)
static mp_obj_t c_mesh_str(mp_obj_t h, mp_obj_t kind, mp_obj_t i) {
    int32_t hh = mp_obj_get_int(h), k = mp_obj_get_int(kind), ii = mp_obj_get_int(i);
    int32_t n = pyxel_c_cube_mesh_str(hh, k, ii, NULL, 0);
    if (n < 0) {
        mp_raise_ValueError(MP_ERROR_TEXT("invalid mesh index"));
    }
    vstr_t v;
    vstr_init_len(&v, n);
    pyxel_c_cube_mesh_str(hh, k, ii, v.buf, n);
    return mp_obj_new_str_from_vstr(&v);
}
static MP_DEFINE_CONST_FUN_OBJ_3(c_mesh_str_obj, c_mesh_str);

// motion_value(h, i, which, frame, loop) -> length (0) / resolved frame (1)
static mp_obj_t c_motion_value(size_t n_args, const mp_obj_t *a) {
    (void)n_args;
    float v = pyxel_c_cube_motion_value(mp_obj_get_int(a[0]), mp_obj_get_int(a[1]), mp_obj_get_int(a[2]),
                                        (float)mp_obj_get_float(a[3]), mp_obj_is_true(a[4]));
    if (v != v) {
        mp_raise_ValueError(MP_ERROR_TEXT("invalid motion"));
    }
    return mp_obj_new_float(v);
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(c_motion_value_obj, 5, 5, c_motion_value);

// motion_sample(h, i, frame, loop, out_idx array('i'), out_mats array('f')) -> count
// i < 0: the rest pose of the animated parts. The outputs hold up to
// len(out_idx) pairs; the count may be larger (then only that many are written).
static mp_obj_t c_motion_sample(size_t n_args, const mp_obj_t *a) {
    (void)n_args;
    mp_buffer_info_t bi, bm;
    mp_get_buffer_raise(a[4], &bi, MP_BUFFER_WRITE);
    mp_get_buffer_raise(a[5], &bm, MP_BUFFER_WRITE);
    if ((bi.typecode != 'i' && bi.typecode != 'l') || bm.typecode != 'f') {
        mp_raise_TypeError(MP_ERROR_TEXT("expected array('i') and array('f')"));
    }
    uint32_t cap = bi.len / sizeof(int32_t);
    if (bm.len / (16 * sizeof(float)) < cap) {
        cap = bm.len / (16 * sizeof(float));
    }
    int32_t n = pyxel_c_cube_motion_sample(mp_obj_get_int(a[0]), mp_obj_get_int(a[1]), (float)mp_obj_get_float(a[2]),
                                           mp_obj_is_true(a[3]), (int32_t *)bi.buf, (float *)bm.buf, cap);
    if (n < 0) {
        mp_raise_ValueError(MP_ERROR_TEXT("invalid motion"));
    }
    return MP_OBJ_NEW_SMALL_INT(n);
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(c_motion_sample_obj, 6, 6, c_motion_sample);

static const mp_rom_map_elem_t cube_globals_table[] = {
    {MP_ROM_QSTR(MP_QSTR___name__), MP_ROM_QSTR(MP_QSTR__pyxelcube)},
    {MP_ROM_QSTR(MP_QSTR_math), MP_ROM_PTR(&c_math_obj)},
    {MP_ROM_QSTR(MP_QSTR_begin), MP_ROM_PTR(&c_begin_obj)},
    {MP_ROM_QSTR(MP_QSTR_end), MP_ROM_PTR(&c_end_obj)},
    {MP_ROM_QSTR(MP_QSTR_node), MP_ROM_PTR(&c_node_obj)},
    {MP_ROM_QSTR(MP_QSTR_state), MP_ROM_PTR(&c_state_obj)},
    {MP_ROM_QSTR(MP_QSTR_cmd), MP_ROM_PTR(&c_cmd_obj)},
    {MP_ROM_QSTR(MP_QSTR_prim), MP_ROM_PTR(&c_prim_obj)},
    {MP_ROM_QSTR(MP_QSTR_shading_new), MP_ROM_PTR(&c_shading_new_obj)},
    {MP_ROM_QSTR(MP_QSTR_shading_build), MP_ROM_PTR(&c_shading_build_obj)},
    {MP_ROM_QSTR(MP_QSTR_shading_free), MP_ROM_PTR(&c_shading_free_obj)},
    {MP_ROM_QSTR(MP_QSTR_shading_dir), MP_ROM_PTR(&c_shading_dir_obj)},
    {MP_ROM_QSTR(MP_QSTR_shading_entry), MP_ROM_PTR(&c_shading_entry_obj)},
    {MP_ROM_QSTR(MP_QSTR_prim_new), MP_ROM_PTR(&c_prim_new_obj)},
    {MP_ROM_QSTR(MP_QSTR_prim_factory), MP_ROM_PTR(&c_prim_factory_obj)},
    {MP_ROM_QSTR(MP_QSTR_prim_free), MP_ROM_PTR(&c_prim_free_obj)},
    {MP_ROM_QSTR(MP_QSTR_prim_normals), MP_ROM_PTR(&c_prim_normals_obj)},
    {MP_ROM_QSTR(MP_QSTR_prim_attr), MP_ROM_PTR(&c_prim_attr_obj)},
    {MP_ROM_QSTR(MP_QSTR_prim_array), MP_ROM_PTR(&c_prim_array_obj)},
    {MP_ROM_QSTR(MP_QSTR_prim_set_array), MP_ROM_PTR(&c_prim_set_array_obj)},
    {MP_ROM_QSTR(MP_QSTR_image_new), MP_ROM_PTR(&c_image_new_obj)},
    {MP_ROM_QSTR(MP_QSTR_image_from_file), MP_ROM_PTR(&c_image_from_file_obj)},
    {MP_ROM_QSTR(MP_QSTR_image_free), MP_ROM_PTR(&c_image_free_obj)},
    {MP_ROM_QSTR(MP_QSTR_image_size), MP_ROM_PTR(&c_image_size_obj)},
    {MP_ROM_QSTR(MP_QSTR_mesh_load), MP_ROM_PTR(&c_mesh_load_obj)},
    {MP_ROM_QSTR(MP_QSTR_mesh_free), MP_ROM_PTR(&c_mesh_free_obj)},
    {MP_ROM_QSTR(MP_QSTR_mesh_count), MP_ROM_PTR(&c_mesh_count_obj)},
    {MP_ROM_QSTR(MP_QSTR_mesh_part), MP_ROM_PTR(&c_mesh_part_obj)},
    {MP_ROM_QSTR(MP_QSTR_mesh_material), MP_ROM_PTR(&c_mesh_material_obj)},
    {MP_ROM_QSTR(MP_QSTR_mesh_str), MP_ROM_PTR(&c_mesh_str_obj)},
    {MP_ROM_QSTR(MP_QSTR_motion_value), MP_ROM_PTR(&c_motion_value_obj)},
    {MP_ROM_QSTR(MP_QSTR_motion_sample), MP_ROM_PTR(&c_motion_sample_obj)},
};
static MP_DEFINE_CONST_DICT(cube_globals, cube_globals_table);

const mp_obj_module_t pyxel_cube_user_cmodule = {
    .base = {&mp_type_module},
    .globals = (mp_obj_dict_t *)&cube_globals,
};

MP_REGISTER_MODULE(MP_QSTR__pyxelcube, pyxel_cube_user_cmodule);
