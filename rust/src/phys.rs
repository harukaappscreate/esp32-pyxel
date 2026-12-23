// Collisions and motion of pyxel.cube for Python. The tree of nodes is
// Python's; the engine gets one of its own with the nodes that have a
// collider, again for every use.
// Copyright (c) 2026 haruka_apps. MIT License.

use std::cell::RefCell;
use std::sync::atomic::{AtomicU32, Ordering};

use pyxel::cube::scene::{ContactPair, RaycastHitInfo};
use pyxel::cube::{Collider, Mat4, Mesh, Node, RcCollider, RcContact, RcNode, Scene, Vec3};

use crate::cube::{add_mesh, mesh_of, prim_of};

struct Body {
    node: RcNode,
    between: RcNode, // the transforms between it and the next collider above
    collider: RcCollider,
    index: u32, // in the list of this use
}

thread_local! {
    static BODIES: RefCell<Vec<Option<Body>>> = const { RefCell::new(Vec::new()) };
    static PAIRS: RefCell<Vec<ContactPair>> = const { RefCell::new(Vec::new()) };
    static HITS: RefCell<Vec<(u32, RaycastHitInfo)>> = const { RefCell::new(Vec::new()) };
}

pub(crate) fn reset() {
    PAIRS.with(|p| p.borrow_mut().clear());
    HITS.with(|p| p.borrow_mut().clear());
    BODIES.with(|b| b.borrow_mut().clear());
}

fn with<R>(h: i32, f: impl FnOnce(&mut Body) -> R) -> Option<R> {
    BODIES.with(|b| b.borrow_mut().get_mut(h as usize).and_then(Option::as_mut).map(f))
}

fn vec3(v: &[f32]) -> Vec3 {
    Vec3 { x: v[0], y: v[1], z: v[2] }
}

fn mat(m: *const f32) -> Mat4 {
    let m = unsafe { std::slice::from_raw_parts(m, 16) };
    let mut t = Mat4::identity_value();
    for (i, v) in m.iter().enumerate() {
        t.data[i / 4][i % 4] = *v;
    }
    t
}

fn alone(node: &RcNode) {
    let children = std::mem::take(&mut node.borrow_mut().children);
    for c in children {
        c.borrow_mut().parent = None;
    }
}

/// What the engine needs for a node with a collider, or for the top of a scene.
#[no_mangle]
pub extern "C" fn pyxel_c_phys_new() -> i32 {
    let v = || Vec3::new(0.0, 0.0, 0.0);
    let body = Body {
        node: Node::new(),
        between: Node::new(),
        collider: Collider::new(v(), 0.0, None, false, false, 1.0, 0.0, 0.5, v(), v(), 9.8, v(), 0.1, 0.1),
        index: 0,
    };
    BODIES.with(|b| {
        let mut b = b.borrow_mut();
        let i = b.iter().position(Option::is_none).unwrap_or_else(|| {
            b.push(None);
            b.len() - 1
        });
        b[i] = Some(body);
        i as i32
    })
}

#[no_mangle]
pub extern "C" fn pyxel_c_phys_free(h: i32) {
    let _old = BODIES.with(|b| b.borrow_mut().get_mut(h as usize).and_then(Option::take));
}

/// The scene `h` has no bodies.
#[no_mangle]
pub extern "C" fn pyxel_c_phys_begin(h: i32) {
    with(h, |b| alone(&b.node));
}

/// Body `h` is number `index` of scene `top`, below body `above` (or none: -1).
/// `between`: the transforms between them, or null; `v`: size, velocity,
/// angular_velocity, gravity_direction, radius, mass, restitution, friction,
/// gravity, linear_damp, angular_damp; `flags`: 1 trigger, 2 rolls, 4 not to be
/// found.
#[no_mangle]
pub unsafe extern "C" fn pyxel_c_phys_body(
    top: i32, h: i32, index: u32, above: i32, between: *const f32, local: *const f32, v: *const f32, flags: u32,
    mesh: i32,
) {
    let Some(parent) = with(if above < 0 { top } else { above }, |b| b.node.clone()) else { return };
    let v = unsafe { std::slice::from_raw_parts(v, 19) };
    with(h, |b| {
        b.index = index;
        alone(&b.node);
        alone(&b.between);
        let parent = if between.is_null() {
            parent
        } else {
            b.between.borrow_mut().parent = None;
            b.between.borrow_mut().transform = Mat4::from_rows(mat(between).data);
            Node::add_child(&parent, &b.between);
            b.between.clone()
        };
        {
            let mut n = b.node.borrow_mut();
            n.parent = None;
            n.transform = Mat4::from_rows(mat(local).data);
            n.collider = if flags & 4 == 0 { Some(b.collider.clone()) } else { None };
        }
        Node::add_child(&parent, &b.node);
        let mut c = b.collider.borrow_mut();
        *c.size.borrow_mut() = vec3(v);
        c.velocity = Vec3::new(v[3], v[4], v[5]);
        c.angular_velocity = Vec3::new(v[6], v[7], v[8]);
        *c.gravity_direction.borrow_mut() = vec3(&v[9..]);
        [c.radius, c.mass, c.restitution, c.friction, c.gravity, c.linear_damp, c.angular_damp] =
            v[12..19].try_into().unwrap();
        c.trigger = flags & 1 != 0;
        c.rolls = flags & 2 != 0;
        c.mesh = mesh_of(mesh);
    });
}

/// How long the steps took since the firmware set this to 0.
#[no_mangle]
#[allow(non_upper_case_globals)]
pub static pyxel_phys_us: AtomicU32 = AtomicU32::new(0);

extern "C" {
    fn port_now_us() -> u64;
}

/// One step of time; returns how many contacts there are.
#[no_mangle]
pub extern "C" fn pyxel_c_phys_step(top: i32) -> u32 {
    let start = unsafe { port_now_us() };
    let n = step(top);
    pyxel_phys_us.fetch_add((unsafe { port_now_us() } - start) as u32, Ordering::Relaxed);
    n
}

fn step(top: i32) -> u32 {
    let Some(top) = with(top, |b| b.node.clone()) else { return 0 };
    Scene::integrate_motion(&top, pyxel::frame_seconds());
    let pairs = Scene::detect_contacts(&top);
    let n = pairs.len() as u32;
    PAIRS.with(|p| *p.borrow_mut() = pairs);
    n
}

/// Where a body is now, and its velocities.
#[no_mangle]
pub unsafe extern "C" fn pyxel_c_phys_read(h: i32, m: *mut f32, v: *mut f32) {
    with(h, |b| {
        let t = b.node.borrow().transform.clone();
        let t = t.borrow();
        for i in 0..16 {
            unsafe { *m.add(i) = t.data[i / 4][i % 4] };
        }
        let c = b.collider.borrow();
        let (a, w) = (c.velocity.borrow(), c.angular_velocity.borrow());
        for (i, x) in [a.x, a.y, a.z, w.x, w.y, w.z].into_iter().enumerate() {
            unsafe { *v.add(i) = x };
        }
    });
}

fn index_of(node: &RcNode) -> u32 {
    BODIES.with(|b| {
        b.borrow()
            .iter()
            .flatten()
            .find(|b| std::rc::Rc::ptr_eq(&b.node, node))
            .map_or(u32::MAX, |b| b.index)
    })
}

unsafe fn put(out: *mut f32, all: &[&Vec3], number: f32) {
    // point, normal, a number, then the others
    let mut i = 0;
    for (k, v) in all.iter().enumerate() {
        if k == 2 {
            unsafe { *out.add(i) = number };
            i += 1;
        }
        for x in [v.x, v.y, v.z] {
            unsafe { *out.add(i) = x };
            i += 1;
        }
    }
    if all.len() == 2 {
        unsafe { *out.add(i) = number };
    }
}

/// Contact `i` of the last step: which two bodies, and for each point, normal,
/// depth, delta_velocity, delta_angular_velocity (13 numbers).
#[no_mangle]
pub unsafe extern "C" fn pyxel_c_phys_contact(i: u32, a: *mut u32, b: *mut u32, out: *mut f32) {
    PAIRS.with(|p| {
        let p = p.borrow();
        let Some(p) = p.get(i as usize) else { return };
        let one = |c: &RcContact, out: *mut f32| {
            let c = c.borrow();
            unsafe {
                put(
                    out,
                    &[&c.point.borrow(), &c.normal.borrow(), &c.delta_velocity.borrow(), &c.delta_angular_velocity.borrow()],
                    c.depth,
                );
            }
        };
        one(&p.contact_a, out);
        one(&p.contact_b, unsafe { out.add(13) });
        unsafe {
            *a = index_of(&p.node_a);
            *b = index_of(&p.node_b);
        }
    });
}

/// What is there? `what` 0: raycast, 1: raycast_all (a: origin, direction,
/// max_distance), 2: overlap_sphere (center, radius), 3: overlap_box (matrix,
/// size). Returns how many (-1: an error).
#[no_mangle]
pub unsafe extern "C" fn pyxel_c_phys_find(top: i32, what: u32, a: *const f32, triggers: bool) -> i32 {
    let Some(top) = with(top, |b| b.node.clone()) else { return 0 };
    let v = unsafe { std::slice::from_raw_parts(a, 19) };
    let nodes = |found: Vec<RcNode>| {
        found
            .into_iter()
            .map(|node| RaycastHitInfo { node, point: vec3(&[0.0; 3]), normal: vec3(&[0.0; 3]), distance: 0.0 })
            .collect::<Vec<_>>()
    };
    let found = match what {
        0 => Scene::raycast(&top, vec3(v), vec3(&v[3..]), v[6], triggers, None).into_iter().collect(),
        1 => Scene::raycast_all(&top, vec3(v), vec3(&v[3..]), v[6], triggers, None),
        2 => nodes(Scene::overlap_sphere(&top, vec3(v), v[3], triggers, None)),
        _ => match Scene::overlap_box(&top, &mat(a), vec3(&v[16..]), triggers, None) {
            Ok(found) => nodes(found),
            Err(e) => {
                crate::set_last_error(&e);
                return -1;
            }
        },
    };
    let n = found.len() as i32;
    HITS.with(|h| *h.borrow_mut() = found.into_iter().map(|f| (index_of(&f.node), f)).collect());
    n
}

/// Result `i` of the last search: the body, and point, normal, distance.
#[no_mangle]
pub unsafe extern "C" fn pyxel_c_phys_found(i: u32, out: *mut f32) -> u32 {
    HITS.with(|h| {
        let h = h.borrow();
        let Some((index, hit)) = h.get(i as usize) else { return u32::MAX };
        unsafe { put(out, &[&hit.point, &hit.normal], hit.distance) };
        *index
    })
}

/// A mesh made of primitives, for Collider(mesh=...). `m`: 16 numbers each.
#[no_mangle]
pub unsafe extern "C" fn pyxel_c_phys_mesh(prims: *const i32, parents: *const i32, m: *const f32, n: u32) -> i32 {
    let mesh = Mesh::new();
    {
        let mut to = mesh.borrow_mut();
        for i in 0..n as usize {
            unsafe {
                to.primitives.push(prim_of(*prims.add(i)));
                to.parents.push(*parents.add(i));
                to.transforms.push(Mat4::from_rows(mat(m.add(16 * i)).data));
            }
            to.names.push(String::new());
            to.material_indices.push(None);
        }
    }
    add_mesh(mesh)
}
