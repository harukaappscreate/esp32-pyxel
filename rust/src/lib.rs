// C ABI around Pyxel's Rust core for the M5Stack Tab5 firmware.
// The C side (or a MicroPython module) calls these; hardware access goes the
// other way through the `pyxel_port_*` functions in pyxel-core's esp platform.

#![feature(optimize_attribute)]

mod cube;
mod more;
mod objects;
mod phys;

use std::ffi::{c_char, CStr};

use pyxel::{Pyxel, PyxelCallback};

pub(crate) fn cstr<'a>(s: *const c_char) -> &'a str {
    if s.is_null() {
        return "";
    }
    unsafe { CStr::from_ptr(s) }.to_str().unwrap_or("")
}

#[no_mangle]
pub extern "C" fn pyxel_c_init(width: u32, height: u32, title: *const c_char, fps: u32) -> bool {
    let title = cstr(title);
    let fps = if fps == 0 { None } else { Some(fps) };
    match pyxel::init(width, height, Some(title), fps, None, None, None, Some(0), None) {
        Ok(()) => true,
        Err(err) => {
            println!("pyxel init error: {err}");
            false
        }
    }
}

/// Start Pyxel again in the same boot (after pyxel_c_run() has returned):
/// drops all engine state (screen, images, sounds, ...) and runs init again.
/// The board (panel, touch, codec) stays as it is.
#[no_mangle]
pub extern "C" fn pyxel_c_reinit(width: u32, height: u32, title: *const c_char, fps: u32) -> bool {
    pyxel::reset_statics();
    pyxel_c_init(width, height, title, fps)
}

#[no_mangle]
pub extern "C" fn pyxel_c_cls(col: u8) {
    pyxel::pyxel().clear(col);
}
#[no_mangle]
pub extern "C" fn pyxel_c_pset(x: f32, y: f32, col: u8) {
    pyxel::pyxel().set_pixel(x, y, col);
}
#[no_mangle]
pub extern "C" fn pyxel_c_line(x1: f32, y1: f32, x2: f32, y2: f32, col: u8) {
    pyxel::pyxel().draw_line(x1, y1, x2, y2, col);
}
#[no_mangle]
pub extern "C" fn pyxel_c_rect(x: f32, y: f32, w: f32, h: f32, col: u8) {
    pyxel::pyxel().draw_rect(x, y, w, h, col);
}
#[no_mangle]
pub extern "C" fn pyxel_c_rectb(x: f32, y: f32, w: f32, h: f32, col: u8) {
    pyxel::pyxel().draw_rect_border(x, y, w, h, col);
}
#[no_mangle]
pub extern "C" fn pyxel_c_circ(x: f32, y: f32, r: f32, col: u8) {
    pyxel::pyxel().draw_circle(x, y, r, col);
}
#[no_mangle]
pub extern "C" fn pyxel_c_circb(x: f32, y: f32, r: f32, col: u8) {
    pyxel::pyxel().draw_circle_border(x, y, r, col);
}
#[no_mangle]
pub extern "C" fn pyxel_c_tri(x1: f32, y1: f32, x2: f32, y2: f32, x3: f32, y3: f32, col: u8) {
    pyxel::pyxel().draw_triangle(x1, y1, x2, y2, x3, y3, col);
}
#[no_mangle]
pub extern "C" fn pyxel_c_text(x: f32, y: f32, s: *const c_char, col: u8) {
    pyxel::pyxel().draw_text(x, y, cstr(s), col, None);
}
#[no_mangle]
pub extern "C" fn pyxel_c_btn(key: u32) -> bool {
    pyxel::pyxel().is_button_down(key)
}
#[no_mangle]
pub extern "C" fn pyxel_c_btnp(key: u32) -> bool {
    pyxel::pyxel().is_button_pressed(key, None, None)
}
#[no_mangle]
pub extern "C" fn pyxel_c_mouse_x() -> i32 {
    *pyxel::mouse_x()
}
#[no_mangle]
pub extern "C" fn pyxel_c_mouse_y() -> i32 {
    *pyxel::mouse_y()
}
#[no_mangle]
pub extern "C" fn pyxel_c_frame_count() -> u32 {
    *pyxel::frame_count()
}
#[no_mangle]
pub extern "C" fn pyxel_c_flip() {
    Pyxel::flip_screen();
}

// update()/draw() callbacks for pyxel.run() from C (or MicroPython).
pub type CCallback = extern "C" fn(*mut core::ffi::c_void);

struct CApp {
    update: CCallback,
    draw: CCallback,
    ctx: *mut core::ffi::c_void,
}

impl PyxelCallback for CApp {
    fn update(&mut self) {
        (self.update)(self.ctx);
    }
    fn draw(&mut self) {
        (self.draw)(self.ctx);
    }
}

#[no_mangle]
pub extern "C" fn pyxel_c_run(update: CCallback, draw: CCallback, ctx: *mut core::ffi::c_void) {
    Pyxel::run(CApp { update, draw, ctx });
}

#[no_mangle]
pub extern "C" fn pyxel_c_quit() {
    Pyxel::quit();
}

#[no_mangle]
pub extern "C" fn pyxel_c_mouse_button_left() -> u32 {
    pyxel::MOUSE_BUTTON_LEFT
}

// Sound

#[no_mangle]
pub extern "C" fn pyxel_c_play_mml(ch: u32, mml: *const c_char, should_loop: bool) -> bool {
    match pyxel::pyxel().play_mml(ch, cstr(mml), None, should_loop, false) {
        Ok(()) => true,
        Err(err) => {
            println!("play_mml error: {err}");
            false
        }
    }
}

#[no_mangle]
pub extern "C" fn pyxel_c_stop(ch: i32) {
    let pyxel = pyxel::pyxel();
    if ch < 0 {
        pyxel.stop_all_channels();
    } else {
        pyxel.stop_channel(ch as u32);
    }
}

// ---------------------------------------------------------------------------
// More of the Pyxel API, for the MicroPython `pyxel` module.
// Index arguments are checked here: an out-of-range index would panic, and a
// panic aborts the whole firmware.
// ---------------------------------------------------------------------------

fn opt_col(c: i32) -> Option<u8> {
    if c < 0 {
        None
    } else {
        Some(c as u8)
    }
}

pub(crate) fn report<T>(what: &str, r: Result<T, String>) -> bool {
    match r {
        Ok(_) => true,
        Err(err) => {
            set_last_error(&format!("{what}: {err}"));
            false
        }
    }
}

thread_local! {
    static LAST_ERROR: std::cell::RefCell<std::ffi::CString> =
        std::cell::RefCell::new(std::ffi::CString::default());
}

pub(crate) fn set_last_error(msg: &str) {
    let c = std::ffi::CString::new(msg.replace('\0', " ")).unwrap_or_default();
    LAST_ERROR.with(|e| *e.borrow_mut() = c);
}

/// Message of the last failed call (valid until the next failure).
#[no_mangle]
pub extern "C" fn pyxel_c_last_error() -> *const c_char {
    LAST_ERROR.with(|e| e.borrow().as_ptr())
}

#[no_mangle]
pub extern "C" fn pyxel_c_width() -> u32 {
    *pyxel::width()
}
#[no_mangle]
pub extern "C" fn pyxel_c_height() -> u32 {
    *pyxel::height()
}

#[no_mangle]
pub extern "C" fn pyxel_c_pget(x: f32, y: f32) -> u8 {
    pyxel::pyxel().pixel(x, y)
}
#[no_mangle]
pub extern "C" fn pyxel_c_elli(x: f32, y: f32, w: f32, h: f32, col: u8) {
    pyxel::pyxel().draw_ellipse(x, y, w, h, col);
}
#[no_mangle]
pub extern "C" fn pyxel_c_ellib(x: f32, y: f32, w: f32, h: f32, col: u8) {
    pyxel::pyxel().draw_ellipse_border(x, y, w, h, col);
}
#[no_mangle]
pub extern "C" fn pyxel_c_trib(x1: f32, y1: f32, x2: f32, y2: f32, x3: f32, y3: f32, col: u8) {
    pyxel::pyxel().draw_triangle_border(x1, y1, x2, y2, x3, y3, col);
}
#[no_mangle]
pub extern "C" fn pyxel_c_fill(x: f32, y: f32, col: u8) {
    pyxel::pyxel().flood_fill(x, y, col);
}
/// camera(): reset when `reset` is true.
#[no_mangle]
pub extern "C" fn pyxel_c_camera(x: f32, y: f32, reset: bool) {
    if reset {
        pyxel::pyxel().reset_camera();
    } else {
        pyxel::pyxel().set_camera(x, y);
    }
}
#[no_mangle]
pub extern "C" fn pyxel_c_clip(x: f32, y: f32, w: f32, h: f32, reset: bool) {
    if reset {
        pyxel::pyxel().reset_clip_rect();
    } else {
        pyxel::pyxel().set_clip_rect(x, y, w, h);
    }
}
/// pal(): reset when `reset` is true.
#[no_mangle]
pub extern "C" fn pyxel_c_pal(src: u8, dst: u8, reset: bool) {
    if reset {
        pyxel::pyxel().reset_color_map();
    } else {
        pyxel::pyxel().map_color(src, dst);
    }
}
#[no_mangle]
pub extern "C" fn pyxel_c_dither(alpha: f32) {
    pyxel::pyxel().set_dithering(alpha);
}

#[no_mangle]
pub extern "C" fn pyxel_c_num_images() -> u32 {
    pyxel::images().len() as u32
}
#[no_mangle]
pub extern "C" fn pyxel_c_num_tilemaps() -> u32 {
    pyxel::tilemaps().len() as u32
}

/// blt(x, y, img, u, v, w, h, colkey<0: none, rotate, scale)
#[no_mangle]
pub extern "C" fn pyxel_c_blt(
    x: f32, y: f32, img: u32, u: f32, v: f32, w: f32, h: f32, colkey: i32, rotate: f32, scale: f32,
) -> bool {
    let rot = if rotate == 0.0 { None } else { Some(rotate) };
    let sc = if scale == 1.0 { None } else { Some(scale) };
    let Some(src) = get_image(img) else {
        set_last_error("image index out of range");
        return false;
    };
    pyxel::screen().borrow_mut().draw_image(x, y, &src, u, v, w, h, opt_col(colkey), rot, sc);
    true
}

#[no_mangle]
pub extern "C" fn pyxel_c_bltm(
    x: f32, y: f32, tm: u32, u: f32, v: f32, w: f32, h: f32, colkey: i32, rotate: f32, scale: f32,
) -> bool {
    let Some(src) = objects::tilemap(tm) else {
        set_last_error("tilemap index out of range");
        return false;
    };
    let rot = if rotate == 0.0 { None } else { Some(rotate) };
    let sc = if scale == 1.0 { None } else { Some(scale) };
    pyxel::screen().borrow_mut().draw_tilemap(x, y, &src, u, v, w, h, opt_col(colkey), rot, sc);
    true
}

/// images[img].set(x, y, rows): rows are hex strings like "0123".
#[no_mangle]
pub extern "C" fn pyxel_c_image_set(img: u32, x: i32, y: i32, rows: *const *const c_char, n: u32) -> bool {
    let Some(image) = get_image(img) else {
        set_last_error("image index out of range");
        return false;
    };
    let rows: Vec<&str> = (0..n as usize).map(|i| cstr(unsafe { *rows.add(i) })).collect();
    let r = image.borrow_mut().set(x, y, &rows);
    report("image.set", r)
}

#[no_mangle]
pub extern "C" fn pyxel_c_image_pget(img: u32, x: f32, y: f32) -> i32 {
    let Some(image) = get_image(img) else {
        return -1;
    };
    let v = image.borrow().pixel(x, y);
    v as i32
}

#[no_mangle]
pub extern "C" fn pyxel_c_image_pset(img: u32, x: f32, y: f32, col: u8) {
    if let Some(image) = get_image(img) {
        image.borrow_mut().set_pixel(x, y, col);
    }
}

/// tilemaps[tm].pset / pget: tiles are (tile_x, tile_y) pairs.
#[no_mangle]
pub extern "C" fn pyxel_c_tilemap_pget(tm: u32, x: f32, y: f32, tx: *mut i32, ty: *mut i32) -> bool {
    let Some(t) = objects::tilemap(tm) else { return false };
    let (a, b) = t.borrow().tile(x, y);
    unsafe {
        *tx = a as i32;
        *ty = b as i32;
    }
    true
}

#[no_mangle]
pub extern "C" fn pyxel_c_tilemap_pset(tm: u32, x: f32, y: f32, tx: i32, ty: i32) {
    if let Some(t) = objects::tilemap(tm) {
        t.borrow_mut().set_tile(x, y, (tx as _, ty as _));
    }
}

/// load(path): a .pyxres file (absolute path).
#[no_mangle]
pub extern "C" fn pyxel_c_load(
    path: *const c_char, excl_images: bool, excl_tilemaps: bool, excl_sounds: bool, excl_musics: bool,
) -> bool {
    let r = pyxel::pyxel().load_resource(
        cstr(path),
        Some(excl_images),
        Some(excl_tilemaps),
        Some(excl_sounds),
        Some(excl_musics),
    );
    report("load", r)
}

#[no_mangle]
pub extern "C" fn pyxel_c_num_colors() -> u32 {
    pyxel::colors().len() as u32
}
#[no_mangle]
pub extern "C" fn pyxel_c_get_color(i: u32) -> u32 {
    pyxel::colors().get(i as usize).copied().unwrap_or(0)
}
#[no_mangle]
pub extern "C" fn pyxel_c_set_color(i: u32, rgb: u32) {
    if let Some(c) = pyxel::colors().get_mut(i as usize) {
        *c = rgb & 0xFF_FFFF;
    }
}

// Input

#[no_mangle]
pub extern "C" fn pyxel_c_btnp_ex(key: u32, hold: i32, repeat: i32) -> bool {
    let hold = if hold > 0 { Some(hold as u32) } else { None };
    let repeat = if repeat > 0 { Some(repeat as u32) } else { None };
    pyxel::pyxel().is_button_pressed(key, hold, repeat)
}
#[no_mangle]
pub extern "C" fn pyxel_c_btnr(key: u32) -> bool {
    pyxel::pyxel().is_button_released(key)
}

// Sound

#[no_mangle]
pub extern "C" fn pyxel_c_num_sounds() -> u32 {
    pyxel::sounds().len() as u32
}
#[no_mangle]
pub extern "C" fn pyxel_c_num_musics() -> u32 {
    pyxel::musics().len() as u32
}
#[no_mangle]
pub extern "C" fn pyxel_c_num_channels() -> u32 {
    pyxel::channels().len() as u32
}

#[no_mangle]
pub extern "C" fn pyxel_c_sound_set(
    snd: u32, notes: *const c_char, tones: *const c_char, volumes: *const c_char, effects: *const c_char,
    speed: u32,
) -> bool {
    let Some(s) = objects::sound(snd) else { return false };
    let r = s
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .set(cstr(notes), cstr(tones), cstr(volumes), cstr(effects), speed.min(u16::MAX as u32) as u16);
    report("sound.set", r)
}

#[no_mangle]
pub extern "C" fn pyxel_c_sound_mml(snd: u32, code: *const c_char) -> bool {
    let Some(s) = objects::sound(snd) else { return false };
    let r = s.lock().unwrap_or_else(std::sync::PoisonError::into_inner).set_mml(cstr(code));
    report("sound.mml", r)
}

/// play(ch, [snd, ...], loop, resume)
#[no_mangle]
pub extern "C" fn pyxel_c_play(ch: u32, seq: *const u32, n: u32, should_loop: bool, resume: bool) -> bool {
    if ch >= pyxel_c_num_channels() {
        set_last_error("channel index out of range");
        return false;
    }
    let seq: Vec<u32> = (0..n as usize).map(|i| unsafe { *seq.add(i) }).collect();
    let ns = pyxel_c_num_sounds();
    if seq.iter().any(|&s| s >= ns) {
        set_last_error("sound index out of range");
        return false;
    }
    let r = pyxel::pyxel().play(ch, &seq, None, should_loop, resume);
    report("play", r)
}

#[no_mangle]
pub extern "C" fn pyxel_c_playm(msc: u32, should_loop: bool) -> bool {
    if msc >= pyxel_c_num_musics() {
        set_last_error("music index out of range");
        return false;
    }
    let r = pyxel::pyxel().play_music(msc, None, should_loop);
    report("playm", r)
}

/// musics[msc].set(seq0, seq1, ...): `lens[i]` sounds for channel i, all in `data`.
#[no_mangle]
pub extern "C" fn pyxel_c_music_set(msc: u32, data: *const u32, lens: *const u32, nseq: u32) -> bool {
    if msc >= pyxel_c_num_musics() {
        set_last_error("music index out of range");
        return false;
    }
    let mut seqs = Vec::new();
    let mut k = 0usize;
    for i in 0..nseq as usize {
        let len = unsafe { *lens.add(i) } as usize;
        seqs.push((0..len).map(|j| unsafe { *data.add(k + j) }).collect::<Vec<u32>>());
        k += len;
    }
    let m = pyxel::musics()[msc as usize].clone();
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner).set(seqs);
    true
}

/// Is the channel playing? (play_pos() is not None)
#[no_mangle]
pub extern "C" fn pyxel_c_play_pos(ch: u32, snd: *mut u32, sec: *mut f32) -> bool {
    if ch >= pyxel_c_num_channels() {
        return false;
    }
    match pyxel::pyxel().play_position(ch) {
        Some((s, t)) => {
            unsafe {
                *snd = s;
                *sec = t;
            }
            true
        }
        None => false,
    }
}

/// images[img].load(x, y, path): a png/gif/jpeg/bmp file (absolute path).
#[no_mangle]
pub extern "C" fn pyxel_c_image_load(img: u32, x: i32, y: i32, path: *const c_char, incl_colors: bool) -> bool {
    let Some(image) = get_image(img) else {
        set_last_error("image index out of range");
        return false;
    };
    let r = image.borrow_mut().load(x, y, cstr(path), Some(incl_colors));
    report("image.load", r)
}

// Standalone images (pyxel.Image(w, h) / Image.from_image): handles from
// EXTRA_IMAGE_BASE up; handles below the bank count are pyxel.images[i].
pub(crate) const EXTRA_IMAGE_BASE: u32 = objects::BASE;
/// pyxel.screen, .cursor and .font
const SCREEN: u32 = objects::BASE - 3;

thread_local! {
    static EXTRA_IMAGES: std::cell::RefCell<Vec<Option<pyxel::RcImage>>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

pub(crate) fn get_image(idx: u32) -> Option<pyxel::RcImage> {
    if idx < pyxel_c_num_images() {
        return Some(pyxel::images()[idx as usize].clone());
    }
    if idx < EXTRA_IMAGE_BASE {
        return match idx {
            SCREEN => Some(pyxel::screen().clone()),
            0xfffe => Some(pyxel::cursor_image().clone()),
            0xffff => Some(pyxel::font_image().clone()),
            _ => None,
        };
    }
    EXTRA_IMAGES.with(|e| e.borrow().get((idx - EXTRA_IMAGE_BASE) as usize).cloned().flatten())
}

/// The handle of `img` if it is already registered (same Rc), else a new one.
/// GLB textures shared by several parts get one handle.
pub(crate) fn find_or_add_image(img: pyxel::RcImage) -> i32 {
    let found = EXTRA_IMAGES.with(|e| {
        e.borrow()
            .iter()
            .position(|x| x.as_ref().is_some_and(|x| std::rc::Rc::ptr_eq(x, &img)))
    });
    match found {
        Some(i) => (i as u32 + EXTRA_IMAGE_BASE) as i32,
        None => add_image(img),
    }
}

fn add_image(img: pyxel::RcImage) -> i32 {
    EXTRA_IMAGES.with(|e| {
        let mut e = e.borrow_mut();
        let slot = match e.iter().position(Option::is_none) {
            Some(i) => {
                e[i] = Some(img);
                i
            }
            None => {
                e.push(Some(img));
                e.len() - 1
            }
        };
        (slot as u32 + EXTRA_IMAGE_BASE) as i32
    })
}

/// New blank image; returns its handle (or -1).
#[no_mangle]
pub extern "C" fn pyxel_c_image_new(w: u32, h: u32) -> i32 {
    match pyxel::Image::try_new(w, h) {
        Ok(img) => add_image(img),
        Err(e) => {
            set_last_error(&e);
            -1
        }
    }
}

/// Image.from_image(path): returns its handle (or -1).
#[no_mangle]
pub extern "C" fn pyxel_c_image_from_file(path: *const c_char, incl_colors: bool) -> i32 {
    match pyxel::Image::from_image(cstr(path), Some(incl_colors)) {
        Ok(img) => add_image(img),
        Err(e) => {
            set_last_error(&e);
            -1
        }
    }
}

#[no_mangle]
pub extern "C" fn pyxel_c_image_free(idx: u32) {
    if idx >= EXTRA_IMAGE_BASE {
        EXTRA_IMAGES.with(|e| {
            if let Some(slot) = e.borrow_mut().get_mut((idx - EXTRA_IMAGE_BASE) as usize) {
                *slot = None;
            }
        });
    }
}

#[no_mangle]
pub extern "C" fn pyxel_c_image_size(idx: u32, w: *mut u32, h: *mut u32) -> bool {
    let Some(img) = get_image(idx) else { return false };
    let i = img.borrow();
    unsafe {
        *w = i.width();
        *h = i.height();
    }
    true
}

/// All objects of a game, when it has ended.
pub(crate) fn release_objects() {
    EXTRA_IMAGES.with(|e| e.borrow_mut().clear());
    objects::reset();
    cube::reset();
}
