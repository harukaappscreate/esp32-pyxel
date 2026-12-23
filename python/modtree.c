// `_pyxeltree`: the loops of pyxel/cube.py over all nodes of a tree, for every
// picture. A model has about 50 nodes, and in Python each of them costs more
// than drawing its polygons. (build.mk puts this behind modcube.c, whose
// functions it uses.)
//
// Copyright (c) 2026 haruka_apps. MIT License.
#include <stdlib.h>
#include "py/objtype.h"
#include "py/objarray.h"

void pyxel_c_cube_outline(int32_t col);  // cube.rs

// n.name. (An instance's own values first, without the search in its classes.)
static mp_obj_t tree_get(mp_obj_t n, qstr name) {
    if (mp_obj_is_obj(n) && mp_obj_is_instance_type(mp_obj_get_type(n))) {
        mp_map_elem_t *e = mp_map_lookup(&((mp_obj_instance_t *)MP_OBJ_TO_PTR(n))->members,
                                         MP_OBJ_NEW_QSTR(name), MP_MAP_LOOKUP);
        if (e) return e->value;
    }
    return mp_load_attr(n, name);
}
static mp_obj_t tree_call(mp_obj_t n, qstr name) {
    mp_obj_t m[2];
    mp_load_method(n, name, m);
    return mp_call_method_n_kw(0, 0, m);
}

// All nodes from this one down, each before its children.
static void tree_walk(mp_obj_t n, mp_obj_t list) {
    mp_cstack_check();
    mp_obj_list_append(list, n);
    size_t len;
    mp_obj_t *child;
    mp_obj_get_array(tree_get(n, MP_QSTR__children), &len, &child);
    for (size_t i = 0; i < len; i++) tree_walk(child[i], list);
}
static mp_obj_t t_walk(mp_obj_t n) {
    mp_obj_t list = mp_obj_new_list(0, NULL);
    tree_walk(n, list);
    return list;
}
static MP_DEFINE_CONST_FUN_OBJ_1(t_walk_obj, t_walk);

// own(nodes, Node): those of them that belong to a class of the game.
static mp_obj_t t_own(mp_obj_t all, mp_obj_t node_class) {
    mp_obj_t own = mp_obj_new_list(0, NULL);
    size_t len;
    mp_obj_t *item;
    mp_obj_get_array(all, &len, &item);
    for (size_t i = 0; i < len; i++) {
        if (MP_OBJ_FROM_PTR(mp_obj_get_type(item[i])) != node_class) mp_obj_list_append(own, item[i]);
    }
    return own;
}
static MP_DEFINE_CONST_FUN_OBJ_2(t_own_obj, t_own);

// players(nodes): those that play a motion.
static mp_obj_t t_players(mp_obj_t all) {
    mp_obj_t list = mp_obj_new_list(0, NULL);
    size_t len;
    mp_obj_t *n;
    mp_obj_get_array(all, &len, &n);
    for (size_t i = 0; i < len; i++) {
        mp_map_elem_t *e = mp_map_lookup(&((mp_obj_instance_t *)MP_OBJ_TO_PTR(n[i]))->members,
                                         MP_OBJ_NEW_QSTR(MP_QSTR__player), MP_MAP_LOOKUP);
        if (e && e->value != mp_const_none) mp_obj_list_append(list, n[i]);
    }
    return list;
}
static MP_DEFINE_CONST_FUN_OBJ_1(t_players_obj, t_players);

mp_obj_t port_new_mat4(const float *m);  // modvec.c

// The nodes above the one being drawn, and what they hand down.
#define DEPTH 32
struct above {
    mp_obj_t node;
    bool drawn;          // these three only while `now` is the current value
    float opacity;
    int32_t shading, outline;
    uint32_t now;
    bool has_world;
    float world[16];
};

// What the whole chain above says, the slow way.
static void tree_state(mp_obj_t n, mp_obj_t root, struct above *a) {
    bool below_root = false, visible = true;
    a->opacity = 1.0f;
    a->shading = a->outline = -1;
    bool shaded = false, lined = false;
    for (mp_obj_t q = n; q != mp_const_none; q = tree_get(q, MP_QSTR__parent)) {
        if (q == root) below_root = true;
        if (!mp_obj_is_true(tree_get(q, MP_QSTR_visible))) visible = false;
        a->opacity *= (float)mp_obj_get_float(tree_get(q, MP_QSTR__opacity));
        mp_obj_t s = tree_get(q, MP_QSTR_shading);
        if (!shaded && s != mp_const_none) {
            shaded = true;
            a->shading = mp_obj_get_int(tree_get(s, MP_QSTR__h));
        }
        s = tree_get(q, MP_QSTR_outline);
        if (!lined && s != mp_const_none) {
            lined = true;
            a->outline = mp_obj_get_int(s);
        }
    }
    a->drawn = below_root && visible;
}

static void tree_draw_part(const float *world, mp_obj_t part) {
    size_t len;
    mp_obj_t *d;  // primitive, colour or image, colkey
    mp_obj_get_array(part, &len, &d);
    int32_t col = 7, img = -1;
    if (mp_obj_is_int(d[1])) col = mp_obj_get_int(d[1]);
    else img = img_arg(d[1]);
    if (!pyxel_c_cube_draw_prim(world, mp_obj_get_int(tree_get(d[0], MP_QSTR__h)), col, img, opt_int(d[2]))) {
        raise_last("invalid primitive");
    }
}

// draw(root, Node, IDENTITY, all nodes): between begin() and end().
static mp_obj_t t_draw(size_t n_args, const mp_obj_t *args) {
    mp_obj_t root = args[0], node_class = args[1], identity = args[2];
    static struct above *stack;
    if (!stack) stack = malloc(sizeof(struct above) * DEPTH);
    if (!stack) mp_raise_type(&mp_type_MemoryError);
    size_t depth = 0, len;
    uint32_t now = 0;
    mp_obj_t *node;
    mp_obj_get_array(args[3], &len, &node);
    for (size_t i = 0; i < len; i++) {
        mp_obj_t n = node[i], parent = tree_get(n, MP_QSTR__parent);
        while (depth && stack[depth - 1].node != parent) depth--;
        struct above *up = depth ? &stack[depth - 1] : NULL;
        struct above state, *a = &state;
        a->node = n;
        a->now = now;
        a->has_world = false;
        if (up && up->now == now && n != root) {
            a->drawn = up->drawn && mp_obj_is_true(tree_get(n, MP_QSTR_visible));
            a->opacity = up->opacity * (float)mp_obj_get_float(tree_get(n, MP_QSTR__opacity));
            mp_obj_t s = tree_get(n, MP_QSTR_shading);
            a->shading = s == mp_const_none ? up->shading : mp_obj_get_int(tree_get(s, MP_QSTR__h));
            s = tree_get(n, MP_QSTR_outline);
            a->outline = s == mp_const_none ? up->outline : mp_obj_get_int(s);
        } else {
            tree_state(n, root, a);
        }
        mp_obj_t part = tree_get(n, MP_QSTR__dp);
        bool own = MP_OBJ_FROM_PTR(mp_obj_get_type(n)) != node_class;
        if (a->drawn) {
            mp_obj_t t = tree_get(n, MP_QSTR_transform);
            if (n == root || !up || !up->has_world) {
                get_mat(tree_call(n, MP_QSTR__world), a->world);
            } else if (t == identity) {
                memcpy(a->world, up->world, sizeof a->world);
            } else {
                float m[16];
                get_mat(t, m);
                pyxel_c_cube_math(1, up->world, m, 0, a->world);
            }
            a->has_world = true;
            if (own || part != mp_const_none) {
                pyxel_c_cube_node(a->opacity, a->shading);
                pyxel_c_cube_outline(a->outline);
            }
            if (own) {
                // For _w() in cube.py.
                mp_store_attr(n, MP_QSTR__wm, port_new_mat4(a->world));
                mp_store_attr(n, MP_QSTR__wt, t);
                tree_call(n, MP_QSTR_on_draw);
                now++;  // it may have changed anything
                part = tree_get(n, MP_QSTR__dp);
                if (part != mp_const_none) {
                    float m[16];
                    get_mat(tree_call(n, MP_QSTR__w), m);
                    tree_draw_part(m, part);
                }
                mp_store_attr(n, MP_QSTR__wm, mp_const_none);
            } else if (part != mp_const_none) {
                tree_draw_part(a->world, part);
            }
        }
        if (depth < DEPTH) stack[depth++] = state;
    }
    return mp_const_none;
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(t_draw_obj, 4, 4, t_draw);

// A drawing method of Node: cmd(op, matrix, count, method). It does what
// `method` does, without running any Python: self, a Mat4 if `matrix`, then
// `count` values, then the colour. With other arguments `method` is called.
typedef struct {
    mp_obj_base_t base;
    uint8_t op, matrix, count;
    mp_obj_t method;
} cmd_t;

static mp_obj_t cmd_call(mp_obj_t self, size_t n_args, size_t n_kw, const mp_obj_t *args) {
    cmd_t *c = MP_OBJ_TO_PTR(self);
    if (n_kw || n_args != 2u + c->matrix + c->count || !mp_obj_is_int(args[n_args - 1])) {
        return mp_call_function_n_kw(c->method, n_args, n_kw, args);
    }
    float m[16], p[MAXF];
    mp_obj_t world = tree_get(args[0], MP_QSTR__wm);
    if (world == mp_const_none || tree_get(args[0], MP_QSTR__wt) != tree_get(args[0], MP_QSTR_transform)) {
        world = tree_call(args[0], MP_QSTR__world);
    }
    get_mat(world, m);
    if (c->matrix) {
        float own[16], all[16];
        get_mat(args[1], own);
        pyxel_c_cube_math(1, m, own, 0, all);
        memcpy(m, all, sizeof m);
    }
    size_t n = 0;
    for (size_t i = 1 + c->matrix; i < n_args - 1; i++) n = flatten(args[i], p, n, MAXF);
    if (!pyxel_c_cube_cmd(c->op, m, p, n, mp_obj_get_int(args[n_args - 1]), -1, -1, "")) {
        mp_raise_ValueError(MP_ERROR_TEXT("invalid cube draw arguments"));
    }
    return mp_const_none;
}
static MP_DEFINE_CONST_OBJ_TYPE(cmd_type, MP_QSTR_function, MP_TYPE_FLAG_BINDS_SELF, call, cmd_call);

static mp_obj_t t_cmd(size_t n, const mp_obj_t *a) {
    cmd_t *c = mp_obj_malloc(cmd_t, &cmd_type);
    c->op = mp_obj_get_int(a[0]);
    c->matrix = mp_obj_is_true(a[1]);
    c->count = mp_obj_get_int(a[2]);
    c->method = a[3];
    return MP_OBJ_FROM_PTR(c);
}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(t_cmd_obj, 4, 4, t_cmd);

static const mp_rom_map_elem_t tree_table[] = {
    { MP_ROM_QSTR(MP_QSTR_cmd), MP_ROM_PTR(&t_cmd_obj) },
    { MP_ROM_QSTR(MP_QSTR___name__), MP_ROM_QSTR(MP_QSTR__pyxeltree) },
    { MP_ROM_QSTR(MP_QSTR_walk), MP_ROM_PTR(&t_walk_obj) },
    { MP_ROM_QSTR(MP_QSTR_own), MP_ROM_PTR(&t_own_obj) },
    { MP_ROM_QSTR(MP_QSTR_players), MP_ROM_PTR(&t_players_obj) },
    { MP_ROM_QSTR(MP_QSTR_draw), MP_ROM_PTR(&t_draw_obj) },
};
static MP_DEFINE_CONST_DICT(tree_globals, tree_table);
const mp_obj_module_t tree_module = { .base = { &mp_type_module }, .globals = (mp_obj_dict_t *)&tree_globals };
MP_REGISTER_MODULE(MP_QSTR__pyxeltree, tree_module);
