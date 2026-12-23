// Pyxel Cube (3D) for C, in immediate mode.
//
// Pyxel's Python API drives pyxel.cube through a tree of Node objects whose
// on_draw() methods are Python callbacks (pyxel-binding/src/cube/node.rs).
// The renderer itself is all in pyxel-core (cube::draw / cube::raster), so
// this module does what Node.draw() does -- set up a camera, depth buffer
// and DrawContext -- and lets C issue the same draw calls (box, sphere, ...)
// directly between pyxel_c_cube_begin() and pyxel_c_cube_end().

use std::cell::{Cell, RefCell};
use std::ffi::c_char;

use pyxel::cube::draw::{self, DrawState, BILLBOARD_OFF, BILLBOARD_ON};
use pyxel::cube::{contour::Contour, depth, fast};
use pyxel::cube::raster::{
    camera_clip_row, clear_viewport, matmul, prepare_viewport, projection_matrix, view_matrix,
};
use pyxel::cube::scene::{set_draw_context, take_draw_context, with_draw_context, DrawContext};
use pyxel::cube::{Camera, Mat4, Node, RcCamera, RcShading, Shading, Vec3};

use crate::cstr;

struct CubeState {
    camera: RcCamera,
    shading: Option<RcShading>,
    shaded: bool,
    dither: f32,
}

thread_local! {
    static STATE: RefCell<Option<CubeState>> = const { RefCell::new(None) };
}

fn with_state<R>(f: impl FnOnce(&mut CubeState) -> R) -> R {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        let st = s.get_or_insert_with(|| CubeState {
            camera: Camera::new(),
            shading: None,
            shaded: true,
            dither: 1.0,
        });
        if st.shading.is_none() {
            st.shading = Some(Shading::new(&pyxel::colors()));
        }
        f(st)
    })
}

fn v3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3 { x, y, z }
}

// World matrix: translate * (Rz * Ry * Rx), angles in degrees.
fn world(x: f32, y: f32, z: f32, rx: f32, ry: f32, rz: f32) -> Mat4 {
    let t = *Mat4::from_translation(&v3(x, y, z)).borrow();
    if rx == 0.0 && ry == 0.0 && rz == 0.0 {
        return t;
    }
    let r = *Mat4::from_euler(&v3(rx, ry, rz)).borrow();
    t.mul_mat_value(&r)
}

// Runs a draw call with the active context and the current shading state.
fn draw_with(billboard: i32, f: impl FnOnce(&mut DrawContext, DrawState)) {
    with_state(|st| {
        let shading = st.shading.as_ref().map(|s| s.borrow());
        let shaded = st.shaded;
        let dither = st.dither;
        with_draw_context(|ctx| {
            ctx.shaded = shaded;
            ctx.dither_alpha = dither;
            let state = DrawState {
                shaded,
                dither_alpha: dither,
                depth_test: ctx.depth_test,
                depth_write: ctx.depth_write,
                billboard,
                shading: if shaded { shading.as_deref() } else { None },
            };
            f(ctx, state);
            ctx.dither_alpha = dither;
        });
    });
}

/// Camera at (ex,ey,ez) looking at (tx,ty,tz); fov in degrees (vertical).
#[no_mangle]
pub extern "C" fn pyxel_c_cube_camera(ex: f32, ey: f32, ez: f32, tx: f32, ty: f32, tz: f32, fov: f32) {
    with_state(|st| {
        let m = Mat4::look_at(&v3(ex, ey, ez), &v3(tx, ty, tz), &v3(0.0, 1.0, 0.0));
        let mut cam = st.camera.borrow_mut();
        cam.transform = m;
        if fov > 0.0 {
            cam.fov = fov;
        }
    });
}

/// Direction the light travels (default 0.5, -1, -0.8).
#[no_mangle]
pub extern "C" fn pyxel_c_cube_light(dx: f32, dy: f32, dz: f32) {
    with_state(|st| {
        if let Some(s) = &st.shading {
            *s.borrow().direction.borrow_mut() = v3(dx, dy, dz);
        }
    });
}

/// Rebuild the shading ramps after the palette (pyxel colors) changed.
#[no_mangle]
pub extern "C" fn pyxel_c_cube_rebuild_shading() {
    with_state(|st| {
        if let Some(s) = &st.shading {
            s.borrow_mut().build(&pyxel::colors());
        }
    });
}

#[no_mangle]
pub extern "C" fn pyxel_c_cube_shaded(on: bool) {
    with_state(|st| st.shaded = on);
}

#[no_mangle]
pub extern "C" fn pyxel_c_cube_dither(alpha: f32) {
    with_state(|st| st.dither = alpha.clamp(0.0, 1.0));
}

/// Start a 3D pass into the screen viewport (x, y, w, h). clear_col < 0: no clear.
#[no_mangle]
pub extern "C" fn pyxel_c_cube_begin(x: i32, y: i32, w: i32, h: i32, clear_col: i32) -> bool {
    if with_draw_context(|_| ()).is_some() {
        return false;
    }
    with_state(|st| {
        let cam = st.camera.clone();
        let target = pyxel::screen().clone();
        let (tw, th) = {
            let t = target.borrow();
            (t.width(), t.height())
        };
        let (vx, vy, clip) = prepare_viewport(&target.borrow(), x, y, w, h);
        if clear_col >= 0 {
            clear_viewport(&mut target.borrow_mut(), &clip, clear_col as u8);
        }
        let (depth, vertex_cache, vp, clip_row) = {
            let mut c = cam.borrow_mut();
            c.ensure_depth(tw, th);
            c.clear_depth();
            depth::set_range(c.near, c.far, c.ortho_size.is_some());
            let depth = std::mem::take(&mut c.depth);
            let vc = std::mem::take(&mut c.vertex_scratch);
            let view = view_matrix(&c);
            let proj = projection_matrix(&c, w as f32, h as f32);
            (depth, vc, matmul(&proj, &view), camera_clip_row(&view))
        };
        set_draw_context(DrawContext {
            target,
            frozen_styles: Node::frozen_outlines(),
            vp,
            clip_row,
            vp_x: vx,
            vp_y: vy,
            vp_w: w as f32,
            vp_h: h as f32,
            clip,
            raster_clip: clip,
            camera: cam,
            depth,
            depth_w: tw,
            depth_h: th,
            vertex_cache,
            dither_alpha: 1.0,
            depth_test: true,
            depth_write: true,
            depth_offset: 0.0,
            decal_distance: None,
            shaded: true,
        });
    });
    true
}

/// End the 3D pass (returns the depth buffer to the camera).
#[no_mangle]
pub extern "C" fn pyxel_c_cube_end() {
    if let Some(ctx) = take_draw_context() {
        let mut c = ctx.camera.borrow_mut();
        c.depth = ctx.depth;
        c.vertex_scratch = ctx.vertex_cache;
    }
}

/// Box centered at (x,y,z), size (sx,sy,sz), rotated by Euler angles (degrees).
#[no_mangle]
pub extern "C" fn pyxel_c_cube_box(
    x: f32, y: f32, z: f32, sx: f32, sy: f32, sz: f32, rx: f32, ry: f32, rz: f32, col: i32,
) {
    let m = world(x, y, z, rx, ry, rz);
    draw_with(BILLBOARD_OFF, |ctx, st| draw::box_solid(ctx, &m, &v3(sx, sy, sz), col, None, None, st));
}

#[no_mangle]
pub extern "C" fn pyxel_c_cube_boxb(
    x: f32, y: f32, z: f32, sx: f32, sy: f32, sz: f32, rx: f32, ry: f32, rz: f32, col: i32,
) {
    let m = world(x, y, z, rx, ry, rz);
    draw_with(BILLBOARD_OFF, |ctx, st| draw::boxb(ctx, &m, &v3(sx, sy, sz), col, st));
}

#[no_mangle]
pub extern "C" fn pyxel_c_cube_sphere(x: f32, y: f32, z: f32, r: f32, col: i32) {
    let m = Mat4::identity_value();
    draw_with(BILLBOARD_OFF, |ctx, st| draw::sphere(ctx, &m, &v3(x, y, z), r, col, None, None, st));
}

#[no_mangle]
pub extern "C" fn pyxel_c_cube_sphereb(x: f32, y: f32, z: f32, r: f32, col: i32) {
    let m = Mat4::identity_value();
    draw_with(BILLBOARD_OFF, |ctx, st| draw::sphereb(ctx, &m, &v3(x, y, z), r, col, st));
}

#[no_mangle]
pub extern "C" fn pyxel_c_cube_line(x1: f32, y1: f32, z1: f32, x2: f32, y2: f32, z2: f32, col: i32) {
    let m = Mat4::identity_value();
    draw_with(BILLBOARD_OFF, |ctx, st| draw::line(ctx, &m, &v3(x1, y1, z1), &v3(x2, y2, z2), col, st));
}

#[no_mangle]
pub extern "C" fn pyxel_c_cube_tri(
    x1: f32, y1: f32, z1: f32, x2: f32, y2: f32, z2: f32, x3: f32, y3: f32, z3: f32, col: i32,
) {
    let m = Mat4::identity_value();
    draw_with(BILLBOARD_OFF, |ctx, st| {
        draw::tri(ctx, &m, &v3(x1, y1, z1), &v3(x2, y2, z2), &v3(x3, y3, z3), col, st)
    });
}

/// Flat rectangle w x h (in the local X/Y plane) at (x,y,z), rotated (degrees).
#[no_mangle]
pub extern "C" fn pyxel_c_cube_rect(
    x: f32, y: f32, z: f32, w: f32, h: f32, rx: f32, ry: f32, rz: f32, col: i32,
) {
    let m = world(x, y, z, rx, ry, rz);
    draw_with(BILLBOARD_OFF, |ctx, st| draw::rect(ctx, &m, w, h, col, st));
}

/// Billboard circle (always faces the camera).
#[no_mangle]
pub extern "C" fn pyxel_c_cube_circ(x: f32, y: f32, z: f32, r: f32, col: i32) {
    let m = Mat4::identity_value();
    draw_with(BILLBOARD_ON, |ctx, st| draw::circ(ctx, &m, &v3(x, y, z), r, col, st));
}

/// Billboard text centered at (x,y,z).
#[no_mangle]
pub extern "C" fn pyxel_c_cube_text(x: f32, y: f32, z: f32, s: *const c_char, col: i32) {
    let s = cstr(s);
    let m = Mat4::identity_value();
    draw_with(BILLBOARD_ON, |ctx, st| draw::text(ctx, &m, &v3(x, y, z), s, col, None, st));
}

// ---------------------------------------------------------------------------
// Retained mode: the MicroPython `pyxel.cube` package (Node tree in Python).
//
// Python walks its own Node tree and, for each visible node, calls
// pyxel_c_cube_node() (reset state + node opacity/shading) before on_draw.
// Every draw call then passes the final world matrix (16 floats, row-major
// data[row][col]) so the core renderer in pyxel::cube::draw does the rest,
// exactly like pyxel-binding's Node methods.
// ---------------------------------------------------------------------------

use pyxel::cube::draw::Uvs;
use pyxel::cube::scene::reset_draw_state;
use pyxel::cube::{Primitive, Quat, RcPrimitive};

struct NodeState {
    opacity: f32,
    shading: Option<RcShading>,
}

thread_local! {
    static NODE: RefCell<NodeState> = const { RefCell::new(NodeState { opacity: 1.0, shading: None }) };
    static CONTOUR: RefCell<Contour> = RefCell::new(Contour::default());
    static OUTLINE: Cell<u8> = const { Cell::new(0) };
    static SHADINGS: RefCell<Vec<Option<RcShading>>> = const { RefCell::new(Vec::new()) };
    static PRIMS: RefCell<Vec<Option<RcPrimitive>>> = const { RefCell::new(Vec::new()) };
    static RCAMERA: RefCell<Option<RcCamera>> = const { RefCell::new(None) };
}

/// Drops all cube state (used by pyxel_c_reinit between games).
pub(crate) fn reset() {
    let _ = take_draw_context();
    STATE.with(|s| *s.borrow_mut() = None);
    NODE.with(|n| *n.borrow_mut() = NodeState { opacity: 1.0, shading: None });
    SHADINGS.with(|s| s.borrow_mut().clear());
    PRIMS.with(|s| s.borrow_mut().clear());
    RCAMERA.with(|c| *c.borrow_mut() = None);
    crate::phys::reset();
    MESHES.with(|s| s.borrow_mut().clear());
}

fn add_handle<T>(v: &mut Vec<Option<T>>, item: T) -> i32 {
    if let Some(i) = v.iter().position(Option::is_none) {
        v[i] = Some(item);
        i as i32
    } else {
        v.push(Some(item));
        (v.len() - 1) as i32
    }
}

fn shading_of(h: i32) -> Option<RcShading> {
    if h < 0 {
        return None;
    }
    SHADINGS.with(|s| s.borrow().get(h as usize).cloned().flatten())
}

pub(crate) fn prim_of(h: i32) -> Option<RcPrimitive> {
    if h < 0 {
        return None;
    }
    PRIMS.with(|s| s.borrow().get(h as usize).cloned().flatten())
}

unsafe fn rd(p: *const f32, n: usize) -> &'static [f32] {
    if p.is_null() || n == 0 {
        &[]
    } else {
        std::slice::from_raw_parts(p, n)
    }
}

unsafe fn rd_mat(p: *const f32) -> Mat4 {
    let s = rd(p, 16);
    let mut m = Mat4::identity_value();
    if s.len() == 16 {
        for r in 0..4 {
            for c in 0..4 {
                m.data[r][c] = s[r * 4 + c];
            }
        }
    }
    m
}

fn palette_from(colors: *const u32, n: u32) -> Vec<pyxel::Rgb24> {
    if colors.is_null() || n == 0 {
        return pyxel::colors().clone();
    }
    unsafe { std::slice::from_raw_parts(colors, n as usize) }.to_vec()
}

// ---- Shading ----

#[no_mangle]
pub extern "C" fn pyxel_c_cube_shading_new(colors: *const u32, n: u32) -> i32 {
    fast::forget_colours();
    let s = Shading::new(&palette_from(colors, n));
    SHADINGS.with(|v| add_handle(&mut v.borrow_mut(), s))
}

#[no_mangle]
pub extern "C" fn pyxel_c_cube_shading_free(h: i32) {
    fast::forget_colours();
    if h >= 0 {
        SHADINGS.with(|v| {
            if let Some(slot) = v.borrow_mut().get_mut(h as usize) {
                *slot = None;
            }
        });
    }
}

#[no_mangle]
pub extern "C" fn pyxel_c_cube_shading_build(h: i32, colors: *const u32, n: u32) {
    fast::forget_colours();
    if let Some(s) = shading_of(h) {
        s.borrow_mut().build(&palette_from(colors, n));
    }
}

/// set != 0: write (x,y,z) as the light direction; always returns it in out.
#[no_mangle]
pub extern "C" fn pyxel_c_cube_shading_dir(h: i32, set: bool, x: f32, y: f32, z: f32, out: *mut f32) {
    if let Some(s) = shading_of(h) {
        let s = s.borrow();
        if set {
            *s.direction.borrow_mut() = v3(x, y, z);
        }
        let d = *s.direction.borrow();
        if !out.is_null() {
            unsafe {
                *out = d.x;
                *out.add(1) = d.y;
                *out.add(2) = d.z;
            }
        }
    }
}

/// Get (set=false) or set an entry (col, level) = (a, b). Returns false if out of range.
#[no_mangle]
pub extern "C" fn pyxel_c_cube_shading_entry(
    h: i32, col: i32, level: i32, set: bool, a: *mut i32, b: *mut i32,
) -> bool {
    fast::forget_colours();
    let Some(s) = shading_of(h) else { return false };
    let mut s = s.borrow_mut();
    if col < 0 || level < 0 || col as usize >= s.palette_size() || level as usize >= pyxel::cube::shading::LEVEL_COUNT {
        return false;
    }
    unsafe {
        if set {
            s.set(col as usize, level as usize, (*a, *b));
        } else {
            let (x, y) = s.get(col as usize, level as usize);
            *a = x;
            *b = y;
        }
    }
    true
}

// ---- Primitive ----

#[no_mangle]
pub extern "C" fn pyxel_c_cube_prim_new(
    mode: i32, cull: i32, pos: *const f32, npos: u32, idx: *const i32, nidx: u32,
    nrm: *const f32, nnrm: u32, uvs: *const f32, nuvs: u32,
) -> i32 {
    let p = Primitive::new();
    {
        let mut q = p.borrow_mut();
        q.mode = mode;
        q.cull = cull;
        unsafe {
            q.positions = rd(pos, npos as usize).to_vec();
            q.normals = rd(nrm, nnrm as usize).to_vec();
            q.uvs = rd(uvs, nuvs as usize).to_vec();
            q.indices = if idx.is_null() || nidx == 0 {
                Vec::new()
            } else {
                std::slice::from_raw_parts(idx, nidx as usize).to_vec()
            };
        }
    }
    PRIMS.with(|v| add_handle(&mut v.borrow_mut(), p))
}

/// Built-in shapes: 0 plane(a,b) 1 box(a,b,c) 2 sphere(a) 3 capsule(a=height,b=radius).
#[no_mangle]
pub extern "C" fn pyxel_c_cube_prim_factory(kind: i32, a: f32, b: f32, c: f32) -> i32 {
    let p = match kind {
        0 => Primitive::plane(a, b),
        1 => Primitive::r#box(&v3(a, b, c)),
        2 => Primitive::sphere(a),
        3 => Primitive::capsule(a, b),
        _ => return -1,
    };
    PRIMS.with(|v| add_handle(&mut v.borrow_mut(), p))
}

#[no_mangle]
pub extern "C" fn pyxel_c_cube_prim_free(h: i32) {
    if h >= 0 {
        PRIMS.with(|v| {
            if let Some(slot) = v.borrow_mut().get_mut(h as usize) {
                *slot = None;
            }
        });
    }
}

#[no_mangle]
pub extern "C" fn pyxel_c_cube_prim_compute_normals(h: i32) {
    if let Some(p) = prim_of(h) {
        p.borrow_mut().compute_normals();
    }
}

/// Mode/cull: which 0 = mode, 1 = cull; set if set != 0. Returns the value.
#[no_mangle]
pub extern "C" fn pyxel_c_cube_prim_attr(h: i32, which: i32, set: bool, value: i32) -> i32 {
    let Some(p) = prim_of(h) else { return -1 };
    let mut p = p.borrow_mut();
    let slot = if which == 0 { &mut p.mode } else { &mut p.cull };
    if set {
        *slot = value;
    }
    *slot
}

/// Array read-back: which 0 positions 1 normals 2 uvs 3 indices (written as f32).
/// Returns the length; copies at most cap values.
#[no_mangle]
pub extern "C" fn pyxel_c_cube_prim_array(h: i32, which: i32, out: *mut f32, cap: u32) -> i32 {
    let Some(p) = prim_of(h) else { return -1 };
    let p = p.borrow();
    let copy = |src: &[f32]| {
        let n = src.len().min(cap as usize);
        if !out.is_null() {
            unsafe { std::ptr::copy_nonoverlapping(src.as_ptr(), out, n) };
        }
        src.len() as i32
    };
    match which {
        0 => copy(&p.positions),
        1 => copy(&p.normals),
        2 => copy(&p.uvs),
        _ => {
            let n = p.indices.len().min(cap as usize);
            if !out.is_null() {
                for i in 0..n {
                    unsafe { *out.add(i) = p.indices[i] as f32 };
                }
            }
            p.indices.len() as i32
        }
    }
}

// ---- Pass and node state ----

/// Begin Node.draw: camera transform (16 floats), lens, clear color (<0 none),
/// viewport and target (image handle, <0 = screen). False if a pass is active
/// or the target is invalid.
#[no_mangle]
pub extern "C" fn pyxel_c_cube_pass_begin(
    cam: *const f32, fov: f32, near: f32, far: f32, ortho: f32, clear_col: i32,
    x: i32, y: i32, w: i32, h: i32, target: i32,
) -> bool {
    if with_draw_context(|_| ()).is_some() {
        return false;
    }
    let target = if target < 0 {
        pyxel::screen().clone()
    } else {
        match crate::get_image(target as u32) {
            Some(t) => t,
            None => return false,
        }
    };
    let cam_rc = RCAMERA.with(|c| c.borrow_mut().get_or_insert_with(Camera::new).clone());
    {
        let mut c = cam_rc.borrow_mut();
        *c.transform.borrow_mut() = unsafe { rd_mat(cam) };
        c.fov = fov;
        c.near = near;
        c.far = far;
        c.ortho_size = if ortho > 0.0 { Some(ortho) } else { None };
        c.clear_color = if clear_col >= 0 { Some(clear_col) } else { None };
    }
    let (tw, th) = {
        let t = target.borrow();
        (t.width(), t.height())
    };
    let (vx, vy, clip) = prepare_viewport(&target.borrow(), x, y, w, h);
    if clear_col >= 0 {
        clear_viewport(&mut target.borrow_mut(), &clip, clear_col as u8);
    }
    let (depth, vertex_cache, vp, clip_row) = {
        let mut c = cam_rc.borrow_mut();
        c.ensure_depth(tw, th);
        // Only the rows that this picture uses
        if clip.top <= clip.bottom {
            c.depth[clip.top as usize * tw as usize..(clip.bottom as usize + 1) * tw as usize].fill(depth::FAR);
        }
        depth::set_range(near, far, ortho > 0.0);
        let depth = std::mem::take(&mut c.depth);
        let vc = std::mem::take(&mut c.vertex_scratch);
        let view = view_matrix(&c);
        let proj = projection_matrix(&c, w as f32, h as f32);
        (depth, vc, matmul(&proj, &view), camera_clip_row(&view))
    };
    CONTOUR.with(|c| c.borrow_mut().begin());
    OUTLINE.set(0);
    set_draw_context(DrawContext {
        target,
        frozen_styles: Node::frozen_outlines(),
        vp,
        clip_row,
        vp_x: vx,
        vp_y: vy,
        vp_w: w as f32,
        vp_h: h as f32,
        clip,
        raster_clip: clip,
        camera: cam_rc,
        depth,
        depth_w: tw,
        depth_h: th,
        vertex_cache,
        dither_alpha: 1.0,
        depth_test: true,
        depth_write: true,
        depth_offset: 0.0,
        decal_distance: None,
        shaded: true,
    });
    true
}

#[no_mangle]
pub extern "C" fn pyxel_c_cube_pass_end() {
    with_draw_context(|ctx| {
        CONTOUR.with(|c| c.borrow_mut().finish(&mut ctx.target.borrow_mut(), &ctx.depth, ctx.clip));
    });
    pyxel_c_cube_end();
}

/// Before each node's on_draw: reset the draw state and set the node's
/// effective opacity and shading (handle, <0 none).
#[no_mangle]
pub extern "C" fn pyxel_c_cube_node(opacity: f32, shading: i32) {
    reset_draw_state();
    let sh = shading_of(shading);
    NODE.with(|n| {
        let mut n = n.borrow_mut();
        n.opacity = opacity.clamp(0.0, 1.0);
        n.shading = sh;
    });
}

/// Before the drawing of a node, too: the colour of its outline (< 0: none).
#[no_mangle]
pub extern "C" fn pyxel_c_cube_outline(col: i32) {
    OUTLINE.set(CONTOUR.with(|c| c.borrow_mut().mark(col)));
}

/// State modifiers: 0 dither 1 depth_test 2 depth_write 3 depth_offset
/// 4 decal (NaN = off) 5 shaded.
#[no_mangle]
pub extern "C" fn pyxel_c_cube_state(which: i32, value: f32) {
    with_draw_context(|ctx| match which {
        0 => ctx.dither_alpha = value.clamp(0.0, 1.0),
        1 => ctx.depth_test = value != 0.0,
        2 => ctx.depth_write = value != 0.0,
        3 => ctx.depth_offset = value,
        4 => ctx.decal_distance = if value.is_nan() { None } else { Some(value) },
        _ => ctx.shaded = value != 0.0,
    });
}

fn node_draw(billboard: i32, f: impl FnOnce(&mut DrawContext, DrawState)) {
    NODE.with(|n| {
        let n = n.borrow();
        with_draw_context(|ctx| {
            let sh = if ctx.shaded { n.shading.as_ref().map(|s| s.borrow()) } else { None };
            let local = ctx.dither_alpha;
            let state = DrawState {
                shaded: ctx.shaded,
                dither_alpha: local * n.opacity,
                depth_test: ctx.depth_test,
                depth_write: ctx.depth_write,
                billboard,
                shading: sh.as_deref(),
            };
            // (Shadows on the ground and shapes with holes get no outline.)
            let whole = ctx.decal_distance.is_none() && state.dither_alpha >= 1.0;
            let mark = if whole { OUTLINE.get() } else { 0 };
            CONTOUR.with(|c| c.borrow_mut().use_mark(&mut ctx.target.borrow_mut(), mark));
            f(ctx, state);
            ctx.dither_alpha = local;
        });
    });
}

fn uvs_at(p: &[f32], i: usize) -> Uvs {
    ((p[i], p[i + 1]), (p[i + 2], p[i + 3]), (p[i + 4], p[i + 5]), (p[i + 6], p[i + 7]))
}

fn image_arg(img: i32) -> Option<pyxel::RcImage> {
    if img < 0 {
        None
    } else {
        crate::get_image(img as u32)
    }
}

/// One draw command of a Node, with the final world matrix `m`.
///  0 pset(x,y,z)  1 line(6)  2 tri(9)  3 trib(9)
///  4 rect(w,h) 5 rectb 6 elli 7 ellib
///  8 circ(x,y,z,r) 9 circb  10 box(sx,sy,sz; col|img) 11 boxb
/// 12 sphere(x,y,z,r; col|img) 13 sphereb
/// 14 plane(uv*8,w,h; img)  15 sprite(x,y,z,uv*8,w,h,rotate; img)  16 text(x,y,z; s)
/// Returns false on a bad argument (image handle, parameter count).
#[no_mangle]
pub extern "C" fn pyxel_c_cube_cmd(
    kind: i32, m: *const f32, p: *const f32, np: u32, col: i32, img: i32, colkey: i32,
    s: *const c_char,
) -> bool {
    let wm = unsafe { rd_mat(m) };
    let p = unsafe { rd(p, np as usize) };
    let need = [3, 6, 9, 9, 2, 2, 2, 2, 4, 4, 3, 3, 4, 4, 10, 14, 3];
    if kind < 0 || kind as usize >= need.len() || p.len() < need[kind as usize] {
        return false;
    }
    let ck = if colkey >= 0 { Some(colkey) } else { None };
    let image = image_arg(img);
    if img >= 0 && image.is_none() {
        return false;
    }
    let pv = |i: usize| v3(p[i], p[i + 1], p[i + 2]);
    let off = BILLBOARD_OFF;
    match kind {
        0 => node_draw(off, |c, st| draw::pset(c, &wm, &pv(0), col, st)),
        1 => node_draw(off, |c, st| draw::line(c, &wm, &pv(0), &pv(3), col, st)),
        2 => node_draw(off, |c, st| draw::tri(c, &wm, &pv(0), &pv(3), &pv(6), col, st)),
        3 => node_draw(off, |c, st| draw::trib(c, &wm, &pv(0), &pv(3), &pv(6), col, st)),
        4 => node_draw(off, |c, st| draw::rect(c, &wm, p[0], p[1], col, st)),
        5 => node_draw(off, |c, st| draw::rectb(c, &wm, p[0], p[1], col, st)),
        6 => node_draw(off, |c, st| draw::elli(c, &wm, p[0], p[1], col, st)),
        7 => node_draw(off, |c, st| draw::ellib(c, &wm, p[0], p[1], col, st)),
        8 => node_draw(BILLBOARD_ON, |c, st| draw::circ(c, &wm, &pv(0), p[3], col, st)),
        9 => node_draw(BILLBOARD_ON, |c, st| draw::circb(c, &wm, &pv(0), p[3], col, st)),
        10 => node_draw(off, |c, st| draw::box_solid(c, &wm, &pv(0), col, image.as_ref(), ck, st)),
        11 => node_draw(off, |c, st| draw::boxb(c, &wm, &pv(0), col, st)),
        12 => node_draw(off, |c, st| draw::sphere(c, &wm, &pv(0), p[3], col, image.as_ref(), ck, st)),
        13 => node_draw(off, |c, st| draw::sphereb(c, &wm, &pv(0), p[3], col, st)),
        14 => {
            let Some(im) = image else { return false };
            let uv = uvs_at(p, 0);
            node_draw(off, |c, st| draw::plane(c, &wm, &im, uv, p[8], p[9], ck, st));
        }
        15 => {
            let Some(im) = image else { return false };
            let uv = uvs_at(p, 3);
            node_draw(BILLBOARD_ON, |c, st| {
                draw::sprite(c, &wm, &pv(0), &im, uv, p[11], p[12], ck, p[13], st)
            });
        }
        _ => {
            // (`colkey` is the font)
            let text = cstr(s);
            let font = ck.and_then(|f| crate::objects::font(f as u32));
            let mut font = font.as_ref().map(|f| f.borrow_mut());
            node_draw(BILLBOARD_ON, |c, st| draw::text(c, &wm, &pv(0), text, col, font.as_deref_mut(), st));
        }
    }
    true
}

/// Node.prim(mat, primitive, col_img): false and an error text on failure.
#[no_mangle]
pub extern "C" fn pyxel_c_cube_draw_prim(m: *const f32, h: i32, col: i32, img: i32, colkey: i32) -> bool {
    let wm = unsafe { rd_mat(m) };
    let Some(prim) = prim_of(h) else { return false };
    let image = image_arg(img);
    if img >= 0 && image.is_none() {
        return false;
    }
    let ck = if colkey >= 0 { Some(colkey) } else { None };
    let pr = prim.borrow();
    let indices = (!pr.indices.is_empty()).then_some(pr.indices.as_slice());
    let normals = (!pr.normals.is_empty()).then_some(pr.normals.as_slice());
    let uvs = (!pr.uvs.is_empty()).then_some(pr.uvs.as_slice());
    if with_draw_context(|c| c.frozen_styles.is_empty() && fast::outside(c, &wm, &pr.bounding_box())) == Some(true) {
        return true; // nowhere on the screen
    }
    let mut res = Ok(());
    node_draw(BILLBOARD_OFF, |c, st| {
        res = draw::prim(c, &wm, pr.mode, pr.cull, &pr.positions, indices, normals, uvs, col, image.as_ref(), ck, st);
    });
    if let Err(e) = res {
        crate::set_last_error(e);
        return false;
    }
    true
}

// ---- Math (Vec3 / Quat / Mat4 from pyxel::cube) ----

/// out receives the result (up to 16 floats); returns its length, or -1.
/// a, b: inputs (vec3 = 3, quat = 4 (x,y,z,w), mat = 16 row-major).
#[no_mangle]
pub extern "C" fn pyxel_c_cube_math(op: i32, a: *const f32, b: *const f32, s: f32, out: *mut f32) -> i32 {
    let a16 = unsafe { rd(a, 16) };
    let av = |i: usize| unsafe { v3(*a.add(i), *a.add(i + 1), *a.add(i + 2)) };
    let bv = |i: usize| unsafe { v3(*b.add(i), *b.add(i + 1), *b.add(i + 2)) };
    let aq = |i: usize| unsafe { Quat { x: *a.add(i), y: *a.add(i + 1), z: *a.add(i + 2), w: *a.add(i + 3) } };
    let bq = || unsafe { Quat { x: *b, y: *b.add(1), z: *b.add(2), w: *b.add(3) } };
    let am = || unsafe { rd_mat(a) };
    let bm = || unsafe { rd_mat(b) };
    let _ = a16;
    let o = |vals: &[f32]| {
        for (i, x) in vals.iter().enumerate() {
            unsafe { *out.add(i) = *x };
        }
        vals.len() as i32
    };
    let om = |m: Mat4| {
        for r in 0..4 {
            for c in 0..4 {
                unsafe { *out.add(r * 4 + c) = m.data[r][c] };
            }
        }
        16
    };
    let ov = |v: Vec3| o(&[v.x, v.y, v.z]);
    let oq = |q: Quat| o(&[q.x, q.y, q.z, q.w]);
    match op {
        // Mat4
        1 => om(am().mul_mat_value(&bm())),
        2 => ov(am().mul_vec_value(&bv(0))),
        3 => ov(am().mul_dir_value(&bv(0))),
        4 => om(*Mat4::from_euler(&av(0)).borrow()),
        5 => om(*Mat4::from_axis_angle(&av(0), s).borrow()),
        6 => om(*Mat4::from_quat(&aq(0)).borrow()),
        7 => om(*Mat4::compose(&av(0), &aq(3), &av(7)).borrow()),
        8 => om(*Mat4::look_at(&av(0), &av(3), &av(6)).borrow()),
        9 => om(am().inverse_value()),
        10 => om(*am().transpose().borrow()),
        11 => o(&[am().determinant()]),
        12 => oq(*am().rot().borrow()),
        13 => ov(*am().scale_vec().borrow()),
        14 => om(*am().translate(&bv(0)).borrow()),
        15 => om(*am().rotate(&bv(0), s).borrow()),
        16 => om(*am().rotate_x(s).borrow()),
        17 => om(*am().rotate_y(s).borrow()),
        18 => om(*am().rotate_z(s).borrow()),
        19 => om(*am().scale_by(&bv(0)).borrow()),
        20 => om(*am().to_local(&bm()).borrow()),
        21 => om(*am().to_world(&bm()).borrow()),
        22 => om(*am().to_local_dir(&bm()).borrow()),
        23 => om(*am().to_world_dir(&bm()).borrow()),
        24 => om(*Mat4::from_translation(&av(0)).borrow()),
        25 => om(*Mat4::from_scale(&av(0)).borrow()),
        // Vec3
        30 => ov(*av(0).cross(&bv(0)).borrow()),
        31 => o(&[av(0).length()]),
        32 => ov(*av(0).normalize().borrow()),
        33 => o(&[av(0).angle_to(&bv(0))]),
        34 => ov(*av(0).clamp_length(s).borrow()),
        35 => ov(*av(0).lerp(&bv(0), s).borrow()),
        36 => ov(*av(0).slerp(&bv(0), s).borrow()),
        37 => ov(*av(0).reflect(&bv(0)).borrow()),
        38 => ov(*av(0).project(&bv(0)).borrow()),
        39 => ov(*av(0).to_local(&bm()).borrow()),
        40 => ov(*av(0).to_local_dir(&bm()).borrow()),
        41 => o(&[av(0).dot(&bv(0))]),
        42 => o(&[av(0).distance_to(&bv(0))]),
        // Quat
        50 => oq(*aq(0).mul_quat(&bq()).borrow()),
        51 => ov(*aq(0).mul_vec(&bv(0)).borrow()),
        52 => oq(*Quat::from_axis_angle(&av(0), s).borrow()),
        53 => oq(*Quat::from_euler(&av(0)).borrow()),
        54 => oq(*Quat::from_two_vectors(&av(0), &bv(0)).borrow()),
        55 => oq(*Quat::from_matrix(&am()).borrow()),
        56 => oq(*Quat::from_direction(&av(0), &bv(0)).borrow()),
        57 => oq(*aq(0).conjugate().borrow()),
        58 => oq(*aq(0).inverse().borrow()),
        59 => oq(*aq(0).normalize().borrow()),
        60 => o(&[aq(0).length()]),
        61 => o(&[aq(0).dot(&bq())]),
        62 => o(&[aq(0).angle_to(&bq())]),
        63 => om(*aq(0).to_matrix().borrow()),
        64 => ov(*aq(0).to_euler().borrow()),
        65 => {
            let (axis, deg) = aq(0).to_axis_angle();
            let axis = *axis.borrow();
            o(&[axis.x, axis.y, axis.z, deg])
        }
        66 => oq(*aq(0).slerp(&bq(), s).borrow()),
        _ => -1,
    }
}

/// Replace an array of a primitive: which 0 positions 1 normals 2 uvs 3 indices.
#[no_mangle]
pub extern "C" fn pyxel_c_cube_prim_set_array(h: i32, which: i32, data: *const f32, n: u32) -> bool {
    let Some(p) = prim_of(h) else { return false };
    let v = unsafe { rd(data, n as usize) }.to_vec();
    let mut p = p.borrow_mut();
    match which {
        0 => p.positions = v,
        1 => p.normals = v,
        2 => p.uvs = v,
        _ => p.indices = v.iter().map(|x| *x as i32).collect(),
    }
    if which == 0 || which == 3 {
        p.mark_collision_geometry_changed();
    }
    true
}

// ---- Mesh (GLB) and Motion ----
//
// Mesh.from_glb reads the file with pyxel-core's GLB importer and keeps the
// RcMesh here under a handle. Python builds its own Node tree from the parts
// (Node.from_mesh): each part's primitive gets a Primitive handle (the same
// Rc, no copy) and each texture an image handle. Motions stay in Rust; Python
// asks for the sampled part transforms of a frame.

use pyxel::cube::{Mesh, RcMesh};

thread_local! {
    static MESHES: RefCell<Vec<Option<RcMesh>>> = const { RefCell::new(Vec::new()) };
}

pub(crate) fn mesh_of(h: i32) -> Option<RcMesh> {
    if h < 0 {
        return None;
    }
    MESHES.with(|s| s.borrow().get(h as usize).cloned().flatten())
}

pub(crate) fn add_mesh(m: RcMesh) -> i32 {
    MESHES.with(|v| add_handle(&mut v.borrow_mut(), m))
}

fn write_mat(out: *mut f32, m: &Mat4) {
    for r in 0..4 {
        for c in 0..4 {
            unsafe { *out.add(r * 4 + c) = m.data[r][c] };
        }
    }
}

fn write_str(buf: *mut u8, cap: u32, s: &str) -> i32 {
    let b = s.as_bytes();
    if !buf.is_null() {
        let n = b.len().min(cap as usize);
        unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), buf, n) };
    }
    b.len() as i32
}

/// Mesh.from_glb(path, colkey (<0 none), fps): a mesh handle, or -1 and an error text.
#[no_mangle]
pub extern "C" fn pyxel_c_cube_mesh_load(path: *const c_char, colkey: i32, fps: f32) -> i32 {
    let ck = if colkey >= 0 { Some(colkey) } else { None };
    match Mesh::from_glb(cstr(path), ck, fps) {
        Ok(m) => MESHES.with(|v| add_handle(&mut v.borrow_mut(), m)),
        Err(e) => {
            crate::set_last_error(&e);
            -1
        }
    }
}

#[no_mangle]
pub extern "C" fn pyxel_c_cube_mesh_free(h: i32) {
    if h >= 0 {
        MESHES.with(|v| {
            if let Some(slot) = v.borrow_mut().get_mut(h as usize) {
                *slot = None;
            }
        });
    }
}

/// which 0: number of parts, 1: number of motions. -1 for a bad handle.
#[no_mangle]
pub extern "C" fn pyxel_c_cube_mesh_count(h: i32, which: i32) -> i32 {
    let Some(m) = mesh_of(h) else { return -1 };
    let m = m.borrow();
    if which == 0 {
        m.primitives.len() as i32
    } else {
        m.motions.len() as i32
    }
}

/// Part i: local transform (16 floats) into mat, parent index into parent.
/// Returns a new Primitive handle for the part's primitive, -1 for a pure
/// group (no primitive), or -2 for a bad handle/index.
#[no_mangle]
pub extern "C" fn pyxel_c_cube_mesh_part(h: i32, i: i32, mat: *mut f32, parent: *mut i32) -> i32 {
    let Some(m) = mesh_of(h) else { return -2 };
    let m = m.borrow();
    if i < 0 || i as usize >= m.primitives.len() {
        return -2;
    }
    let i = i as usize;
    if !mat.is_null() {
        write_mat(mat, &m.transforms[i].borrow());
    }
    if !parent.is_null() {
        unsafe { *parent = m.parents[i] };
    }
    match &m.primitives[i] {
        Some(p) => PRIMS.with(|v| add_handle(&mut v.borrow_mut(), p.clone())),
        None => -1,
    }
}

/// Material of part i (i < 0: the mesh's own col_img/colkey): flat color into
/// col, image handle (or -1) into img, colkey (or -1) into colkey. A part
/// without its own material writes i32::MIN into col (it uses the mesh's).
#[no_mangle]
pub extern "C" fn pyxel_c_cube_mesh_material(h: i32, i: i32, col: *mut i32, img: *mut i32, colkey: *mut i32) -> bool {
    let Some(m) = mesh_of(h) else { return false };
    let m = m.borrow();
    let (ci, ck) = if i < 0 {
        (m.col_img.clone(), m.colkey)
    } else if (i as usize) < m.primitives.len() {
        if !matches!(m.material_indices.get(i as usize), Some(Some(_))) {
            unsafe { *col = i32::MIN };
            return true;
        }
        let mat = m.material_for_part(i as usize);
        (mat.col_img, mat.colkey)
    } else {
        return false;
    };
    let (flat, image) = ci.as_flat_and_image();
    unsafe {
        *col = flat;
        *img = image.map_or(-1, crate::find_or_add_image);
        *colkey = ck.unwrap_or(-1);
    }
    true
}

/// kind 0: name of part i, 1: name of motion i. Copies up to cap bytes into
/// buf; returns the full length in bytes, or -1.
#[no_mangle]
pub extern "C" fn pyxel_c_cube_mesh_str(h: i32, kind: i32, i: i32, buf: *mut u8, cap: u32) -> i32 {
    let Some(m) = mesh_of(h) else { return -1 };
    let m = m.borrow();
    if i < 0 {
        return -1;
    }
    let i = i as usize;
    if kind == 0 {
        match m.names.get(i) {
            Some(s) => write_str(buf, cap, s),
            None if i < m.primitives.len() => 0,
            None => -1,
        }
    } else {
        match m.motions.get(i) {
            Some(mo) => write_str(buf, cap, &mo.borrow().name),
            None => -1,
        }
    }
}

/// Motion i: which 0 length (frames), 1 resolve_frame(frame, looping). NaN if invalid.
#[no_mangle]
pub extern "C" fn pyxel_c_cube_motion_value(h: i32, i: i32, which: i32, frame: f32, looping: bool) -> f32 {
    let Some(m) = mesh_of(h) else { return f32::NAN };
    let m = m.borrow();
    let Some(mo) = (i >= 0).then(|| m.motions.get(i as usize)).flatten() else { return f32::NAN };
    let mo = mo.borrow();
    if which == 0 {
        mo.length
    } else {
        mo.resolve_frame(frame, looping)
    }
}

/// Motion i sampled at frame: (part index, 16 floats) pairs in part order into
/// idx/mats (at most cap pairs). i < 0: the rest pose of every animated part
/// over all motions (as Node.from_mesh/play_motion use). Returns the count, or -1.
#[no_mangle]
pub extern "C" fn pyxel_c_cube_motion_sample(
    h: i32, i: i32, frame: f32, looping: bool, idx: *mut i32, mats: *mut f32, cap: u32,
) -> i32 {
    let Some(m) = mesh_of(h) else { return -1 };
    let m = m.borrow();
    let pairs: Vec<(usize, Mat4)> = if i < 0 {
        let mut rest: Vec<Option<Mat4>> = vec![None; m.primitives.len()];
        for mo in &m.motions {
            for (k, t) in mo.borrow().animated_rest_pose() {
                if let Some(r) = rest.get_mut(k) {
                    *r = Some(t);
                }
            }
        }
        rest.into_iter().enumerate().filter_map(|(k, t)| t.map(|t| (k, t))).collect()
    } else {
        match m.motions.get(i as usize) {
            Some(mo) => mo.borrow().sample(frame, looping),
            None => return -1,
        }
    };
    let n = pairs.len().min(cap as usize);
    for (k, (part, t)) in pairs.iter().take(n).enumerate() {
        unsafe {
            if !idx.is_null() {
                *idx.add(k) = *part as i32;
            }
        }
        if !mats.is_null() {
            write_mat(unsafe { mats.add(k * 16) }, t);
        }
    }
    pairs.len() as i32
}
