//! From Pyxel's screen (one byte per dot, colours in a palette) to the panel.
//!
//! Copyright (c) 2026 haruka_apps. MIT License.
//!
//! Core 0 copies each finished screen into `FRONT`, core 1 enlarges it line by
//! line while it goes out. There is one such buffer: core 0 waits when the
//! panel has not got the last screen completely yet.

use crate::display::{Lcd, TickHook, H, W};
use core::sync::atomic::{AtomicBool, Ordering};

/// Bits of an RGB565 colour spread over 32, so that each part has room for a
/// product with 16.
const MASK: u32 = 0x07E0_F81F;

pub struct Front {
    pub dots: *mut u8,
    size: usize,
    pub w: usize,
    pub h: usize,
    pub palette: [u32; 256],
}

pub static mut FRONT: Front = Front { dots: core::ptr::null_mut(), size: 0, w: 0, h: 0, palette: [0; 256] };
/// `FRONT` holds a screen for the panel; core 1 owns it then, else core 0.
pub static FULL: AtomicBool = AtomicBool::new(false);

extern "C" {
    fn malloc(n: usize) -> *mut u8;
    fn free(p: *mut u8);
}

/// Core 0, while not `FULL`.
///
/// # Safety
/// `dots` has w x h bytes, `palette` `colours` entries (0xRRGGBB).
pub unsafe fn hand_over(dots: *const u8, w: usize, h: usize, palette: *const u32, colours: usize, less_red: bool) {
    let f = &mut *core::ptr::addr_of_mut!(FRONT);
    if f.size < w * h {
        // At the first picture after power on, with room for (almost) every game:
        // a larger piece later would lie in the middle of the memory for good.
        free(f.dots);
        f.size = (w * h).max(320 * 240);
        f.dots = malloc(f.size);
        if f.dots.is_null() {
            panic!("no memory for the screen");
        }
    }
    (f.w, f.h) = (w, h);
    for i in 0..colours.min(256) {
        let mut c = *palette.add(i);
        if less_red {
            c = (c >> 16 & 0xFF) * 7 / 8 << 16 | c & 0xFFFF;
        }
        let v = c >> 8 & 0xF800 | c >> 5 & 0x07E0 | c >> 3 & 0x1F;
        f.palette[i] = (v | v << 16) & MASK;
    }
    core::ptr::copy_nonoverlapping(dots, f.dots, w * h);
    FULL.store(true, Ordering::Release);
}

/// How the screen is enlarged.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    /// As large as possible, mixing neighbours where dots do not fit exactly.
    Smooth,
    /// The same without mixing.
    Sharp,
    /// Dot by dot.
    Plain,
}

impl View {
    pub fn next(self) -> Self {
        match self {
            View::Smooth => View::Sharp,
            View::Sharp => View::Plain,
            View::Plain => View::Smooth,
        }
    }
}

/// Where a line or column of the panel comes from: source dot, and how many
/// quarters of the next one.
#[derive(Clone, Copy)]
struct From {
    at: u16,
    mix: u16,
}

pub struct Scaler {
    view: View,
    w: usize,
    h: usize,
    out_w: usize,
    out_h: usize,
    left: usize,
    top: usize,
    columns: [From; W],
    rows: [From; H],
    /// Two source lines, enlarged to the panel's width.
    lines: [[u32; W]; 2],
    held: [usize; 2],
}

fn fill_map(map: &mut [From], n: usize, out: usize, smooth: bool) {
    for (i, m) in map[..out].iter_mut().enumerate() {
        let (a, end) = (i * n / out, (i + 1) * n);
        let b = (end - 1) / out;
        let mix = if smooth && b == a + 1 { ((end - b * out) * 4 + n / 2) / n.max(1) } else { 0 };
        *m = From { at: a as u16, mix: mix.min(4) as u16 };
    }
}

impl Scaler {
    pub const fn new() -> Self {
        Scaler {
            view: View::Smooth,
            w: 0,
            h: 0,
            out_w: 0,
            out_h: 0,
            left: 0,
            top: 0,
            columns: [From { at: 0, mix: 0 }; W],
            rows: [From { at: 0, mix: 0 }; H],
            lines: [[0; W]; 2],
            held: [usize::MAX; 2],
        }
    }

    fn set(&mut self, w: usize, h: usize, view: View) {
        (self.w, self.h, self.view) = (w, h, view);
        let (mut ow, mut oh) = (w.min(W), h.min(H));
        if view != View::Plain || w > W || h > H {
            (ow, oh) = (W, h * W / w);
            if oh > H {
                (ow, oh) = (w * H / h, H);
            }
        }
        oh &= !1;
        (self.out_w, self.out_h) = (ow, oh);
        (self.left, self.top) = ((W - ow) / 2, (H - oh) / 2 & !1);
        let larger = ow >= w && oh >= h;
        let (mw, mh) = if view == View::Plain && larger { (ow, oh) } else { (w, h) };
        fill_map(&mut self.columns, mw, ow, view == View::Smooth && larger);
        fill_map(&mut self.rows, mh, oh, view == View::Smooth && larger);
    }

    /// Send the screen in `f` to the panel.
    pub fn draw<T: TickHook>(&mut self, lcd: &mut Lcd<'_>, f: &Front, view: View, hook: &mut T) {
        if (f.w, f.h, view) != (self.w, self.h, self.view) {
            self.set(f.w, f.h, view);
            lcd.fill(0);
        }
        self.held = [usize::MAX; 2];
        lcd.stream(self.top, self.out_h, |y, out| self.line(f, y, out), hook);
    }

    #[esp_hal::ram]
    fn line(&mut self, f: &Front, y: usize, out: &mut [u16]) {
        let (out_w, left, row) = (self.out_w, self.left, self.rows[y]);
        let first = self.wide(f, row.at as usize);
        let second = if row.mix != 0 { self.wide(f, row.at as usize + 1) } else { first };
        out[..left].fill(0);
        out[left + out_w..].fill(0);
        let (a, b, m) = (&self.lines[first], &self.lines[second], row.mix as u32);
        if m == 0 {
            for ((o, &a), _) in out[left..left + out_w].iter_mut().zip(a).zip(b) {
                let v = a >> 2 & MASK;
                *o = ((v | v >> 16) as u16).swap_bytes();
            }
        } else {
            for ((o, &a), &b) in out[left..left + out_w].iter_mut().zip(a).zip(b) {
                let v = (a * (4 - m) + b * m) >> 4 & MASK;
                *o = ((v | v >> 16) as u16).swap_bytes();
            }
        }
    }

    /// Enlarge source line `y`, unless one of the two buffers has it. Returns
    /// the number of the buffer.
    #[esp_hal::ram]
    fn wide(&mut self, f: &Front, y: usize) -> usize {
        let y = y.min(f.h - 1);
        let k = y & 1;
        if self.held[k] == y {
            return k;
        }
        self.held[k] = y;
        let palette = &f.palette;
        // SAFETY: the screen has f.w x f.h dots, the columns stay below f.w.
        unsafe {
            let src = f.dots.add(y * f.w);
            for (o, c) in self.lines[k][..self.out_w].iter_mut().zip(&self.columns) {
                let p = src.add(c.at as usize);
                let a = palette[*p as usize];
                *o = if c.mix == 0 { a * 4 } else { a * (4 - c.mix as u32) + palette[*p.add(1) as usize] * c.mix as u32 };
            }
        }
        k
    }
}
