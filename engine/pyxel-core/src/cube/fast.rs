// Triangles of models for processors with a small FPU (the ESP32-S3).
// The inner part is in tri.c.
//
// The same pixels as draw.rs and raster.rs: a row's span comes from where the
// edges cross it, and only where that is too close to the middle of a pixel to
// be sure, the exact test of raster.rs decides. Depth, texture position and
// shade are rounded differently in the last bits.
//
// Copyright (c) 2026 haruka_apps. MIT License.

use super::depth::{self, Cell};
use super::draw::DrawState;
use super::mat4::Mat4;
use super::primitive::CULL_NONE;
use super::raster::{edge_function, includes_edge_boundary, ClipRect, CoverageEdge, BAYER4};
use super::scene::DrawContext;
use super::shading::{Shading, LEVEL_COUNT};
use super::vec3::Vec3;
use crate::image::Image;

/// Farther outside than this, the general way draws the triangle.
const FAR: f32 = 4096.0;

/// a + b * c
#[inline(always)]
fn madd(a: f32, b: f32, c: f32) -> f32 {
    if cfg!(target_arch = "xtensa") { a + b * c } else { b.mul_add(c, a) }
}

// ---- One triangle

type Point = (f32, f32, f32);

pub(crate) struct Texture<'a> {
    pub image: &'a Image,
    pub colkey: Option<i32>,
    pub shading: Option<&'a Shading>,
}

/// Where to draw, and how.
pub(crate) struct Canvas3d<'a> {
    pub target: &'a mut Image,
    pub depth: &'a mut [Cell],
    pub depth_w: u32,
    pub clip: ClipRect,
    pub dither_alpha: f32,
    pub depth_test: bool,
    pub depth_write: bool,
}

/// The pixels of a row that raster.rs draws, looking at each of them. `from`
/// and `to` are not farther than one pixel from the real ones.
#[inline(never)]
fn exact_span(p: &[Point; 3], positive: bool, bounds: ClipRect, y: i32, from: i32, to: i32) -> (i32, i32) {
    let edges = [(1, 2), (2, 0), (0, 1)].map(|(a, b): (usize, usize)| {
        let (a, b) = ((p[a].0, p[a].1), (p[b].0, p[b].1));
        (CoverageEdge::new(a, b, bounds), includes_edge_boundary(a, b, positive))
    });
    let inside = |x: i32| {
        let at = (x as f32 + 0.5, y as f32 + 0.5);
        edges.iter().all(|e| e.0.inside_weight(at, e.1, positive).is_some())
    };
    let mut from = (from - 2).max(bounds.left);
    let mut to = (to + 2).min(bounds.right);
    while from <= to && !inside(from) {
        from += 1;
    }
    while from <= to && !inside(to) {
        to -= 1;
    }
    (from, to)
}

/// Colours of a texture at one brightness, for the two halves of the pattern
/// of a shade. Made when they are needed.
struct Lut {
    ramp: *const (i32, i32),
    colours: [[u8; 256]; 2],
}
const LUTS: usize = 8;
static mut LUT: [Lut; LUTS] = [const { Lut { ramp: core::ptr::null(), colours: [[0; 256]; 2] } }; LUTS];
/// The palette (`pal`) for which they were made
static mut LUT_PALETTE: [u8; 256] = [0; 256];
static mut LUT_READY: bool = false;

/// Shades or the palette have changed.
pub fn forget_colours() {
    // SAFETY: only Pyxel's thread draws.
    unsafe { *core::ptr::addr_of_mut!(LUT_READY) = false };
}

#[inline(never)]
fn make_lut(slot: &mut Lut, palette: &[u8; 256], ramp: *const (i32, i32), last: i32) {
    slot.ramp = ramp;
    for texel in 0..256 {
        let pair = if ramp.is_null() {
            (texel, texel)
        } else {
            // SAFETY: `last` is the last colour of the shades.
            unsafe { *ramp.add(texel.min(last) as usize * LEVEL_COUNT) }
        };
        slot.colours[0][texel as usize] = palette[(pair.0 & 0xFF) as usize];
        slot.colours[1][texel as usize] = palette[(pair.1 & 0xFF) as usize];
    }
}

/// Before drawing: are the colours still right?
fn check_luts(palette: &[u8; 256]) {
    unsafe {
        let (ready, old) = (&mut *core::ptr::addr_of_mut!(LUT_READY), &mut *core::ptr::addr_of_mut!(LUT_PALETTE));
        if !*ready || old != palette {
            *old = *palette;
            *ready = true;
            for l in &mut *core::ptr::addr_of_mut!(LUT) {
                l.ramp = core::ptr::dangling(); // no ramp is there
            }
        }
    }
}

// ---- What tri.c needs (the same order there)

#[repr(C)]
struct Job {
    positions: *const f32,
    n: u32,
    indices: *const i32,
    count: u32,
    normals: *const f32,
    normal_mat: *const f32,
    uvs: *const f32,
    cull: i32,
    lit: i32,
    light: [f32; 3],
    flat: *const [u8; 2],
    texels: *const u8,
    tw: i32,
    th: i32,
    colkey: i32,
    lut: [*const [[u8; 256]; 2]; LUTS],
    dots: *mut u8,
    width: i32,
    depth: *mut Cell,
    depth_w: i32,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    pattern: [u32; 4],
    simple: i32,
    depth_test: i32,
    depth_write: i32,
    k: f32,
    s: f32,
    unsure: u32,
    first: u32,
    face: u32,
}
const _: () = assert!(LUTS == LEVEL_COUNT);

/// A job and what it asks for by calling back.
#[repr(C)]
struct Work<'a> {
    job: Job,
    positions: &'a [f32],
    shading: Option<&'a Shading>,
    palette: [u8; 256],
}

extern "C" {
    static mut pyxel_tri_way: Way;
    fn pyxel_tri_forget();
    fn pyxel_tri_faces(job: *mut Job) -> i32;
    fn pyxel_tri_draw(job: *mut Job, p: *const [f32; 3], uv: *const [f32; 2], area: f32, level: i32);
}

/// The colours for a texture at this brightness
#[no_mangle]
unsafe extern "C" fn pyxel_tri_lut(job: *mut Job, level: i32) -> *const [[u8; 256]; 2] {
    let work = &mut *job.cast::<Work>();
    let level = level as usize;
    let (ramp, last) = match work.shading {
        Some(s) if s.palette_size() > 0 => (s.level_ptr(level), s.palette_size() as i32 - 1),
        _ => (core::ptr::null(), 0),
    };
    // SAFETY: only Pyxel's thread draws, one triangle after the other.
    let slot = &mut (*core::ptr::addr_of_mut!(LUT))[level];
    if slot.ramp != ramp {
        make_lut(slot, &work.palette, ramp, last);
    }
    work.job.lut[level] = &slot.colours;
    &slot.colours
}

/// `area` of raster.rs
#[no_mangle]
unsafe extern "C" fn pyxel_tri_area(p: *const [[f32; 3]; 3]) -> f32 {
    let p = &*p;
    edge_function((p[0][0], p[0][1]), (p[1][0], p[1][1]), (p[2][0], p[2][1]))
}

#[no_mangle]
unsafe extern "C" fn pyxel_tri_exact(p: *const [[f32; 3]; 3], place: *const [i32; 4], y: i32, from: *mut i32, to: *mut i32) -> bool {
    let [left, top, right, bottom] = *place;
    let positive = pyxel_tri_area(p) > 0.0;
    (*from, *to) = exact_span(&(*p).map(Point::from), positive, ClipRect { left, top, right, bottom }, y, *from, *to);
    *from <= *to
}

#[no_mangle]
unsafe extern "C" fn pyxel_tri_clip(job: *mut Job, i0: u32, i1: u32, i2: u32, uv: *const [[f32; 2]; 3], level: i32) -> bool {
    let positions = (*job.cast::<Work>()).positions;
    let Some((corners, n)) = clip_face(positions, [i0, i1, i2].map(|i| i as usize), &(*uv).map(From::from)) else {
        return false;
    };
    for k in 2..n {
        let c = [corners[0], corners[k - 1], corners[k]];
        let p = c.map(|c| <[f32; 3]>::from(c.0));
        let area = pyxel_tri_area(&p);
        if (*job).cull == CULL_NONE || !super::draw::should_cull(area, (*job).cull) {
            pyxel_tri_draw(job, p.as_ptr(), c.map(|c| <[f32; 2]>::from(c.1)).as_ptr(), area, level);
        }
    }
    true
}

impl Canvas3d<'_> {
    /// Without a model yet
    fn job(&mut self, texture: Option<&Texture>, flat: &[[u8; 2]; LUTS]) -> Job {
        check_luts(&self.target.palette);
        let (w, h) = (self.target.canvas.width() as usize, self.target.canvas.height() as usize);
        // Within both tables, whatever it says (tri.c does not look)
        let clip = self.clip;
        assert!(clip.left >= 0 && clip.top >= 0 && clip.right < w.min(self.depth_w as usize) as i32);
        assert!(clip.bottom < h.min(self.depth.len() / (self.depth_w as usize).max(1)) as i32);
        assert!(self.target.canvas.data.len() >= w * h);
        let mut pattern = [u32::MAX; 4];
        if self.dither_alpha < 1.0 {
            for (row, bayer) in pattern.iter_mut().zip(&BAYER4) {
                *row = 0;
                for (k, &bayer) in bayer.iter().enumerate() {
                    if 1.0 - self.dither_alpha < (f32::from(bayer) + 0.5) / 16.0 {
                        *row |= 0x1111_1111 << k;
                    }
                }
            }
        }
        let (k, s) = depth::range();
        Job {
            positions: core::ptr::null(),
            n: 0,
            indices: core::ptr::null(),
            count: 0,
            normals: core::ptr::null(),
            normal_mat: core::ptr::null(),
            uvs: core::ptr::null(),
            cull: CULL_NONE,
            lit: 0,
            light: [0.0; 3],
            flat: flat.as_ptr(),
            texels: texture.map_or(core::ptr::null(), |t| t.image.canvas.data.as_ptr()),
            tw: texture.map_or(0, |t| t.image.canvas.width() as i32),
            th: texture.map_or(0, |t| t.image.canvas.height() as i32),
            colkey: texture.and_then(|t| t.colkey).unwrap_or(-1),
            lut: [core::ptr::null(); LUTS],
            dots: self.target.canvas.data.as_mut_ptr(),
            width: w as i32,
            depth: self.depth.as_mut_ptr(),
            depth_w: self.depth_w as i32,
            left: clip.left,
            top: clip.top,
            right: clip.right,
            bottom: clip.bottom,
            pattern,
            simple: i32::from(self.dither_alpha >= 1.0 && self.depth_test && self.depth_write),
            depth_test: i32::from(self.depth_test),
            depth_write: i32::from(self.depth_write),
            k,
            s,
            unsure: 4 + (w.max(h) as u32 * 9 >> 6),
            first: 0,
            face: 0,
        }
    }
}

// ---- A model

/// From the model to the screen: rows of matrices, and the screen.
#[repr(C)]
struct Way {
    x: [f32; 4],
    y: [f32; 4],
    z: [f32; 4],
    w: [f32; 4],
    front: [f32; 4],
    shift: [f32; 2], // z, w
    mid: [f32; 2],
    half: [f32; 2],
    near: f32,
    clip: [f32; 4], // left, right, top, bottom
    front_is_w: i32,
    shifted: i32,
}

#[inline(always)]
fn at(row: &[f32; 4], x: f32, y: f32, z: f32) -> f32 {
    madd(madd(madd(row[3], row[0], x), row[1], y), row[2], z)
}

pub(crate) struct Mesh<'a> {
    pub positions: &'a [f32],
    pub indices: Option<&'a [i32]>,
    pub normals: Option<&'a [f32]>,
    pub normal_mat: Option<&'a Mat4>,
    pub uvs: Option<&'a [f32]>,
    pub cull: i32,
    pub col: i32,
    pub texture: Option<Texture<'a>>,
    pub shading: Option<&'a Shading>,
}

/// Vertices are kept in tri.c under their number + `FIRST`.
/// Larger than every name of the models before.
static mut FIRST: u32 = 1;

/// How to get from this model to the screen. For `faces`.
pub(crate) fn prepare(ctx: &DrawContext, world: &Mat4, count: usize, z_shift: &Vec3, near: f32) {
    // From the model to the screen at once
    let through = |row: &[f32; 4]| through(world, row);
    let shift = |row: &[f32; 4]| row[0] * z_shift.x + row[1] * z_shift.y + row[2] * z_shift.z;
    let half = (ctx.vp_w * 0.5, ctx.vp_h * 0.5);
    let (left, right) = (ctx.clip.left as f32, ctx.clip.right as f32 + 1.0);
    let (top, bottom) = (ctx.clip.top as f32, ctx.clip.bottom as f32 + 1.0);
    let (w, front) = (through(&ctx.vp[3]), through(&ctx.clip_row));
    let shift = [shift(&ctx.vp[2]), shift(&ctx.vp[3])];
    let way = Way {
        x: through(&ctx.vp[0]),
        y: through(&ctx.vp[1]),
        z: through(&ctx.vp[2]),
        front_is_w: i32::from(w == front),
        w,
        front,
        shifted: i32::from(shift[0] != 0.0 || shift[1] != 0.0),
        shift,
        mid: [ctx.vp_x + half.0, ctx.vp_y + half.1],
        half: half.into(),
        near,
        clip: [left, right, top, bottom],
    };
    // SAFETY: only Pyxel's thread draws.
    unsafe {
        *core::ptr::addr_of_mut!(pyxel_tri_way) = way;
        // The vertices of the model before are not these.
        let first = &mut *core::ptr::addr_of_mut!(FIRST);
        *first += *core::ptr::addr_of!(COUNT);
        if *first > u32::MAX / 2 {
            pyxel_tri_forget();
            *first = 1;
        }
        COUNT = count as u32;
    }
}
static mut COUNT: u32 = 0;

fn through(world: &Mat4, row: &[f32; 4]) -> [f32; 4] {
    let m = &world.data;
    core::array::from_fn(|i| {
        row[0] * m[0][i] + row[1] * m[1][i] + row[2] * m[2][i] + if i == 3 { row[3] } else { 0.0 }
    })
}

/// Is all of this box (its middle and half its size) beyond one side of the
/// screen, or behind the camera?
pub fn outside(ctx: &DrawContext, world: &Mat4, b: &[f32; 6]) -> bool {
    let near = rc_ref!(&ctx.camera).near;
    let (x, y, w) = (through(world, &ctx.vp[0]), through(world, &ctx.vp[1]), through(world, &ctx.vp[3]));
    // The largest value of the row in the box, with a little more
    let most = |r: [f32; 4], less: f32| {
        let (a, b, c) = (r[0] * b[0] + r[1] * b[1], r[2] * b[2] + r[3] - less, r[0].abs() * b[3] + r[1].abs() * b[4] + r[2].abs() * b[5]);
        a + b + c + 1e-5 * (a.abs() + b.abs() + c)
    };
    let both = |r: &[f32; 4], sign: f32| core::array::from_fn(|i| w[i] + sign * r[i]);
    most(through(world, &ctx.clip_row), near) < 0.0
        || most(both(&x, 1.0), 0.0) < 0.0
        || most(both(&x, -1.0), 0.0) < 0.0
        || most(both(&y, 1.0), 0.0) < 0.0
        || most(both(&y, -1.0), 0.0) < 0.0
}

/// A corner of a face that is being clipped: distance in front of the camera,
/// x, y, z, w, and the texture position.
type Corner = [f32; 7];

/// Cuts a face off at the near and far planes, and far outside of the screen.
/// Returns the corners on the screen, or None for the general way.
#[inline(never)]
fn clip_face(positions: &[f32], i: [usize; 3], uv: &[(f32, f32); 3]) -> Option<([(Point, (f32, f32)); 9], usize)> {
    let way = unsafe { &*core::ptr::addr_of!(pyxel_tri_way) };
    let mut corners = [[0.0f32; 7]; 9];
    let mut n = 3;
    for k in 0..3 {
        let p = &positions[i[k] * 3..i[k] * 3 + 3];
        let (x, y, z) = (p[0], p[1], p[2]);
        corners[k] = [
            at(&way.front, x, y, z),
            at(&way.x, x, y, z),
            at(&way.y, x, y, z),
            at(&way.z, x, y, z) + way.shift[0],
            at(&way.w, x, y, z) + way.shift[1],
            uv[k].0,
            uv[k].1,
        ];
    }
    let (wide, tall) = (0.8 * FAR / way.half[0], 0.8 * FAR / way.half[1]);
    // How far inside of plane k a corner is
    let inside = |k: u32, c: &Corner| match k {
        0 => c[0] - way.near,
        1 => c[4] - c[3],
        2 => c[4] * wide + c[1],
        3 => c[4] * wide - c[1],
        4 => c[4] * tall + c[2],
        _ => c[4] * tall - c[2],
    };
    for k in 0..6 {
        let d: [f32; 9] = core::array::from_fn(|i| if i < n { inside(k, &corners[i]) } else { 0.0 });
        if d[..n].iter().all(|&d| d >= 0.0) {
            continue;
        }
        let before = corners;
        let count = n;
        n = 0;
        // In the order of draw.rs: it decides how the result is cut into
        // triangles, and with that how a texture lies on them.
        for j in 0..count {
            let i = if j == 0 { count - 1 } else { j - 1 };
            if (d[i] >= 0.0) != (d[j] >= 0.0) {
                // From the inner corner: both faces at an edge get the same.
                let (a, b) = if d[i] >= 0.0 { (i, j) } else { (j, i) };
                let t = d[a] / (d[a] - d[b]);
                corners[n] = core::array::from_fn(|m| madd(before[a][m], before[b][m] - before[a][m], t));
                n += 1;
            }
            if d[j] >= 0.0 {
                corners[n] = before[j];
                n += 1;
            }
            if n >= 8 {
                return None;
            }
        }
        if n < 3 {
            return Some(([((0.0, 0.0, 0.0), (0.0, 0.0)); 9], 0));
        }
    }
    let mut out = [((0.0, 0.0, 0.0), (0.0, 0.0)); 9];
    for (o, c) in out.iter_mut().zip(&corners[..n]) {
        let r = 1.0 / (c[4] - way.shift[1]);
        let z = c[3] / c[4];
        let p = (madd(way.mid[0], c[1] * r, way.half[0]), madd(way.mid[1], c[2] * r, -way.half[1]), z);
        if !(p.0.abs() < FAR && p.1.abs() < FAR && p.2.abs() < 1.001) {
            return None;
        }
        *o = (p, (c[5], c[6]));
    }
    Some((out, n))
}

/// Draws the faces from `face` on. Returns the number of a face that the
/// general way has to draw, or the number of faces when all are done.
pub(crate) fn faces(c: &mut Canvas3d, mesh: &Mesh, face: usize) -> Result<usize, &'static str> {
    let n = mesh.positions.len() / 3;
    let count = mesh.indices.map_or(n, <[i32]>::len) / 3;
    let light = mesh.shading.map(|s| {
        let d = *rc_ref!(&s.direction);
        let k = 1.0 / (d.x * d.x + d.y * d.y + d.z * d.z).sqrt();
        [-d.x * k, -d.y * k, -d.z * k]
    });
    let palette = c.target.palette;
    let mut flat = [[0; 2]; LUTS];
    if mesh.texture.is_none() {
        for (level, flat) in flat.iter_mut().enumerate() {
            let pair = match mesh.shading {
                Some(s) if s.palette_size() > 0 => s.get(mesh.col.clamp(0, s.palette_size() as i32 - 1) as usize, level),
                Some(_) => (mesh.col.max(0), mesh.col.max(0)),
                None => (mesh.col, mesh.col),
            };
            *flat = [palette[pair.0 as u8 as usize], palette[pair.1 as u8 as usize]];
        }
    }
    let mut job = c.job(mesh.texture.as_ref(), &flat);
    job.positions = mesh.positions.as_ptr();
    job.n = n as u32;
    job.indices = mesh.indices.map_or(core::ptr::null(), <[i32]>::as_ptr);
    job.count = count as u32;
    if let Some(normals) = mesh.normals.filter(|n| n.len() >= count * 3) {
        job.normals = normals.as_ptr();
    }
    if mesh.normals.is_none_or(|n| n.len() >= count * 3) {
        job.normal_mat = mesh.normal_mat.map_or(core::ptr::null(), |m| m.data.as_ptr().cast());
    } // (else the general way)
    if mesh.texture.is_some() {
        let uvs = mesh.uvs.unwrap();
        assert!(uvs.len() >= n * 2);
        job.uvs = uvs.as_ptr();
    }
    job.cull = if mesh.cull == CULL_NONE { 0 } else { mesh.cull };
    job.lit = i32::from(light.is_some());
    job.light = light.unwrap_or_default();
    job.first = unsafe { *core::ptr::addr_of!(FIRST) };
    job.face = face as u32;
    let mut work = Work { job, positions: mesh.positions, shading: mesh.shading, palette };
    // SAFETY: what the job points at is there until the end, and is as large
    // as it says.
    match unsafe { pyxel_tri_faces(core::ptr::addr_of_mut!(work).cast()) } {
        0 => Ok(count),
        1 => Ok(work.job.face as usize),
        _ => Err("indices must be within vertex range"),
    }
}

/// Is this drawing one for `faces`?
pub(crate) fn can_draw(ctx: &DrawContext, state: &DrawState) -> bool {
    let target = rc_ref!(&ctx.target);
    ctx.frozen_styles.is_empty()
        && ctx.dither_alpha > 0.0
        && target.canvas.alpha >= 1.0
        && !target.tracks_triangle(ctx.clip)
        && ctx.clip.left <= ctx.clip.right
        && ctx.clip.top <= ctx.clip.bottom
        && !(state.shaded && state.shading.is_some_and(|s| {
            let d = *rc_ref!(&s.direction);
            !(1e-30..1e30).contains(&(d.x * d.x + d.y * d.y + d.z * d.z))
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws one triangle
    fn any_triangle(c: &mut Canvas3d, p: &[Point; 3], area: f32, uv: &[(f32, f32); 3], flat: (u8, u8), texture: Option<&Texture>, level: usize) {
        let palette = c.target.palette;
        let flat = [[palette[flat.0 as usize], palette[flat.1 as usize]]; LUTS];
        let job = c.job(texture, &flat);
        let mut work = Work { job, positions: &[], shading: texture.and_then(|t| t.shading), palette };
        unsafe { pyxel_tri_draw(core::ptr::addr_of_mut!(work).cast(), p.map(<[f32; 3]>::from).as_ptr(), uv.map(<[f32; 2]>::from).as_ptr(), area, level as i32) };
    }
    use crate::cube::raster::{dither_pick, rasterize_textured_triangle, rasterize_triangle};

    // Random triangles, drawn in both ways over each other.
    #[test]
    fn same_pixels_as_the_general_way() {
        let mut seed = 12345u32;
        let mut r = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            (seed >> 8) as f32 / 16_777_216.0
        };
        let texture = Image::try_new(64, 32).unwrap();
        for (i, d) in rc_mut!(texture).canvas.data.iter_mut().enumerate() {
            *d = (i * 7 % 64) as u8;
        }
        let texture = rc_ref!(texture);
        let palette: Vec<u32> = (0..64).map(|i| i * 0x04_03_01).collect();
        let shading = Shading::new(&palette);
        let shading = rc_ref!(shading);
        let (w, h) = (160i32, 120i32);
        let clip = ClipRect { left: 0, top: 0, right: w - 1, bottom: h - 1 };
        let (a, b) = (Image::try_new(160, 120).unwrap(), Image::try_new(160, 120).unwrap());
        let (mut a, mut b) = (rc_mut!(a), rc_mut!(b));
        depth::set_range(0.1, 100.0, false);
        let (mut da, mut db) = (vec![depth::FAR; 160 * 120], vec![depth::FAR; 160 * 120]);
        let (mut drawn, mut covered, mut other, mut worst, mut texel) = (0u64, 0u64, 0u64, 0.0f32, 0u64);
        for n in 0..400_000 {
            let size = [3.0, 12.0, 60.0, 200.0, 2000.0][n % 5];
            let (cx, cy) = (r() * w as f32, r() * h as f32);
            let whole = n % 11 == 0; // corners on the raster: shared edges, level edges
            let mut point = || {
                let (x, y) = (cx + (r() - 0.5) * size, cy + (r() - 0.5) * size);
                let z = r() * 1.8 - 0.9;
                if whole { ((x * 2.0).round() / 2.0, (y * 2.0).round() / 2.0, z) } else { (x, y, z) }
            };
            let p = [point(), point(), point()];
            let alpha = if n % 7 == 0 { 0.4 } else { 1.0 };
            let test = n % 3 != 0;
            if !test {
                da.fill(depth::FAR);
                db.fill(depth::FAR);
                a.canvas.data.fill(255);
                b.canvas.data.fill(255);
            } else {
                db.copy_from_slice(&da);
                b.canvas.data.copy_from_slice(&a.canvas.data);
            }
            let before = da.clone();
            if n % 2 == 0 {
                rasterize_triangle(&mut a, &mut da, 160, p[0], p[1], p[2], 3, 9, clip, alpha, test, true);
                let mut c = Canvas3d { target: &mut b, depth: &mut db, depth_w: 160, clip, dither_alpha: alpha, depth_test: test, depth_write: true };
                let area = edge_function((p[0].0, p[0].1), (p[1].0, p[1].1), (p[2].0, p[2].1));
                any_triangle(&mut c, &p, area, &[(0.0, 0.0); 3], (3, 9), None, 0);
            } else {
                let uv = [(r(), r()), (r(), r()), (r(), r())];
                let key = (n % 4 == 1).then_some(21);
                let level = n % 8;
                let sampler = |u: f32, v: f32, x: i32, y: i32| {
                    let (tx, ty) = (((u * 64.0) as i32).clamp(0, 63), ((v * 32.0) as i32).clamp(0, 31));
                    let t = i32::from(texture.canvas.read_data(tx as usize, ty as usize));
                    let (p, s) = shading.get(t as usize, level);
                    key.is_none_or(|k| t != k).then_some(i32::from(dither_pick(p, s, x, y)))
                };
                rasterize_textured_triangle(&mut a, &mut da, 160, p[0], p[1], p[2], uv[0], uv[1], uv[2], sampler, clip, alpha, test, true);
                let t = Texture { image: &texture, colkey: key, shading: Some(&shading) };
                let mut c = Canvas3d { target: &mut b, depth: &mut db, depth_w: 160, clip, dither_alpha: alpha, depth_test: test, depth_write: true };
                let area = edge_function((p[0].0, p[0].1), (p[1].0, p[1].1), (p[2].0, p[2].1));
                any_triangle(&mut c, &p, area, &uv, (0, 0), Some(&t), level);
            }
            for i in 0..da.len() {
                let (ca, cb) = (da[i] != before[i], db[i] != before[i]);
                covered += u64::from(ca);
                if ca != cb {
                    other += 1;
                    if !test && other < 5 {
                        println!("triangle {n}: pixel {} {} of {p:?}", i % 160, i / 160);
                    }
                } else if ca {
                    worst = worst.max((da[i] as f32 - db[i] as f32).abs());
                    texel += u64::from(a.canvas.data[i] != b.canvas.data[i]);
                }
            }
            drawn += 1;
        }
        println!("{drawn} triangles, {covered} pixels: {other} drawn by one only, {texel} with another colour, depth differs by up to {worst}");
    }
}
