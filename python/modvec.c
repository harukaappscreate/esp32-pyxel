// Vec3, Quat and Mat4 of pyxel.cube as types of MicroPython (module
// _pyxelvec). The calculations are those of Pyxel's engine, except the most
// frequent ones, which are here.
// Copyright (c) 2026 haruka_apps. MIT License.
#include <math.h>
#include <string.h>
#include "py/binary.h"
#include "py/objarray.h"
#include "py/runtime.h"

int32_t pyxel_c_cube_math(int32_t op, const float *a, const float *b, float s, float *out);

typedef struct {
    mp_obj_base_t base;
    float v[];  // 3, 4, or 16 (rows)
} vec_t;

extern const mp_obj_type_t vec3_type, quat_type, mat4_type;
static size_t size_of(const mp_obj_type_t *t) { return t == &vec3_type ? 3 : t == &quat_type ? 4 : 16; }

static const struct { mp_obj_base_t base; float v[16]; } identity = {
    { &mat4_type }, { 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1 } };
#define V3(name, x, y, z) static const struct { mp_obj_base_t base; float v[3]; } name = { { &vec3_type }, { x, y, z } }
V3(zero, 0, 0, 0);
V3(one, 1, 1, 1);
V3(right, 1, 0, 0);
V3(left, -1, 0, 0);
V3(up, 0, 1, 0);
V3(down, 0, -1, 0);
V3(forward, 0, 0, -1);
V3(back, 0, 0, 1);
static const struct { mp_obj_base_t base; float v[4]; } no_turn = { { &quat_type }, { 0, 0, 0, 1 } };

static vec_t *new_vec(const mp_obj_type_t *type) {
    vec_t *o = m_malloc(sizeof(vec_t) + size_of(type) * sizeof(float));
    o->base.type = type;
    return o;
}
mp_obj_t port_new_mat4(const float *m) {
    vec_t *o = new_vec(&mat4_type);
    memcpy(o->v, m, 16 * sizeof(float));
    return MP_OBJ_FROM_PTR(o);
}
static mp_obj_t vec3(float x, float y, float z) {
    vec_t *o = new_vec(&vec3_type);
    o->v[0] = x;
    o->v[1] = y;
    o->v[2] = z;
    return MP_OBJ_FROM_PTR(o);
}

// The `n` numbers of a value: one of these types, another object with numbers
// in memory (array), or a list or tuple. `room` is for the last case.
static const float *numbers(mp_obj_t o, size_t n, float *room) {
    if (mp_obj_is_obj(o)) {
        const mp_obj_type_t *t = mp_obj_get_type(o);
        if ((t == &vec3_type || t == &quat_type || t == &mat4_type) && size_of(t) == n) return ((vec_t *)MP_OBJ_TO_PTR(o))->v;
        mp_buffer_info_t b;
        if (mp_get_buffer(o, &b, MP_BUFFER_READ)) {
            if (b.typecode == 'f' && b.len == n * sizeof(float)) return b.buf;
        } else if (mp_obj_is_type(o, &mp_type_tuple) || mp_obj_is_type(o, &mp_type_list)) {
            size_t len;
            mp_obj_t *item;
            mp_obj_get_array(o, &len, &item);
            if (len == n) {
                for (size_t i = 0; i < n; i++) room[i] = mp_obj_get_float(item[i]);
                return room;
            }
        }
    }
    mp_raise_msg_varg(&mp_type_TypeError, MP_ERROR_TEXT("expected a %s, not %s"),
                      n == 3 ? "Vec3" : n == 4 ? "Quat" : "Mat4", mp_obj_get_type_str(o));
}

const float *port_numbers(mp_obj_t o, size_t n, float *room) { return numbers(o, n, room); }
mp_obj_t port_new_vec3(const float *v) { return vec3(v[0], v[1], v[2]); }

// A calculation of the engine; `type` is that of the result (NULL: a number).
static mp_obj_t engine(int op, const float *a, const float *b, float s, const mp_obj_type_t *type) {
    float out[16];
    pyxel_c_cube_math(op, a, b ? b : a, s, out);
    if (!type) return mp_obj_new_float(out[0]);
    vec_t *o = new_vec(type);
    memcpy(o->v, out, size_of(type) * sizeof(float));
    return MP_OBJ_FROM_PTR(o);
}

// Methods: name, number in the engine, result, then what the arguments are.
#define NUMBERS(o, n) numbers(o, n, (float[n]){0})
#define F1(fn, op, type, na) \
    static mp_obj_t fn(mp_obj_t a) { return engine(op, NUMBERS(a, na), NULL, 0, type); } \
    static MP_DEFINE_CONST_FUN_OBJ_1(fn##_obj, fn);
#define F2(fn, op, type, na, nb) \
    static mp_obj_t fn(mp_obj_t a, mp_obj_t b) { return engine(op, NUMBERS(a, na), NUMBERS(b, nb), 0, type); } \
    static MP_DEFINE_CONST_FUN_OBJ_2(fn##_obj, fn);
#define F2S(fn, op, type, na) \
    static mp_obj_t fn(mp_obj_t a, mp_obj_t s) { return engine(op, NUMBERS(a, na), NULL, mp_obj_get_float(s), type); } \
    static MP_DEFINE_CONST_FUN_OBJ_2(fn##_obj, fn);
#define F3S(fn, op, type, na, nb) \
    static mp_obj_t fn(mp_obj_t a, mp_obj_t b, mp_obj_t s) { \
        return engine(op, NUMBERS(a, na), NUMBERS(b, nb), mp_obj_get_float(s), type); } \
    static MP_DEFINE_CONST_FUN_OBJ_3(fn##_obj, fn);
#define METHOD(name, fn) { MP_ROM_QSTR(MP_QSTR_##name), MP_ROM_PTR(&fn##_obj) }
#define STATIC(name, fn) { MP_ROM_QSTR(MP_QSTR_##name), MP_ROM_PTR(&fn##_static) }
#define CONSTANT(name, o) { MP_ROM_QSTR(MP_QSTR_##name), MP_ROM_PTR(&o) }

// ---- what all three have

static void vec_print(const mp_print_t *print, mp_obj_t self, mp_print_kind_t kind) {
    vec_t *o = MP_OBJ_TO_PTR(self);
    size_t n = size_of(o->base.type);
    mp_printf(print, "%q(", (qstr)o->base.type->name);
    for (size_t i = 0; i < n; i++) {
        if (n == 16 && i % 4 == 0) mp_print_str(print, i ? "], [" : "[");
        else if (i) mp_print_str(print, ", ");
        mp_printf(print, "%g", (double)o->v[i]);
    }
    mp_print_str(print, n == 16 ? "])" : ")");
}

static mp_obj_t to_tuple(mp_obj_t self) {
    vec_t *o = MP_OBJ_TO_PTR(self);
    mp_obj_t t[16];
    size_t n = size_of(o->base.type);
    for (size_t i = 0; i < n; i++) t[i] = mp_obj_new_float(o->v[i]);
    return mp_obj_new_tuple(n, t);
}
static mp_obj_t vec_getiter(mp_obj_t self, mp_obj_iter_buf_t *buf) { return mp_getiter(to_tuple(self), buf); }

static mp_int_t vec_buffer(mp_obj_t self, mp_buffer_info_t *b, mp_uint_t flags) {
    if (flags & MP_BUFFER_WRITE) return 1;
    vec_t *o = MP_OBJ_TO_PTR(self);
    b->buf = o->v;
    b->len = size_of(o->base.type) * sizeof(float);
    b->typecode = 'f';
    return 0;
}

static mp_obj_t vec_subscr(mp_obj_t self, mp_obj_t index, mp_obj_t value) {
    if (value != MP_OBJ_SENTINEL) return MP_OBJ_NULL;
    vec_t *o = MP_OBJ_TO_PTR(self);
    if (o->base.type == &mat4_type) {
        mp_obj_t *at;
        mp_obj_get_array_fixed_n(index, 2, &at);
        mp_int_t r = mp_obj_get_int(at[0]), c = mp_obj_get_int(at[1]);
        if (r < 0 || r > 3 || c < 0 || c > 3) mp_raise_msg(&mp_type_IndexError, MP_ERROR_TEXT("Mat4 index out of range"));
        return mp_obj_new_float(o->v[r * 4 + c]);
    }
    return mp_obj_new_float(o->v[mp_get_index(o->base.type, size_of(o->base.type), index, false)]);
}

static mp_obj_t vec_unary(mp_unary_op_t op, mp_obj_t self) {
    vec_t *o = MP_OBJ_TO_PTR(self);
    size_t n = size_of(o->base.type);
    switch (op) {
        case MP_UNARY_OP_BOOL: return mp_const_true;
        case MP_UNARY_OP_LEN: return n == 16 ? MP_OBJ_NULL : MP_OBJ_NEW_SMALL_INT(n);
        case MP_UNARY_OP_HASH: return mp_unary_op(op, to_tuple(self));
        case MP_UNARY_OP_POSITIVE: return self;
        case MP_UNARY_OP_NEGATIVE: {
            if (n == 16) return MP_OBJ_NULL;
            vec_t *r = new_vec(o->base.type);
            for (size_t i = 0; i < n; i++) r->v[i] = -o->v[i];
            return MP_OBJ_FROM_PTR(r);
        }
        default: return MP_OBJ_NULL;
    }
}

// x, y, z, w: `n` of them. Everything else is in the type's dictionary.
static bool letters(mp_obj_t self, qstr attr, mp_obj_t *dest, size_t n) {
    vec_t *o = MP_OBJ_TO_PTR(self);
    size_t i = attr == MP_QSTR_x ? 0 : attr == MP_QSTR_y ? 1 : attr == MP_QSTR_z ? 2 : attr == MP_QSTR_w ? 3 : 4;
    if (i >= n) return false;
    if (dest[0] == MP_OBJ_NULL) {
        dest[0] = mp_obj_new_float(o->v[i]);
    } else if (dest[1] != MP_OBJ_NULL) {
        // The constants are in the flash.
        if ((void *)o == &zero || (void *)o == &one || (void *)o == &right || (void *)o == &left || (void *)o == &up ||
            (void *)o == &down || (void *)o == &forward || (void *)o == &back || (void *)o == &no_turn) {
            mp_raise_msg(&mp_type_AttributeError, MP_ERROR_TEXT("this one is a constant"));
        }
        o->v[i] = mp_obj_get_float(dest[1]);
        dest[0] = MP_OBJ_NULL;
    }
    return true;
}
static bool same(const float *a, const float *b, size_t n) {
    for (size_t i = 0; i < n; i++) if (a[i] != b[i]) return false;
    return true;
}

// ---- Vec3

static mp_obj_t vec3_new(const mp_obj_type_t *type, size_t n_args, size_t n_kw, const mp_obj_t *args) {
    float v[4] = { 0, 0, 0, 1 };
    size_t n = type == &quat_type ? 4 : 3;
    mp_arg_check_num(n_args, n_kw, 0, n, true);
    for (size_t i = 0; i < n_args; i++) v[i] = mp_obj_get_float(args[i]);
    for (size_t i = 0; i < n_kw; i++) {
        qstr k = mp_obj_str_get_qstr(args[n_args + 2 * i]);
        size_t at = k == MP_QSTR_x ? 0 : k == MP_QSTR_y ? 1 : k == MP_QSTR_z ? 2 : k == MP_QSTR_w ? 3 : 4;
        if (at >= n) mp_raise_TypeError(MP_ERROR_TEXT("unexpected keyword argument"));
        v[at] = mp_obj_get_float(args[n_args + 2 * i + 1]);
    }
    vec_t *o = new_vec(type);
    memcpy(o->v, v, n * sizeof(float));
    return MP_OBJ_FROM_PTR(o);
}

static mp_obj_t vec3_binary(mp_binary_op_t op, mp_obj_t lhs, mp_obj_t rhs) {
    const float *a = ((vec_t *)MP_OBJ_TO_PTR(lhs))->v;
    bool vec = mp_obj_is_type(rhs, &vec3_type);
    const float *b = vec ? ((vec_t *)MP_OBJ_TO_PTR(rhs))->v : NULL;
    mp_float_t s;
    switch (op) {
        case MP_BINARY_OP_EQUAL: return mp_obj_new_bool(vec && same(a, b, 3));
        case MP_BINARY_OP_ADD:
        case MP_BINARY_OP_INPLACE_ADD: return vec ? vec3(a[0] + b[0], a[1] + b[1], a[2] + b[2]) : MP_OBJ_NULL;
        case MP_BINARY_OP_SUBTRACT:
        case MP_BINARY_OP_INPLACE_SUBTRACT: return vec ? vec3(a[0] - b[0], a[1] - b[1], a[2] - b[2]) : MP_OBJ_NULL;
        case MP_BINARY_OP_MULTIPLY:
        case MP_BINARY_OP_REVERSE_MULTIPLY:
        case MP_BINARY_OP_INPLACE_MULTIPLY:
            return !vec && mp_obj_get_float_maybe(rhs, &s) ? vec3(a[0] * s, a[1] * s, a[2] * s) : MP_OBJ_NULL;
        case MP_BINARY_OP_TRUE_DIVIDE:
        case MP_BINARY_OP_INPLACE_TRUE_DIVIDE:
            if (vec || !mp_obj_get_float_maybe(rhs, &s)) return MP_OBJ_NULL;
            if (s == 0) mp_raise_msg(&mp_type_ZeroDivisionError, MP_ERROR_TEXT("divide by zero"));
            return vec3(a[0] / s, a[1] / s, a[2] / s);
        default: return MP_OBJ_NULL;
    }
}

static void vec3_attr(mp_obj_t self, qstr attr, mp_obj_t *dest) {
    if (!letters(self, attr, dest, 3) && dest[0] == MP_OBJ_NULL) dest[1] = MP_OBJ_SENTINEL;
}

static float dot3(const float *a, const float *b) { return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]; }
static mp_obj_t v_dot(mp_obj_t a, mp_obj_t b) { return mp_obj_new_float(dot3(NUMBERS(a, 3), NUMBERS(b, 3))); }
static MP_DEFINE_CONST_FUN_OBJ_2(v_dot_obj, v_dot);
static mp_obj_t v_cross(mp_obj_t a_in, mp_obj_t b_in) {
    const float *a = NUMBERS(a_in, 3), *b = NUMBERS(b_in, 3);
    return vec3(a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]);
}
static MP_DEFINE_CONST_FUN_OBJ_2(v_cross_obj, v_cross);
static mp_obj_t v_length_squared(mp_obj_t a) { return v_dot(a, a); }
static MP_DEFINE_CONST_FUN_OBJ_1(v_length_squared_obj, v_length_squared);
static mp_obj_t v_length(mp_obj_t a) { const float *v = NUMBERS(a, 3); return mp_obj_new_float(sqrtf(dot3(v, v))); }
static MP_DEFINE_CONST_FUN_OBJ_1(v_length_obj, v_length);
static mp_obj_t v_distance_squared(mp_obj_t a_in, mp_obj_t b_in) {
    const float *a = NUMBERS(a_in, 3), *b = NUMBERS(b_in, 3);
    float d[3] = { a[0] - b[0], a[1] - b[1], a[2] - b[2] };
    return mp_obj_new_float(dot3(d, d));
}
static MP_DEFINE_CONST_FUN_OBJ_2(v_distance_squared_obj, v_distance_squared);
static mp_obj_t v_min(mp_obj_t a_in, mp_obj_t b_in) {
    const float *a = NUMBERS(a_in, 3), *b = NUMBERS(b_in, 3);
    return vec3(fminf(a[0], b[0]), fminf(a[1], b[1]), fminf(a[2], b[2]));
}
static MP_DEFINE_CONST_FUN_OBJ_2(v_min_obj, v_min);
static mp_obj_t v_max(mp_obj_t a_in, mp_obj_t b_in) {
    const float *a = NUMBERS(a_in, 3), *b = NUMBERS(b_in, 3);
    return vec3(fmaxf(a[0], b[0]), fmaxf(a[1], b[1]), fmaxf(a[2], b[2]));
}
static MP_DEFINE_CONST_FUN_OBJ_2(v_max_obj, v_max);
static mp_obj_t v_lerp(mp_obj_t a_in, mp_obj_t b_in, mp_obj_t t_in) {
    const float *a = NUMBERS(a_in, 3), *b = NUMBERS(b_in, 3);
    float t = mp_obj_get_float(t_in);
    return vec3(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t);
}
static MP_DEFINE_CONST_FUN_OBJ_3(v_lerp_obj, v_lerp);
F2(v_distance, 42, NULL, 3, 3)
F2(v_angle, 33, NULL, 3, 3)
F1(v_normalize, 32, &vec3_type, 3)
F2S(v_clamp_length, 34, &vec3_type, 3)
F3S(v_slerp, 36, &vec3_type, 3, 3)
F2(v_reflect, 37, &vec3_type, 3, 3)
F2(v_project, 38, &vec3_type, 3, 3)
F2(v_to_local, 39, &vec3_type, 3, 16)
F2(v_to_local_dir, 40, &vec3_type, 3, 16)
static mp_obj_t v_to_world(mp_obj_t v, mp_obj_t m) { return engine(2, NUMBERS(m, 16), NUMBERS(v, 3), 0, &vec3_type); }
static MP_DEFINE_CONST_FUN_OBJ_2(v_to_world_obj, v_to_world);
static mp_obj_t v_to_world_dir(mp_obj_t v, mp_obj_t m) { return engine(3, NUMBERS(m, 16), NUMBERS(v, 3), 0, &vec3_type); }
static MP_DEFINE_CONST_FUN_OBJ_2(v_to_world_dir_obj, v_to_world_dir);

static const mp_rom_map_elem_t vec3_table[] = {
    METHOD(dot, v_dot), METHOD(cross, v_cross), METHOD(length, v_length), METHOD(length_squared, v_length_squared),
    METHOD(distance_to, v_distance), METHOD(distance_squared_to, v_distance_squared), METHOD(angle_to, v_angle),
    METHOD(normalize, v_normalize), METHOD(clamp_length, v_clamp_length), METHOD(min, v_min), METHOD(max, v_max),
    METHOD(lerp, v_lerp), METHOD(slerp, v_slerp), METHOD(reflect, v_reflect), METHOD(project, v_project),
    METHOD(to_local, v_to_local), METHOD(to_world, v_to_world), METHOD(to_local_dir, v_to_local_dir),
    METHOD(to_world_dir, v_to_world_dir),
    CONSTANT(ZERO, zero), CONSTANT(ONE, one), CONSTANT(RIGHT, right), CONSTANT(LEFT, left), CONSTANT(UP, up),
    CONSTANT(DOWN, down), CONSTANT(FORWARD, forward), CONSTANT(BACK, back),
};
static MP_DEFINE_CONST_DICT(vec3_dict, vec3_table);
MP_DEFINE_CONST_OBJ_TYPE(vec3_type, MP_QSTR_Vec3, MP_TYPE_FLAG_EQ_CHECKS_OTHER_TYPE, make_new, vec3_new, print, vec_print,
    unary_op, vec_unary, binary_op, vec3_binary, attr, vec3_attr, subscr, vec_subscr, iter, vec_getiter,
    buffer, vec_buffer, locals_dict, &vec3_dict);

// ---- Quat

static mp_obj_t quat_binary(mp_binary_op_t op, mp_obj_t lhs, mp_obj_t rhs) {
    const float *a = ((vec_t *)MP_OBJ_TO_PTR(lhs))->v;
    if (op == MP_BINARY_OP_EQUAL) {
        return mp_obj_new_bool(mp_obj_is_type(rhs, &quat_type) && same(a, ((vec_t *)MP_OBJ_TO_PTR(rhs))->v, 4));
    }
    if (op != MP_BINARY_OP_MULTIPLY && op != MP_BINARY_OP_INPLACE_MULTIPLY) return MP_OBJ_NULL;
    if (mp_obj_is_type(rhs, &quat_type)) return engine(50, a, NUMBERS(rhs, 4), 0, &quat_type);
    if (mp_obj_is_type(rhs, &vec3_type)) return engine(51, a, NUMBERS(rhs, 3), 0, &vec3_type);
    return MP_OBJ_NULL;
}
static void quat_attr(mp_obj_t self, qstr attr, mp_obj_t *dest) {
    if (!letters(self, attr, dest, 4) && dest[0] == MP_OBJ_NULL) dest[1] = MP_OBJ_SENTINEL;
}
// f(a, b, up=Vec3.UP)
static const float *arg_up(size_t n_args, const mp_obj_t *args, size_t at, mp_map_t *kw, float *room) {
    mp_obj_t o = n_args > at ? args[at] : mp_const_none;
    mp_map_elem_t *e = mp_map_lookup(kw, MP_OBJ_NEW_QSTR(MP_QSTR_up), MP_MAP_LOOKUP);
    if (e) o = e->value;
    return o == mp_const_none ? up.v : numbers(o, 3, room);
}
static mp_obj_t q_from_direction(size_t n_args, const mp_obj_t *args, mp_map_t *kw) {
    float room[3];
    return engine(56, NUMBERS(args[0], 3), arg_up(n_args, args, 1, kw, room), 0, &quat_type);
}
static MP_DEFINE_CONST_FUN_OBJ_KW(q_from_direction_obj, 1, q_from_direction);
F2S(q_from_axis_angle, 52, &quat_type, 3)
F1(q_from_euler, 53, &quat_type, 3)
F2(q_from_two_vectors, 54, &quat_type, 3, 3)
F1(q_from_matrix, 55, &quat_type, 16)
F1(q_conjugate, 57, &quat_type, 4)
F1(q_inverse, 58, &quat_type, 4)
F1(q_normalize, 59, &quat_type, 4)
F1(q_length, 60, NULL, 4)
F2(q_dot, 61, NULL, 4, 4)
F2(q_angle, 62, NULL, 4, 4)
F1(q_to_matrix, 63, &mat4_type, 4)
F1(q_to_euler, 64, &vec3_type, 4)
F3S(q_slerp, 66, &quat_type, 4, 4)
static mp_obj_t q_length_squared(mp_obj_t a) {
    const float *v = NUMBERS(a, 4);
    return mp_obj_new_float(dot3(v, v) + v[3] * v[3]);
}
static MP_DEFINE_CONST_FUN_OBJ_1(q_length_squared_obj, q_length_squared);
static mp_obj_t q_to_axis_angle(mp_obj_t a) {
    float out[16];
    pyxel_c_cube_math(65, NUMBERS(a, 4), NULL, 0, out);
    mp_obj_t t[2] = { vec3(out[0], out[1], out[2]), mp_obj_new_float(out[3]) };
    return mp_obj_new_tuple(2, t);
}
static MP_DEFINE_CONST_FUN_OBJ_1(q_to_axis_angle_obj, q_to_axis_angle);
#define MAKE_STATIC(fn) static MP_DEFINE_CONST_STATICMETHOD_OBJ(fn##_static, MP_ROM_PTR(&fn##_obj));
MAKE_STATIC(q_from_axis_angle)
MAKE_STATIC(q_from_euler)
MAKE_STATIC(q_from_two_vectors)
MAKE_STATIC(q_from_matrix)
MAKE_STATIC(q_from_direction)

static const mp_rom_map_elem_t quat_table[] = {
    STATIC(from_axis_angle, q_from_axis_angle), STATIC(from_euler, q_from_euler),
    STATIC(from_two_vectors, q_from_two_vectors), STATIC(from_matrix, q_from_matrix),
    STATIC(from_direction, q_from_direction),
    METHOD(conjugate, q_conjugate), METHOD(inverse, q_inverse), METHOD(normalize, q_normalize), METHOD(length, q_length),
    METHOD(length_squared, q_length_squared), METHOD(dot, q_dot), METHOD(angle_to, q_angle),
    METHOD(to_matrix, q_to_matrix), METHOD(to_euler, q_to_euler), METHOD(to_axis_angle, q_to_axis_angle),
    METHOD(slerp, q_slerp), CONSTANT(IDENTITY, no_turn),
};
static MP_DEFINE_CONST_DICT(quat_dict, quat_table);
MP_DEFINE_CONST_OBJ_TYPE(quat_type, MP_QSTR_Quat, MP_TYPE_FLAG_EQ_CHECKS_OTHER_TYPE, make_new, vec3_new, print, vec_print,
    unary_op, vec_unary, binary_op, quat_binary, attr, quat_attr, subscr, vec_subscr, iter, vec_getiter,
    buffer, vec_buffer, locals_dict, &quat_dict);

// ---- Mat4

static mp_obj_t mat4_new(const mp_obj_type_t *type, size_t n_args, size_t n_kw, const mp_obj_t *args) {
    mp_arg_check_num(n_args, n_kw, 0, 1, false);
    return port_new_mat4(n_args ? NUMBERS(args[0], 16) : identity.v);
}

static mp_obj_t mat4_binary(mp_binary_op_t op, mp_obj_t lhs, mp_obj_t rhs) {
    const float *a = ((vec_t *)MP_OBJ_TO_PTR(lhs))->v;
    bool mat = mp_obj_is_type(rhs, &mat4_type);
    const float *b = mp_obj_is_obj(rhs) ? ((vec_t *)MP_OBJ_TO_PTR(rhs))->v : NULL;
    if (op == MP_BINARY_OP_EQUAL) return mp_obj_new_bool(mat && same(a, b, 16));
    if (op != MP_BINARY_OP_MULTIPLY && op != MP_BINARY_OP_INPLACE_MULTIPLY) return MP_OBJ_NULL;
    if (mat) {
        vec_t *o = new_vec(&mat4_type);
        for (int r = 0; r < 16; r += 4) {
            float x = a[r], y = a[r + 1], z = a[r + 2], w = a[r + 3];
            for (int c = 0; c < 4; c++) o->v[r + c] = x * b[c] + y * b[4 + c] + z * b[8 + c] + w * b[12 + c];
        }
        return MP_OBJ_FROM_PTR(o);
    }
    if (mp_obj_is_type(rhs, &vec3_type)) {
        return vec3(a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3], a[4] * b[0] + a[5] * b[1] + a[6] * b[2] + a[7],
                    a[8] * b[0] + a[9] * b[1] + a[10] * b[2] + a[11]);
    }
    return MP_OBJ_NULL;
}
static void mat4_attr(mp_obj_t self, qstr attr, mp_obj_t *dest) {
    if (dest[0] != MP_OBJ_NULL) return;
    const float *m = ((vec_t *)MP_OBJ_TO_PTR(self))->v;
    if (attr == MP_QSTR_pos) dest[0] = vec3(m[3], m[7], m[11]);
    else if (attr == MP_QSTR_rot) dest[0] = engine(12, m, NULL, 0, &quat_type);
    else if (attr == MP_QSTR_scale) dest[0] = engine(13, m, NULL, 0, &vec3_type);
    else dest[1] = MP_OBJ_SENTINEL;
}
static mp_obj_t m_look_at(size_t n_args, const mp_obj_t *args, mp_map_t *kw) {
    float v[9], room[3];
    memcpy(v, NUMBERS(args[0], 3), 12);
    memcpy(v + 3, NUMBERS(args[1], 3), 12);
    memcpy(v + 6, arg_up(n_args, args, 2, kw, room), 12);
    return engine(8, v, NULL, 0, &mat4_type);
}
static MP_DEFINE_CONST_FUN_OBJ_KW(m_look_at_obj, 2, m_look_at);
static mp_obj_t m_compose(mp_obj_t pos, mp_obj_t rot, mp_obj_t scale) {
    float v[10];
    memcpy(v, NUMBERS(pos, 3), 12);
    memcpy(v + 3, NUMBERS(rot, 4), 16);
    memcpy(v + 7, NUMBERS(scale, 3), 12);
    return engine(7, v, NULL, 0, &mat4_type);
}
static MP_DEFINE_CONST_FUN_OBJ_3(m_compose_obj, m_compose);
static mp_obj_t m_from_translation(mp_obj_t pos) {
    const float *p = NUMBERS(pos, 3);
    float m[16] = { 1, 0, 0, p[0], 0, 1, 0, p[1], 0, 0, 1, p[2], 0, 0, 0, 1 };
    return port_new_mat4(m);
}
static MP_DEFINE_CONST_FUN_OBJ_1(m_from_translation_obj, m_from_translation);
F1(m_from_euler, 4, &mat4_type, 3)
F2S(m_from_axis_angle, 5, &mat4_type, 3)
F1(m_from_quat, 6, &mat4_type, 4)
F1(m_from_scale, 25, &mat4_type, 3)
F1(m_inverse, 9, &mat4_type, 16)
F1(m_transpose, 10, &mat4_type, 16)
F1(m_determinant, 11, NULL, 16)
F2(m_translate, 14, &mat4_type, 16, 3)
F3S(m_rotate, 15, &mat4_type, 16, 3)
F2S(m_rotate_x, 16, &mat4_type, 16)
F2S(m_rotate_y, 17, &mat4_type, 16)
F2S(m_rotate_z, 18, &mat4_type, 16)
F2(m_scale_by, 19, &mat4_type, 16, 3)
F2(m_to_local, 20, &mat4_type, 16, 16)
F2(m_to_world, 21, &mat4_type, 16, 16)
F2(m_to_local_dir, 22, &mat4_type, 16, 16)
F2(m_to_world_dir, 23, &mat4_type, 16, 16)
MAKE_STATIC(m_look_at)
MAKE_STATIC(m_compose)
MAKE_STATIC(m_from_translation)
MAKE_STATIC(m_from_euler)
MAKE_STATIC(m_from_axis_angle)
MAKE_STATIC(m_from_quat)
MAKE_STATIC(m_from_scale)

static const mp_rom_map_elem_t mat4_table[] = {
    STATIC(look_at, m_look_at), STATIC(compose, m_compose), STATIC(from_translation, m_from_translation),
    STATIC(from_euler, m_from_euler), STATIC(from_axis_angle, m_from_axis_angle), STATIC(from_quat, m_from_quat),
    STATIC(from_scale, m_from_scale),
    METHOD(translate, m_translate), METHOD(rotate, m_rotate), METHOD(rotate_x, m_rotate_x), METHOD(rotate_y, m_rotate_y),
    METHOD(rotate_z, m_rotate_z), METHOD(scale_by, m_scale_by), METHOD(inverse, m_inverse),
    METHOD(transpose, m_transpose), METHOD(determinant, m_determinant), METHOD(to_local, m_to_local),
    METHOD(to_world, m_to_world), METHOD(to_local_dir, m_to_local_dir), METHOD(to_world_dir, m_to_world_dir),
    CONSTANT(IDENTITY, identity),
};
static MP_DEFINE_CONST_DICT(mat4_dict, mat4_table);
MP_DEFINE_CONST_OBJ_TYPE(mat4_type, MP_QSTR_Mat4, MP_TYPE_FLAG_EQ_CHECKS_OTHER_TYPE, make_new, mat4_new, print, vec_print,
    unary_op, vec_unary, binary_op, mat4_binary, attr, mat4_attr, subscr, vec_subscr, iter, vec_getiter,
    buffer, vec_buffer, locals_dict, &mat4_dict);

// ---- for cube.py

// poses(parts, matrices, n): a list of (part, Mat4), from the two arrays that
// _pyxelcube.motion_sample has filled.
static mp_obj_t poses(mp_obj_t parts, mp_obj_t matrices, mp_obj_t n_in) {
    mp_buffer_info_t p, m;
    mp_get_buffer_raise(parts, &p, MP_BUFFER_READ);
    mp_get_buffer_raise(matrices, &m, MP_BUFFER_READ);
    size_t n = mp_obj_get_int(n_in);
    mp_obj_t list = mp_obj_new_list(n, NULL);
    mp_obj_list_t *l = MP_OBJ_TO_PTR(list);
    for (size_t i = 0; i < n; i++) l->items[i] = mp_const_none;
    for (size_t i = 0; i < n && (i + 1) * 4 <= p.len && (i + 1) * 64 <= m.len; i++) {
        mp_obj_t t[2] = { mp_obj_new_int(((int32_t *)p.buf)[i]), port_new_mat4((float *)m.buf + 16 * i) };
        l->items[i] = mp_obj_new_tuple(2, t);
    }
    return list;
}
static MP_DEFINE_CONST_FUN_OBJ_3(poses_obj, poses);

static const mp_rom_map_elem_t vec_globals_table[] = {
    { MP_ROM_QSTR(MP_QSTR___name__), MP_ROM_QSTR(MP_QSTR__pyxelvec) },
    { MP_ROM_QSTR(MP_QSTR_Vec3), MP_ROM_PTR(&vec3_type) },
    { MP_ROM_QSTR(MP_QSTR_Quat), MP_ROM_PTR(&quat_type) },
    { MP_ROM_QSTR(MP_QSTR_Mat4), MP_ROM_PTR(&mat4_type) },
    { MP_ROM_QSTR(MP_QSTR_poses), MP_ROM_PTR(&poses_obj) },
};
static MP_DEFINE_CONST_DICT(vec_globals, vec_globals_table);
const mp_obj_module_t vec_module = { .base = { &mp_type_module }, .globals = (mp_obj_dict_t *)&vec_globals };
MP_REGISTER_MODULE(MP_QSTR__pyxelvec, vec_module);
