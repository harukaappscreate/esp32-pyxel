// `_pyxelphys`: Node.update()'s physics, raycast() and overlap_...() of
// pyxel/cube.py. The nodes with a collider are given to the engine (phys.rs),
// and what it says is written back.
// Copyright (c) 2026 haruka_apps. MIT License.
#include <math.h>
#include <stdlib.h>
#include <string.h>
#include "py/objlist.h"
#include "py/objtype.h"
#include "py/runtime.h"

const char *pyxel_c_last_error(void);
int32_t pyxel_c_phys_new(void);
void pyxel_c_phys_begin(int32_t h);
void pyxel_c_phys_body(int32_t top, int32_t h, uint32_t index, int32_t above, const float *between, const float *local,
                       const float *v, uint32_t flags, int32_t mesh);
uint32_t pyxel_c_phys_step(int32_t top);
void pyxel_c_phys_read(int32_t h, float *m, float *v);
void pyxel_c_phys_contact(uint32_t i, uint32_t *a, uint32_t *b, float *out);
int32_t pyxel_c_phys_find(int32_t top, uint32_t what, const float *a, bool triggers);
uint32_t pyxel_c_phys_found(uint32_t i, float *out);
int32_t pyxel_c_phys_mesh(const int32_t *prims, const int32_t *parents, const float *m, uint32_t n);

const float *port_numbers(mp_obj_t o, size_t n, float *room);  // modvec.c
mp_obj_t port_new_mat4(const float *m);
mp_obj_t port_new_vec3(const float *v);

// ---- Contact and RaycastHit

typedef struct {
    mp_obj_base_t base;
    mp_obj_t node;
    float v[13];
} rec_t;
extern const mp_obj_type_t contact_type, hit_type;

static void rec_attr(mp_obj_t self, qstr attr, mp_obj_t *dest) {
    if (dest[0] != MP_OBJ_NULL) return;
    rec_t *r = MP_OBJ_TO_PTR(self);
    bool contact = r->base.type == &contact_type;
    if (attr == MP_QSTR_point) dest[0] = port_new_vec3(r->v);
    else if (attr == MP_QSTR_normal) dest[0] = port_new_vec3(r->v + 3);
    else if (attr == (contact ? MP_QSTR_depth : MP_QSTR_distance)) dest[0] = mp_obj_new_float(r->v[6]);
    else if (contact && attr == MP_QSTR_delta_velocity) dest[0] = port_new_vec3(r->v + 7);
    else if (contact && attr == MP_QSTR_delta_angular_velocity) dest[0] = port_new_vec3(r->v + 10);
    else if (!contact && attr == MP_QSTR_node) dest[0] = r->node;
}
MP_DEFINE_CONST_OBJ_TYPE(contact_type, MP_QSTR_Contact, MP_TYPE_FLAG_NONE, attr, rec_attr);
MP_DEFINE_CONST_OBJ_TYPE(hit_type, MP_QSTR_RaycastHit, MP_TYPE_FLAG_NONE, attr, rec_attr);

static mp_obj_t record(const mp_obj_type_t *type, mp_obj_t node, const float *v) {
    rec_t *r = mp_obj_malloc(rec_t, type);
    r->node = node;
    memcpy(r->v, v, sizeof(r->v));
    return MP_OBJ_FROM_PTR(r);
}

// ---- The nodes with a collider

static mp_obj_t get(mp_obj_t n, qstr name) {
    if (mp_obj_is_obj(n) && mp_obj_is_instance_type(mp_obj_get_type(n))) {
        mp_map_elem_t *e = mp_map_lookup(&((mp_obj_instance_t *)MP_OBJ_TO_PTR(n))->members, MP_OBJ_NEW_QSTR(name), MP_MAP_LOOKUP);
        if (e) return e->value;
    }
    return mp_load_attr(n, name);
}
static float number(mp_obj_t n, qstr name) { return mp_obj_get_float(get(n, name)); }
static void vec(mp_obj_t n, qstr name, float *out) {
    float room[3];
    memcpy(out, port_numbers(get(n, name), 3, room), 3 * sizeof(float));
}
static void mul(const float *a, const float *b, float *out) {
    for (int r = 0; r < 4; r++) {
        for (int c = 0; c < 4; c++) {
            out[r * 4 + c] = a[r * 4] * b[c] + a[r * 4 + 1] * b[c + 4] + a[r * 4 + 2] * b[c + 8] + a[r * 4 + 3] * b[c + 12];
        }
    }
}

struct scene {
    int32_t top;
    mp_obj_t nodes;  // a list: the callbacks may take nodes out of the tree
    mp_obj_t tags;   // only nodes with one of these can be found, or None
    mp_obj_t mesh_handle;
};

static bool wanted(struct scene *s, mp_obj_t node) {
    if (s->tags == mp_const_none) return true;
    return mp_obj_is_true(mp_binary_op(MP_BINARY_OP_AND, get(node, MP_QSTR_tags), s->tags));
}

static const float identity[16] = { 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1 };

// ways(root): the nodes with a collider and those above them, each before its
// children, and behind each one how far below the root it is.
#define DEEP 64
static void way(mp_obj_t node, size_t depth, mp_obj_t list) {
    mp_cstack_check();
    if (depth >= DEEP) return;
    mp_obj_list_t *l = MP_OBJ_TO_PTR(list);
    size_t before = l->len, n;
    mp_obj_list_append(list, node);
    mp_obj_list_append(list, MP_OBJ_NEW_SMALL_INT(depth));
    mp_obj_t *child;
    mp_obj_get_array(get(node, MP_QSTR__children), &n, &child);
    for (size_t i = 0; i < n; i++) way(child[i], depth + 1, list);
    if (l->len == before + 2 && get(node, MP_QSTR__collider) == mp_const_none) mp_obj_list_set_len(list, before);
}
static mp_obj_t p_ways(mp_obj_t root) {
    mp_obj_t list = mp_obj_new_list(0, NULL);
    way(root, 0, list);
    return list;
}
static MP_DEFINE_CONST_FUN_OBJ_1(p_ways_obj, p_ways);

// What a node hands down: the engine's number of the next collider above (or
// -1), and the transforms since then (if there are any).
struct above {
    int32_t body;
    bool moved;
    float between[16];
};

static void collect(struct scene *s, mp_obj_t node, const struct above *up, struct above *down) {
    float room[16];
    const float *local = port_numbers(get(node, MP_QSTR_transform), 16, room), *between = up->moved ? up->between : NULL;
    mp_obj_t c = get(node, MP_QSTR__collider);
    if (c != mp_const_none) {
        float v[19];
        vec(c, MP_QSTR_size, v);
        vec(c, MP_QSTR_velocity, v + 3);
        vec(c, MP_QSTR_angular_velocity, v + 6);
        vec(c, MP_QSTR_gravity_direction, v + 9);
        static const uint16_t names[] = { MP_QSTR_radius, MP_QSTR_mass, MP_QSTR_restitution, MP_QSTR_friction, MP_QSTR_gravity,
                                          MP_QSTR_linear_damp, MP_QSTR_angular_damp };
        for (int i = 0; i < 7; i++) v[12 + i] = number(c, names[i]);
        uint32_t flags = (mp_obj_is_true(get(c, MP_QSTR_trigger)) ? 1 : 0) | (mp_obj_is_true(get(c, MP_QSTR_rolls)) ? 2 : 0) |
                         (wanted(s, node) ? 0 : 4);
        mp_obj_t mesh = get(c, MP_QSTR_mesh);
        int32_t m = mesh == mp_const_none ? -1 : mp_obj_get_int(mp_call_function_1(s->mesh_handle, mesh));
        down->body = mp_obj_get_int(get(node, MP_QSTR__ph));
        down->moved = false;
        mp_obj_list_t *l = MP_OBJ_TO_PTR(s->nodes);
        pyxel_c_phys_body(s->top, down->body, l->len, up->body, between, local, v, flags, m);
        mp_obj_list_append(s->nodes, node);
        return;
    }
    down->body = up->body;
    down->moved = true;
    if (!memcmp(local, identity, sizeof(identity))) {
        down->moved = up->moved;
        if (up->moved) memcpy(down->between, up->between, sizeof(identity));
    } else if (up->moved) {
        mul(up->between, local, down->between);
    } else {
        memcpy(down->between, local, sizeof(identity));
    }
}

// The scene of `root` for the engine; false if there is nothing in it.
static bool scene(struct scene *s, mp_obj_t root, mp_obj_t tags, mp_obj_t mesh_handle, mp_obj_t ways) {
    s->tags = tags;
    s->mesh_handle = mesh_handle;
    s->nodes = mp_obj_new_list(0, NULL);
    s->top = mp_obj_get_int(get(root, MP_QSTR__pt));
    pyxel_c_phys_begin(s->top);
    float above[16], sum[16], room[16];
    const float *between = NULL;
    for (mp_obj_t p = get(root, MP_QSTR__parent); p != mp_const_none; p = get(p, MP_QSTR__parent)) {
        if (!mp_obj_is_true(get(p, MP_QSTR_active))) return false;
        const float *t = port_numbers(get(p, MP_QSTR_transform), 16, room);
        if (between) {
            mul(t, between, sum);
            memcpy(above, sum, sizeof(above));
        } else {
            memcpy(above, t, sizeof(above));
        }
        between = above;
    }
    static struct above *stack;
    if (!stack) stack = malloc(sizeof(struct above) * (DEEP + 1));
    if (!stack) mp_raise_type(&mp_type_MemoryError);
    stack[0].body = -1;
    stack[0].moved = between != NULL;
    if (between) memcpy(stack[0].between, between, sizeof(above));
    size_t n, still = DEEP;
    mp_obj_t *way;
    mp_obj_get_array(ways, &n, &way);
    for (size_t i = 0; i < n; i += 2) {
        size_t depth = MP_OBJ_SMALL_INT_VALUE(way[i + 1]);
        if (depth > still) continue;  // below one that is not active
        bool active = mp_obj_is_true(get(way[i], MP_QSTR_active));
        still = active ? DEEP : depth;
        if (active) collect(s, way[i], &stack[depth], &stack[depth + 1]);
    }
    return ((mp_obj_list_t *)MP_OBJ_TO_PTR(s->nodes))->len != 0;
}

static bool hears(mp_obj_t node, mp_obj_t usual) {
    mp_obj_t type = MP_OBJ_FROM_PTR(mp_obj_get_type(node));
    return mp_load_attr(type, MP_QSTR_on_collide) != usual;
}
static void tell(mp_obj_t node, mp_obj_t other, mp_obj_t contact) {
    mp_obj_t m[4];
    mp_load_method(node, MP_QSTR_on_collide, m);
    m[2] = other;
    m[3] = contact;
    mp_call_method_n_kw(2, 0, m);
}

// step(root, mesh_handle, Node.on_collide, ways(root))
static mp_obj_t p_step(size_t n_args, const mp_obj_t *arg) {
    mp_obj_t usual = arg[2];
    struct scene s;
    if (!scene(&s, arg[0], mp_const_none, arg[1], arg[3])) return mp_const_none;
    uint32_t n = pyxel_c_phys_step(s.top);
    mp_obj_list_t *l = MP_OBJ_TO_PTR(s.nodes);
    for (size_t i = 0; i < l->len; i++) {
        mp_obj_t node = l->items[i], c = get(node, MP_QSTR__collider);
        float m[16], v[6], old[16];
        pyxel_c_phys_read(mp_obj_get_int(get(node, MP_QSTR__ph)), m, v);
        if (memcmp(port_numbers(get(node, MP_QSTR_transform), 16, old), m, sizeof(m))) {
            mp_store_attr(node, MP_QSTR_transform, port_new_mat4(m));
        }
        if (memcmp(port_numbers(get(c, MP_QSTR_velocity), 3, old), v, 12)) mp_store_attr(c, MP_QSTR_velocity, port_new_vec3(v));
        if (memcmp(port_numbers(get(c, MP_QSTR_angular_velocity), 3, old), v + 3, 12)) {
            mp_store_attr(c, MP_QSTR_angular_velocity, port_new_vec3(v + 3));
        }
    }
    // All contacts first: a callback may start another search or step.
    mp_obj_t calls = mp_obj_new_list(0, NULL);
    for (uint32_t i = 0; i < n; i++) {
        uint32_t a = UINT32_MAX, b = UINT32_MAX;
        float v[26];
        pyxel_c_phys_contact(i, &a, &b, v);
        if (a >= l->len || b >= l->len) continue;
        for (int k = 0; k < 2; k++) {
            mp_obj_t me = l->items[k ? b : a], other = l->items[k ? a : b];
            if (!hears(me, usual)) continue;
            mp_obj_list_append(calls, me);
            mp_obj_list_append(calls, other);
            mp_obj_list_append(calls, record(&contact_type, mp_const_none, v + 13 * k));
        }
    }
    l = MP_OBJ_TO_PTR(calls);
    for (size_t i = 0; i < l->len; i += 3) tell(l->items[i], l->items[i + 1], l->items[i + 2]);
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(p_step_obj, 4, 4, p_step);

// find(root, mesh_handle, what, hit_triggers, tags, a, b, max_distance, ways(root)): see
// pyxel_c_phys_find. A list: of RaycastHits for 0 and 1, else of nodes.
static mp_obj_t p_find(size_t n_args, const mp_obj_t *arg) {
    uint32_t what = mp_obj_get_int(arg[2]);
    float a[19] = { 0 }, room[16];
    if (what == 3) {
        memcpy(a, port_numbers(arg[5], 16, room), 64);
        memcpy(a + 16, port_numbers(arg[6], 3, room), 12);
    } else {
        memcpy(a, port_numbers(arg[5], 3, room), 12);
        if (what == 2) {
            a[3] = mp_obj_get_float(arg[6]);
        } else {
            memcpy(a + 3, port_numbers(arg[6], 3, room), 12);
            a[6] = arg[7] == mp_const_none ? INFINITY : mp_obj_get_float(arg[7]);
        }
    }
    mp_obj_t found = mp_obj_new_list(0, NULL);
    struct scene s;
    if (!scene(&s, arg[0], arg[4], arg[1], arg[8])) return found;
    int32_t n = pyxel_c_phys_find(s.top, what, a, mp_obj_is_true(arg[3]));
    if (n < 0) mp_raise_msg_varg(&mp_type_ValueError, MP_ERROR_TEXT("%s"), pyxel_c_last_error());
    mp_obj_list_t *l = MP_OBJ_TO_PTR(s.nodes);
    for (int32_t i = 0; i < n; i++) {
        float v[13];
        uint32_t k = pyxel_c_phys_found(i, v);
        if (k < l->len) mp_obj_list_append(found, what < 2 ? record(&hit_type, l->items[k], v) : l->items[k]);
    }
    return found;
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(p_find_obj, 9, 9, p_find);

static mp_obj_t p_new(void) { return mp_obj_new_int(pyxel_c_phys_new()); }
static MP_DEFINE_CONST_FUN_OBJ_0(p_new_obj, p_new);

// mesh([primitive handle], [parent], [Mat4])
static mp_obj_t p_mesh(mp_obj_t prims, mp_obj_t parents, mp_obj_t transforms) {
    size_t n, n2, n3;
    mp_obj_t *p, *q, *t;
    mp_obj_get_array(prims, &n, &p);
    mp_obj_get_array(parents, &n2, &q);
    mp_obj_get_array(transforms, &n3, &t);
    if (n != n2 || n != n3) mp_raise_ValueError(MP_ERROR_TEXT("Mesh parallel arrays length mismatch"));
    int32_t *i32 = m_new(int32_t, 2 * n + 1);
    float *m = m_new(float, 16 * n + 1), room[16];
    for (size_t i = 0; i < n; i++) {
        i32[i] = mp_obj_get_int(p[i]);
        i32[n + i] = mp_obj_get_int(q[i]);
        memcpy(m + 16 * i, port_numbers(t[i], 16, room), 64);
    }
    return mp_obj_new_int(pyxel_c_phys_mesh(i32, i32 + n, m, n));
}
static MP_DEFINE_CONST_FUN_OBJ_3(p_mesh_obj, p_mesh);

static const mp_rom_map_elem_t table[] = {
    { MP_ROM_QSTR(MP_QSTR___name__), MP_ROM_QSTR(MP_QSTR__pyxelphys) },
    { MP_ROM_QSTR(MP_QSTR_Contact), MP_ROM_PTR(&contact_type) },
    { MP_ROM_QSTR(MP_QSTR_RaycastHit), MP_ROM_PTR(&hit_type) },
    { MP_ROM_QSTR(MP_QSTR_new), MP_ROM_PTR(&p_new_obj) },
    { MP_ROM_QSTR(MP_QSTR_mesh), MP_ROM_PTR(&p_mesh_obj) },
    { MP_ROM_QSTR(MP_QSTR_step), MP_ROM_PTR(&p_step_obj) },
    { MP_ROM_QSTR(MP_QSTR_ways), MP_ROM_PTR(&p_ways_obj) },
    { MP_ROM_QSTR(MP_QSTR_find), MP_ROM_PTR(&p_find_obj) },
};
static MP_DEFINE_CONST_DICT(globals, table);
const mp_obj_module_t phys_module = { .base = { &mp_type_module }, .globals = (mp_obj_dict_t *)&globals };
MP_REGISTER_MODULE(MP_QSTR__pyxelphys, phys_module);
