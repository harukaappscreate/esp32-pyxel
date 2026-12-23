// Pyxel's objects for Python: tilemaps, sounds, music, channels, tones and
// fonts that a program makes, and what can be done with them.
// Copyright (c) 2026 haruka_apps. MIT License.
//
// An object is a number: below BASE its place in pyxel.tilemaps, .sounds...,
// from there up one of the objects kept here until Python has no use for it.

use std::cell::RefCell;
use std::ffi::{c_char, CString};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::LocalKey;

use pyxel::{AudioLock, ImageSource, Pyxel, RcChannel, RcFont, RcMusic, RcSound, RcTilemap, RcTone};

use crate::{cstr, find_or_add_image, get_image, report, set_last_error};

pub(crate) const BASE: u32 = 0x10000;

type Pool<T> = RefCell<Vec<Option<T>>>;
type PoolKey<T> = &'static LocalKey<Pool<T>>;

thread_local! {
    static TILEMAPS: Pool<RcTilemap> = const { RefCell::new(Vec::new()) };
    static SOUNDS: Pool<RcSound> = const { RefCell::new(Vec::new()) };
    static MUSICS: Pool<RcMusic> = const { RefCell::new(Vec::new()) };
    static CHANNELS: Pool<RcChannel> = const { RefCell::new(Vec::new()) };
    static TONES: Pool<RcTone> = const { RefCell::new(Vec::new()) };
    static FONTS: Pool<RcFont> = const { RefCell::new(Vec::new()) };
    static TEXT: RefCell<CString> = RefCell::new(CString::default());
}

// What an object is (the same numbers as in modmore.c; 0 is an image).
const TILEMAP: u32 = 4;
const SOUND: u32 = 5;
const MUSIC: u32 = 6;
const CHANNEL: u32 = 7;
const TONE: u32 = 8;
const FONT: u32 = 9;

fn add<T>(pool: PoolKey<T>, v: T) -> i32 {
    pool.with(|p| {
        let mut p = p.borrow_mut();
        let i = p.iter().position(Option::is_none).unwrap_or_else(|| {
            p.push(None);
            p.len() - 1
        });
        p[i] = Some(v);
        (i as u32 + BASE) as i32
    })
}

fn get<T: Clone>(pool: PoolKey<T>, bank: &[T], h: u32) -> Option<T> {
    let v = if h < BASE {
        bank.get(h as usize).cloned()
    } else {
        pool.with(|p| p.borrow().get((h - BASE) as usize).cloned().flatten())
    };
    if v.is_none() {
        set_last_error("index out of range");
    }
    v
}

fn drop_one<T>(pool: PoolKey<T>, h: u32) {
    if h >= BASE {
        // (Dropped after the pool is free again.)
        let _old = pool.with(|p| p.borrow_mut().get_mut((h - BASE) as usize).and_then(Option::take));
    }
}

/// All objects of a game, when it has ended.
pub(crate) fn reset() {
    TILEMAPS.with(|p| p.borrow_mut().clear());
    SOUNDS.with(|p| p.borrow_mut().clear());
    MUSICS.with(|p| p.borrow_mut().clear());
    CHANNELS.with(|p| p.borrow_mut().clear());
    TONES.with(|p| p.borrow_mut().clear());
    FONTS.with(|p| p.borrow_mut().clear());
}

pub(crate) fn tilemap(h: u32) -> Option<RcTilemap> {
    get(&TILEMAPS, &pyxel::tilemaps(), h)
}
pub(crate) fn sound(h: u32) -> Option<RcSound> {
    get(&SOUNDS, &pyxel::sounds(), h)
}
fn music(h: u32) -> Option<RcMusic> {
    get(&MUSICS, &pyxel::musics(), h)
}
fn channel(h: u32) -> Option<RcChannel> {
    get(&CHANNELS, &pyxel::channels(), h)
}
fn tone(h: u32) -> Option<RcTone> {
    get(&TONES, &pyxel::tones(), h)
}
pub(crate) fn font(h: u32) -> Option<RcFont> {
    get(&FONTS, &[], h)
}

pub(crate) fn lock<T>(m: &Arc<Mutex<T>>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// An image for a tilemap: a number stays one, as in Pyxel.
fn source(img: u32) -> Option<ImageSource> {
    let image = get_image(img)?;
    Some(if img < BASE { ImageSource::Index(img) } else { ImageSource::Image(image) })
}

// Making objects, and the lists of them

#[no_mangle]
pub extern "C" fn pyxel_c_obj_new(kind: u32, a: u32, b: u32, img: u32) -> i32 {
    match kind {
        TILEMAP => {
            let Some(src) = source(img) else {
                set_last_error("image index out of range");
                return -1;
            };
            match pyxel::Tilemap::try_new(a, b, src) {
                Ok(t) => add(&TILEMAPS, t),
                Err(e) => {
                    set_last_error(&e);
                    -1
                }
            }
        }
        SOUND => add(&SOUNDS, pyxel::Sound::new()),
        MUSIC => add(&MUSICS, pyxel::Music::new()),
        CHANNEL => add(&CHANNELS, pyxel::Channel::new()),
        TONE => add(&TONES, pyxel::Tone::new()),
        _ => -1,
    }
}

/// From a file: a layer of a map of Tiled, a font in a size.
#[no_mangle]
pub extern "C" fn pyxel_c_obj_open(kind: u32, path: *const c_char, number: f32) -> i32 {
    let r = if kind == TILEMAP {
        pyxel::Tilemap::from_tmx(cstr(path), number as u32).map(|t| add(&TILEMAPS, t))
    } else {
        pyxel::Font::new(cstr(path), Some(number)).map(|f| add(&FONTS, f))
    };
    r.unwrap_or_else(|e| {
        set_last_error(&e);
        -1
    })
}

#[no_mangle]
pub extern "C" fn pyxel_c_obj_free(kind: u32, h: u32) {
    match kind {
        TILEMAP => drop_one(&TILEMAPS, h),
        SOUND => drop_one(&SOUNDS, h),
        MUSIC => drop_one(&MUSICS, h),
        CHANNEL => drop_one(&CHANNELS, h),
        TONE => drop_one(&TONES, h),
        FONT => drop_one(&FONTS, h),
        _ => {}
    }
}

/// A number for an object of one of the lists that stays right when the list
/// changes.
#[no_mangle]
pub extern "C" fn pyxel_c_obj_pin(kind: u32, h: u32) -> i32 {
    fn pin<T>(pool: PoolKey<T>, v: Option<T>) -> i32 {
        v.map_or(-1, |v| add(pool, v))
    }
    match kind {
        0 => get_image(h).map_or(-1, find_or_add_image),
        TILEMAP => pin(&TILEMAPS, tilemap(h)),
        SOUND => pin(&SOUNDS, sound(h)),
        MUSIC => pin(&MUSICS, music(h)),
        CHANNEL => pin(&CHANNELS, channel(h)),
        TONE => pin(&TONES, tone(h)),
        _ => -1,
    }
}

/// pyxel.images (kind 0), .tilemaps, .sounds, .musics, .channels or .tones is
/// these from now on.
#[no_mangle]
pub unsafe extern "C" fn pyxel_c_bank_set(kind: u32, handles: *const u32, n: u32) -> bool {
    let _lock = AudioLock::lock();
    let handles = unsafe { std::slice::from_raw_parts(handles, n as usize) };
    macro_rules! set {
        ($find:ident, $list:ident) => {{
            let Some(all) = handles.iter().map(|&h| $find(h)).collect::<Option<Vec<_>>>() else {
                return false;
            };
            *pyxel::$list() = all;
        }};
    }
    match kind {
        0 => set!(get_image, images),
        TILEMAP => set!(tilemap, tilemaps),
        SOUND => set!(sound, sounds),
        MUSIC => set!(music, musics),
        CHANNEL => set!(channel, channels),
        TONE => set!(tone, tones),
        _ => return false,
    }
    true
}

#[no_mangle]
pub extern "C" fn pyxel_c_bank_len(kind: u32) -> u32 {
    (match kind {
        0 => pyxel::images().len(),
        TILEMAP => pyxel::tilemaps().len(),
        SOUND => pyxel::sounds().len(),
        MUSIC => pyxel::musics().len(),
        CHANNEL => pyxel::channels().len(),
        TONE => pyxel::tones().len(),
        _ => 0,
    }) as u32
}

// Their numbers and lists

/// The number `which` of an object. 0: there is no such object, 1: a float, 2:
/// an integer, 3: None.
#[no_mangle]
pub unsafe extern "C" fn pyxel_c_num_get(kind: u32, h: u32, which: u32, out: *mut f32) -> u32 {
    let _lock = AudioLock::lock();
    fn it(kind: u32, h: u32, which: u32) -> Option<(u32, f32)> {
        Some(match (kind, which) {
            (TILEMAP, 0) => (2, tilemap(h)?.borrow().width() as f32),
            (TILEMAP, 1) => (2, tilemap(h)?.borrow().height() as f32),
            (TILEMAP, _) => match &tilemap(h)?.borrow().imgsrc {
                ImageSource::Index(i) => (2, *i as f32),
                ImageSource::Image(_) => (3, 0.0),
            },
            (SOUND, 0) => (2, lock(&sound(h)?).speed as f32),
            (SOUND, 1) => (2, lock(&sound(h)?).pcm_bytes() as f32),
            (SOUND, _) => match lock(&sound(h)?).total_seconds() {
                Some(t) => (1, t),
                None => (3, 0.0),
            },
            (MUSIC, _) => (2, lock(&music(h)?).seqs.len() as f32),
            (CHANNEL, 0) => (1, lock(&channel(h)?).gain),
            (CHANNEL, _) => (2, lock(&channel(h)?).detune as f32),
            (TONE, 0) => (2, u32::from(lock(&tone(h)?).mode) as f32),
            (TONE, 1) => (2, lock(&tone(h)?).sample_bits as f32),
            (TONE, _) => (1, lock(&tone(h)?).gain),
            _ => return None,
        })
    }
    let Some((what, v)) = it(kind, h, which) else { return 0 };
    unsafe { *out = v };
    what
}

#[no_mangle]
pub extern "C" fn pyxel_c_num_set(kind: u32, h: u32, which: u32, v: f32) -> bool {
    let _lock = AudioLock::lock();
    fn it(kind: u32, h: u32, which: u32, v: f32) -> Option<Result<(), String>> {
        match (kind, which) {
            (TILEMAP, 2) => tilemap(h)?.borrow_mut().imgsrc = source(v as u32)?,
            (SOUND, 0) => {
                let speed = v as pyxel::SoundSpeed;
                if let Err(e) = pyxel::Sound::validate_speed(speed) {
                    return Some(Err(e));
                }
                lock(&sound(h)?).speed = speed;
            }
            (CHANNEL, 0) => lock(&channel(h)?).gain = v,
            (CHANNEL, 1) => lock(&channel(h)?).detune = v as _,
            (TONE, 0) => lock(&tone(h)?).mode = pyxel::ToneMode::from(v as u32),
            (TONE, 1) => {
                if !(1.0..=16.0).contains(&v) {
                    return Some(Err("sample_bits must be between 1 and 16".into()));
                }
                lock(&tone(h)?).sample_bits = v as u32;
            }
            (TONE, 2) => lock(&tone(h)?).gain = v,
            _ => return Some(Err("cannot be changed".into())),
        }
        Some(Ok(()))
    }
    it(kind, h, which, v).is_some_and(|r| report("value", r))
}

/// A list of numbers: writes up to `room` of them, returns how many there are
/// (-1: no such object).
#[no_mangle]
pub unsafe extern "C" fn pyxel_c_list_get(kind: u32, h: u32, which: u32, out: *mut i32, room: u32) -> i32 {
    let _lock = AudioLock::lock();
    unsafe fn give<T: Copy>(v: &[T], out: *mut i32, room: u32, f: impl Fn(T) -> i32) -> i32 {
        for (i, x) in v.iter().take(room as usize).enumerate() {
            unsafe { *out.add(i) = f(*x) };
        }
        v.len() as i32
    }
    let give = |v: &[i32]| unsafe { give(v, out, room, |x| x) };
    fn ints<T: Copy + TryInto<i32>>(v: &[T]) -> Vec<i32> {
        v.iter().map(|&x| x.try_into().unwrap_or(i32::MAX)).collect()
    }
    let r = (|| {
        Some(match kind {
            SOUND => {
                let s = sound(h)?;
                let s = lock(&s);
                match which {
                    0 => ints(&s.notes),
                    1 => ints(&s.tones),
                    2 => ints(&s.volumes),
                    _ => ints(&s.effects),
                }
            }
            MUSIC => ints(lock(&music(h)?).seqs.get(which as usize)?),
            TONE => ints(&lock(&tone(h)?).wavetable),
            _ => return None,
        })
    })();
    r.map_or(-1, |v| give(&v))
}

#[no_mangle]
pub unsafe extern "C" fn pyxel_c_list_set(kind: u32, h: u32, which: u32, v: *const i32, n: u32) -> bool {
    let _lock = AudioLock::lock();
    let v = unsafe { std::slice::from_raw_parts(v, n as usize) };
    fn to<T: TryFrom<i32>>(v: &[i32]) -> Option<Vec<T>> {
        let r: Option<Vec<T>> = v.iter().map(|&x| T::try_from(x).ok()).collect();
        if r.is_none() {
            set_last_error("number out of range");
        }
        r
    }
    (|| {
        match kind {
            SOUND => {
                let s = sound(h)?;
                let mut s = lock(&s);
                match which {
                    0 => s.notes = to(v)?,
                    1 => s.tones = to(v)?,
                    2 => s.volumes = to(v)?,
                    _ => s.effects = to(v)?,
                }
            }
            MUSIC => {
                let m = music(h)?;
                let mut m = lock(&m);
                // One more than there are: a new one.
                if which as usize == m.seqs.len() {
                    m.seqs.push(Vec::new());
                }
                *m.seqs.get_mut(which as usize)? = to(v)?;
            }
            TONE => lock(&tone(h)?).wavetable = to(v)?,
            _ => return None,
        }
        Some(())
    })()
    .is_some()
}

/// No seqs of this music any more.
#[no_mangle]
pub extern "C" fn pyxel_c_music_clear(h: u32) {
    let _lock = AudioLock::lock();
    if let Some(m) = music(h) {
        lock(&m).seqs.clear();
    }
}

// Sound

/// 0-3: set_notes(), set_tones(), set_volumes(), set_effects(); 4: mml(), 5:
/// pcm() (null: without)
#[no_mangle]
pub extern "C" fn pyxel_c_sound_put(h: u32, what: u32, s: *const c_char) -> bool {
    let Some(snd) = sound(h) else { return false };
    let text = cstr(s);
    if what == 5 && !s.is_null() {
        // The file is read while the sound that plays can go on.
        let new = pyxel::Sound::new();
        let r = lock(&new).load_pcm(text);
        let ok = report("sound.pcm", r);
        if ok {
            let _lock = AudioLock::lock();
            lock(&snd).take_pcm(&mut lock(&new));
        }
        return ok;
    }
    let _lock = AudioLock::lock();
    let mut snd = lock(&snd);
    let r = match what {
        0 => snd.set_notes(text),
        1 => snd.set_tones(text),
        2 => snd.set_volumes(text),
        3 => snd.set_effects(text),
        4 if !s.is_null() => snd.set_mml(text),
        4 => {
            snd.clear_mml();
            Ok(())
        }
        _ => {
            snd.clear_pcm();
            Ok(())
        }
    };
    report("sound", r)
}

/// play(ch, sounds or MML, sec, loop, resume)
#[no_mangle]
pub unsafe extern "C" fn pyxel_c_play_on(
    ch: u32, seq: *const u32, n: u32, mml: *const c_char, sec: f32, should_loop: bool, resume: bool,
) -> bool {
    if !mml.is_null() {
        return play_mml(ch, cstr(mml), sec, should_loop, resume);
    }
    let Some(all) = (0..n as usize).map(|i| sound(unsafe { *seq.add(i) })).collect::<Option<Vec<_>>>() else {
        set_last_error("sound index out of range");
        return false;
    };
    all.is_empty() || play(ch, all, sec, should_loop, resume)
}

fn play(ch: u32, all: Vec<RcSound>, sec: f32, should_loop: bool, resume: bool) -> bool {
    let _lock = AudioLock::lock();
    let Some(ch) = channel(ch) else {
        set_last_error("channel index out of range");
        return false;
    };
    let r = lock(&ch).play(all, if sec == 0.0 { None } else { Some(sec) }, should_loop, resume);
    report("play", r)
}

/// (The MML is read before the sound has to wait.)
fn play_mml(ch: u32, mml: &str, sec: f32, should_loop: bool, resume: bool) -> bool {
    let snd = pyxel::Sound::new();
    let r = lock(&snd).set_mml(mml);
    report("play", r) && play(ch, vec![snd], sec, should_loop, resume)
}

#[no_mangle]
pub extern "C" fn pyxel_c_playm_from(m: u32, sec: f32, should_loop: bool) -> bool {
    if m >= pyxel::musics().len() as u32 {
        set_last_error("music index out of range");
        return false;
    }
    report("playm", pyxel::pyxel().play_music(m, if sec == 0.0 { None } else { Some(sec) }, should_loop))
}

#[no_mangle]
pub extern "C" fn pyxel_c_channel_stop(h: u32) -> bool {
    let _lock = AudioLock::lock();
    channel(h).is_some_and(|c| {
        lock(&c).stop();
        true
    })
}

/// 0: no such channel, 1: silent, 2: (sound, sec)
#[no_mangle]
pub unsafe extern "C" fn pyxel_c_channel_pos(h: u32, snd: *mut u32, sec: *mut f32) -> u32 {
    let _lock = AudioLock::lock();
    let Some(c) = channel(h) else { return 0 };
    let pos = lock(&c).play_position();
    pos.map_or(1, |(s, t)| {
        unsafe {
            *snd = s;
            *sec = t;
        }
        2
    })
}

fn text(s: String) -> *const c_char {
    TEXT.with(|t| {
        *t.borrow_mut() = CString::new(s).unwrap_or_default();
        t.borrow().as_ptr()
    })
}

/// The MML of each channel, with new lines in between.
#[no_mangle]
pub extern "C" fn pyxel_c_gen_bgm(preset: i32, transp: i32, instr: i32, seed: u32, play: bool) -> *const c_char {
    let all = pyxel::pyxel().gen_bgm(preset, transp, instr, u64::from(seed), None);
    if play {
        let channels = pyxel::channels().len();
        for (ch, mml) in all.iter().enumerate().take(channels) {
            play_mml(ch as u32, mml, 0.0, true, false);
        }
    }
    text(all.join("\n"))
}

// Tilemaps

/// Draw on a tilemap, with the numbers of pyxel_c_image_draw.
#[optimize(size)]
#[no_mangle]
pub unsafe extern "C" fn pyxel_c_tilemap_draw(h: u32, op: u32, a: *const f32, n: u32, tx: u32, ty: u32) -> bool {
    let Some(t) = tilemap(h) else { return false };
    let mut a7 = [0.0f32; 7];
    for (i, v) in a7.iter_mut().enumerate().take(n as usize) {
        *v = unsafe { *a.add(i) };
    }
    let [a, b, c, d, e, f, _] = a7;
    let tile = (tx as _, ty as _);
    let mut t = t.borrow_mut();
    match op {
        0 => t.clear(tile),
        1 => t.draw_line(a, b, c, d, tile),
        2 => t.draw_rect(a, b, c, d, tile),
        3 => t.draw_rect_border(a, b, c, d, tile),
        4 => t.draw_circle(a, b, c, tile),
        5 => t.draw_circle_border(a, b, c, tile),
        6 => t.draw_ellipse(a, b, c, d, tile),
        7 => t.draw_ellipse_border(a, b, c, d, tile),
        8 => t.draw_triangle(a, b, c, d, e, f, tile),
        9 => t.draw_triangle_border(a, b, c, d, e, f, tile),
        10 => t.flood_fill(a, b, tile),
        12 if n == 0 => t.reset_clip_rect(),
        12 => t.set_clip_rect(a, b, c, d),
        13 if n == 0 => t.reset_camera(),
        13 => t.set_camera(a, b),
        _ => return false,
    }
    true
}

#[no_mangle]
pub unsafe extern "C" fn pyxel_c_tilemap_set(h: u32, x: i32, y: i32, rows: *const *const c_char, n: u32) -> bool {
    let Some(t) = tilemap(h) else { return false };
    let rows: Vec<&str> = (0..n as usize).map(|i| cstr(unsafe { *rows.add(i) })).collect();
    let r = t.borrow_mut().set(x, y, &rows);
    report("tilemap.set", r)
}

#[no_mangle]
pub extern "C" fn pyxel_c_tilemap_load(h: u32, x: i32, y: i32, path: *const c_char, layer: u32) -> bool {
    let Some(t) = tilemap(h) else { return false };
    let r = t.borrow_mut().load(x, y, cstr(path), layer);
    report("tilemap.load", r)
}

/// `a`: x, y, w, h, dx, dy (and here come the new dx, dy); `walls`: pairs
#[no_mangle]
pub unsafe extern "C" fn pyxel_c_tilemap_collide(h: u32, a: *mut f32, walls: *const u8, n: u32) -> bool {
    let Some(t) = tilemap(h) else { return false };
    let a = unsafe { std::slice::from_raw_parts_mut(a, 6) };
    let walls: Vec<pyxel::Tile> =
        unsafe { std::slice::from_raw_parts(walls, 2 * n as usize) }.chunks_exact(2).map(|p| (p[0] as _, p[1] as _)).collect();
    let (dx, dy) = t.borrow().collide(a[0], a[1], a[2], a[3], a[4], a[5], &walls);
    a[4] = dx;
    a[5] = dy;
    true
}

/// `a`: x, y, u, v, w, h, rotate, scale; key < 0: all tiles, else tx + 256 ty
#[no_mangle]
pub unsafe extern "C" fn pyxel_c_tilemap_blt(h: u32, from: u32, a: *const f32, key: i32) -> bool {
    let (Some(t), Some(from)) = (tilemap(h), tilemap(from)) else { return false };
    let a = unsafe { std::slice::from_raw_parts(a, 8) };
    let key = if key < 0 { None } else { Some(((key & 255) as _, (key >> 8) as _)) };
    t.borrow_mut().draw_tilemap(a[0], a[1], &from, a[2], a[3], a[4], a[5], key, Some(a[6]), Some(a[7]));
    true
}

// Images

/// `what` 0: blt(), 1: bltm() with a: x, y, u, v, w, h, rotate, scale; 2:
/// blt3d(), 3: bltm3d() with a: x, y, w, h, 3 pos, 3 rot, fov
#[no_mangle]
pub unsafe extern "C" fn pyxel_c_image_put(h: u32, what: u32, from: u32, a: *const f32, colkey: i32) -> bool {
    let Some(img) = get_image(h) else { return false };
    let a = unsafe { std::slice::from_raw_parts(a, 11) };
    let key = if colkey < 0 { None } else { Some(colkey as u8) };
    let (pos, rot) = ((a[4], a[5], a[6]), (a[7], a[8], a[9]));
    let some = |v: f32, usual: f32| if v == usual { None } else { Some(v) };
    if what & 1 == 0 {
        let Some(from) = get_image(from) else {
            set_last_error("image index out of range");
            return false;
        };
        let mut img = img.borrow_mut();
        if what == 0 {
            img.draw_image(a[0], a[1], &from, a[2], a[3], a[4], a[5], key, some(a[6], 0.0), some(a[7], 1.0));
        } else {
            img.draw_image_3d(a[0], a[1], a[2], a[3], &from, pos, rot, Some(a[10]), key);
        }
    } else {
        let Some(from) = tilemap(from) else {
            set_last_error("tilemap index out of range");
            return false;
        };
        let mut img = img.borrow_mut();
        if what == 1 {
            img.draw_tilemap(a[0], a[1], &from, a[2], a[3], a[4], a[5], key, some(a[6], 0.0), some(a[7], 1.0));
        } else {
            img.draw_tilemap_3d(a[0], a[1], a[2], a[3], &from, pos, rot, Some(a[10]), key);
        }
    }
    true
}

/// text() with a font (f < 0: the usual one)
#[no_mangle]
pub extern "C" fn pyxel_c_image_write(h: u32, x: f32, y: f32, s: *const c_char, col: u8, f: i32) -> bool {
    let Some(img) = get_image(h) else { return false };
    let f = if f < 0 { None } else { font(f as u32) };
    img.borrow_mut().draw_text(x, y, cstr(s), col, f.as_ref());
    true
}

#[no_mangle]
pub extern "C" fn pyxel_c_text_width(f: u32, s: *const c_char) -> i32 {
    font(f).map_or(-1, |f| f.borrow_mut().text_width(cstr(s)) as i32)
}

#[no_mangle]
pub extern "C" fn pyxel_c_load_pal(path: *const c_char) -> bool {
    report("load_pal", pyxel::pyxel().load_palette(cstr(path)))
}

/// The pixels, or the tiles, of an image or a tilemap.
#[no_mangle]
pub unsafe extern "C" fn pyxel_c_data(kind: u32, h: u32, n: *mut u32) -> *mut u8 {
    let (p, size) = if kind == TILEMAP {
        let Some(t) = tilemap(h) else { return std::ptr::null_mut() };
        let mut t = t.borrow_mut();
        (t.data_ptr().cast::<u8>(), t.width() * t.height() * std::mem::size_of::<pyxel::Tile>() as u32)
    } else {
        let Some(i) = get_image(h) else { return std::ptr::null_mut() };
        let mut i = i.borrow_mut();
        (i.data_ptr().cast::<u8>(), i.width() * i.height())
    };
    unsafe { *n = size };
    p
}

// Numbers, and buttons that a program presses

#[no_mangle]
pub extern "C" fn pyxel_c_seed(noise: bool, seed: u32) {
    if noise {
        Pyxel::noise_seed(seed);
    } else {
        Pyxel::random_seed(seed);
    }
}
#[no_mangle]
pub extern "C" fn pyxel_c_noise(x: f32, y: f32, z: f32) -> f32 {
    Pyxel::noise(x, y, z)
}
#[no_mangle]
pub extern "C" fn pyxel_c_rndi(a: i32, b: i32) -> i32 {
    Pyxel::random_int(a, b)
}
#[no_mangle]
pub extern "C" fn pyxel_c_rndf(a: f32, b: f32) -> f32 {
    Pyxel::random_float(a, b)
}

#[no_mangle]
pub extern "C" fn pyxel_c_set_btn(key: u32, value: i32) {
    let analog = key >= pyxel::GAMEPAD1_AXIS_LEFTX && (key & 0xff) < 6;
    if analog || (pyxel::MOUSE_POS_X..=pyxel::MOUSE_WHEEL_Y).contains(&key) {
        pyxel::pyxel().set_button_value(key, value);
    } else {
        pyxel::pyxel().set_button_state(key, value != 0);
    }
}
#[no_mangle]
pub extern "C" fn pyxel_c_set_mouse(x: f32, y: f32) {
    pyxel::pyxel().set_mouse_position(x, y);
}
