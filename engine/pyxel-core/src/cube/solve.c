// The inner loop of Scene::resolve_rigid_velocities (scene.rs) for small
// boards. The contacts come sorted by group: one pile of bodies is finished
// before the next one begins, and its contacts stay in the cache.
// The same calculation as there, without the care for numbers beyond f32.
// Copyright (c) 2026 haruka_apps. MIT License.
#include <math.h>
#include <stddef.h>
#include <stdint.h>

typedef struct { float x, y, z; } v3;
struct contact {  // ContactImpulse
    size_t pair, group, a, b;
    v3 normal, ra, rb;
    float bounce, friction, normal_impulse;
    v3 tangent_impulse, tangent;
    float normal_mass, tangent_mass[3];
};
struct moving {  // Moving
    v3 velocity, spin;
    float inverse_mass;
    float xx, yy, zz, xy, xz, yz;  // the inverse inertia
};

static inline float dot(v3 a, v3 b) { return a.x * b.x + a.y * b.y + a.z * b.z; }
static inline v3 cross(v3 a, v3 b) {
    return (v3){a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x};
}

// An impulse p at the arm r, forwards or backwards
static inline void push(struct moving *b, v3 r, v3 p, float sign) {
    float m = b->inverse_mass * sign;
    if (m == 0) return;
    b->velocity.x += p.x * m;
    b->velocity.y += p.y * m;
    b->velocity.z += p.z * m;
    v3 t = cross(r, p);
    t.x *= sign;
    t.y *= sign;
    t.z *= sign;
    b->spin.x += b->xx * t.x + b->xy * t.y + b->xz * t.z;
    b->spin.y += b->xy * t.x + b->yy * t.y + b->yz * t.z;
    b->spin.z += b->xz * t.x + b->yz * t.y + b->zz * t.z;
}

// The velocity of a's surface at the contact as b sees it
static inline v3 relative(const struct moving *a, const struct moving *b, const struct contact *c) {
    v3 v;
    v.x = a->velocity.x + (a->spin.y * c->ra.z - a->spin.z * c->ra.y) - b->velocity.x - (b->spin.y * c->rb.z - b->spin.z * c->rb.y);
    v.y = a->velocity.y + (a->spin.z * c->ra.x - a->spin.x * c->ra.z) - b->velocity.y - (b->spin.z * c->rb.x - b->spin.x * c->rb.z);
    v.z = a->velocity.z + (a->spin.x * c->ra.y - a->spin.y * c->ra.x) - b->velocity.z - (b->spin.x * c->rb.y - b->spin.y * c->rb.x);
    return v;
}

// One contact; returns about how much its velocity was off.
static inline float solve(struct contact *c, struct moving *a, struct moving *b) {
    v3 v = relative(a, b, c), n = c->normal, p;
    float e = c->bounce - dot(v, n), next = c->normal_impulse + e * c->normal_mass, change = 0;
    if (!(next > 0)) next = 0;
    float d = next - c->normal_impulse;
    if (d != 0) {
        c->normal_impulse = next;
        p = (v3){n.x * d, n.y * d, n.z * d};
        push(a, c->ra, p, 1);
        push(b, c->rb, p, -1);
        v = relative(a, b, c);
        change = fabsf(e);
    }
    v3 s = c->tangent, u = cross(n, s), old = c->tangent_impulse;
    float x = dot(v, s), y = dot(v, u), off = fabsf(x) + fabsf(y);
    float dx = -c->tangent_mass[0] * x - c->tangent_mass[1] * y, dy = -c->tangent_mass[1] * x - c->tangent_mass[2] * y;
    p = (v3){s.x * dx + u.x * dy, s.y * dx + u.y * dy, s.z * dx + u.z * dy};
    v3 t = {old.x + p.x, old.y + p.y, old.z + p.z};
    float limit = c->friction * next, square = dot(t, t);
    if (square > limit * limit) {
        float k = limit > 0 ? limit / sqrtf(square) : 0, before = fabsf(p.x) + fabsf(p.y) + fabsf(p.z);
        t.x *= k;
        t.y *= k;
        t.z *= k;
        p = (v3){t.x - old.x, t.y - old.y, t.z - old.z};
        off = before > 0 ? off * (fabsf(p.x) + fabsf(p.y) + fabsf(p.z)) / before : 0;
    }
    if (p.x != 0 || p.y != 0 || p.z != 0) {
        c->tangent_impulse = t;
        push(a, c->ra, p, 1);
        push(b, c->rb, p, -1);
    }
    return off > change ? off : change;
}

// The n contacts of one group: go on from their impulses of the last picture,
// then at most so many sweeps (0: only that). `room`: 2 * n.
//
// Sweeps alone let a high pile sag for hundreds of rounds. Each round goes in
// about the direction of the ones before; the conjugate gradients of Silcowitz,
// Niebur and Erleben (2010) take a longer step along it.
struct four { float n; v3 t; };
void pyxel_solve_group(struct contact *all, size_t n, struct moving *body, struct four *room, int sweeps, float enough) {
    struct contact *c = all;
    for (size_t i = n; i--; c++) {
        v3 k = c->normal, t = c->tangent_impulse;
        float d = c->normal_impulse;
        t.x += k.x * d;
        t.y += k.y * d;
        t.z += k.z * d;
        push(&body[c->a], c->ra, t, 1);
        push(&body[c->b], c->rb, t, -1);
    }
    struct four *before = room, *way = room + n;
    float last = 0;
    int k = 0;
    while (k < sweeps) {
        for (size_t i = 0; i < n; i++) before[i] = (struct four){all[i].normal_impulse, all[i].tangent_impulse};
        float change = 0;
        c = k & 1 ? all + n - 1 : all;
        for (size_t i = n; i--; c += k & 1 ? -1 : 1) {
            float off = solve(c, &body[c->a], &body[c->b]);
            if (off > change) change = off;
        }
        k++;
        if (change < enough || k == sweeps) break;
        float now = 0;
        for (size_t i = 0; i < n; i++) {
            v3 t = all[i].tangent_impulse;
            struct four *b = &before[i];  // what this sweep has changed
            *b = (struct four){all[i].normal_impulse - b->n, {t.x - b->t.x, t.y - b->t.y, t.z - b->t.z}};
            now += b->n * b->n + dot(b->t, b->t);
        }
        float f = k > 1 && now < last ? now / last : 0;
        last = now;
        for (size_t i = 0; i < n; i++) {
            struct four *w = &way[i], *b = &before[i];
            if (f == 0) {
                *w = *b;
                continue;
            }
            c = &all[i];
            float d = w->n * f;
            v3 t = {w->t.x * f, w->t.y * f, w->t.z * f};
            *w = (struct four){d + b->n, {t.x + b->t.x, t.y + b->t.y, t.z + b->t.z}};
            c->normal_impulse += d;
            c->tangent_impulse.x += t.x;
            c->tangent_impulse.y += t.y;
            c->tangent_impulse.z += t.z;
            t.x += c->normal.x * d;
            t.y += c->normal.y * d;
            t.z += c->normal.z * d;
            push(&body[c->a], c->ra, t, 1);
            push(&body[c->b], c->rb, t, -1);
        }
    }
}
