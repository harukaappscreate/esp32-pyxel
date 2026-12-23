//! Buttons: from the page (web/pad.html) or keys typed in a terminal.
//!
//! Copyright (c) 2026 haruka_apps. MIT License.
//!
//! The page sends `RS P h h h h`: RS is 0x1E, `hhhh` the pressed buttons as
//! four hex digits, on every change and about every 100 ms. Bit n is button n
//! of the W3C "standard gamepad", as with Pyxel for the web. In the same way
//! `RS K n kkk...` are the n (up to 6) keys held on the keyboard: ASCII, or
//! 0x800 + the number of the key in the USB tables. `RS M b xxx yyy` is the
//! mouse: b = 1 left + 2 right + 4 middle button, 000 to FFF from edge to edge
//! of the game. Ctrl+] (0x1D) and a letter is a command for the firmware.

use esp_hal::time::{Duration, Instant};

pub const A: u16 = 1 << 0;
pub const B: u16 = 1 << 1;
pub const X: u16 = 1 << 2;
pub const Y: u16 = 1 << 3;
pub const L1: u16 = 1 << 4;
pub const R1: u16 = 1 << 5;
pub const BACK: u16 = 1 << 8;
pub const START: u16 = 1 << 9;
pub const L3: u16 = 1 << 10;
pub const R3: u16 = 1 << 11;
pub const UP: u16 = 1 << 12;
pub const DOWN: u16 = 1 << 13;
pub const LEFT: u16 = 1 << 14;
pub const RIGHT: u16 = 1 << 15;

/// Without packets for this long, all buttons are released.
const TIMEOUT: Duration = Duration::from_millis(500);

enum State {
    Text,
    Escape,
    Command,
    Packet(usize),
}

/// The keys of the keyboard that count as buttons, too.
fn button_of(key: u16) -> u16 {
    match key {
        0x852 => UP,
        0x851 => DOWN,
        0x850 => LEFT,
        0x84F => RIGHT,
        0x20 | 0x7A => A,
        0x78 => B,
        0x63 => X,
        0x76 => Y,
        0x0D => START,
        _ => 0,
    }
}

#[derive(Clone, Copy)]
pub struct Mouse {
    pub buttons: u8,
    /// 0 to 0xFFF
    pub x: u16,
    pub y: u16,
}

const KEYS: usize = 6;

pub struct Pad {
    state: State,
    packet: [u8; 2 + 3 * KEYS],
    /// Pressed now, according to the last packet.
    held: u16,
    /// Pressed since the last `take`, although perhaps released again.
    seen: u16,
    last: Option<Instant>,
    /// The same for the keyboard (0: none)
    keys: [u16; KEYS],
    seen_keys: [u16; KEYS],
    mouse: Option<Mouse>,
    clicked: u8,
    pub packets: u32,
    pub command: Option<u8>,
    /// Somebody typed something: tell them what there is.
    pub typed: bool,
}

impl Pad {
    pub const fn new() -> Self {
        Pad {
            state: State::Text,
            packet: [0; 2 + 3 * KEYS],
            held: 0,
            seen: 0,
            last: None,
            keys: [0; KEYS],
            seen_keys: [0; KEYS],
            mouse: None,
            clicked: 0,
            packets: 0,
            command: None,
            typed: false,
        }
    }

    pub fn press(&mut self, buttons: u16) {
        self.seen |= buttons;
    }

    /// The buttons for the next picture.
    pub fn take(&mut self) -> u16 {
        if self.last.is_some_and(|t| t.elapsed() > TIMEOUT) {
            (self.held, self.last) = (0, None);
            self.keys = [0; KEYS];
            if let Some(m) = &mut self.mouse {
                m.buttons = 0;
            }
        }
        self.held | core::mem::take(&mut self.seen)
    }

    /// The keys of the keyboard for the next picture, and the buttons that
    /// they stand for.
    pub fn take_keys(&mut self) -> ([u16; 2 * KEYS], u16) {
        let mut all = [0; 2 * KEYS];
        all[..KEYS].copy_from_slice(&self.keys);
        let seen = core::mem::take(&mut self.seen_keys);
        for (place, key) in all[KEYS..].iter_mut().zip(seen) {
            if !self.keys.contains(&key) {
                *place = key;
            }
        }
        (all, all.iter().fold(0, |b, &k| b | button_of(k)))
    }

    /// The mouse for the next picture.
    pub fn take_mouse(&mut self) -> Option<Mouse> {
        let clicked = core::mem::take(&mut self.clicked);
        self.mouse.map(|m| Mouse { buttons: m.buttons | clicked, ..m })
    }

    fn number(&self, from: usize, digits: usize) -> Option<u16> {
        self.packet[from..from + digits].iter().try_fold(0, |n, &d| Some(n << 4 | (d as char).to_digit(16)? as u16))
    }

    /// A packet has arrived.
    fn read_packet(&mut self) -> Option<()> {
        match self.packet[0] {
            b'P' => {
                self.held = self.number(1, 4)?;
                self.seen |= self.held;
                self.packets = self.packets.wrapping_add(1);
            }
            b'K' => {
                let mut keys = [0; KEYS];
                for k in 0..self.number(1, 1)? as usize {
                    keys[k] = self.number(2 + 3 * k, 3)?;
                    if !self.seen_keys.contains(&keys[k]) {
                        if let Some(free) = self.seen_keys.iter_mut().find(|s| **s == 0) {
                            *free = keys[k];
                        }
                    }
                }
                self.keys = keys;
            }
            _ => {
                let m = Mouse { buttons: self.number(1, 1)? as u8, x: self.number(2, 3)?, y: self.number(5, 3)? };
                self.clicked |= m.buttons;
                self.mouse = Some(m);
            }
        }
        self.last = Some(Instant::now());
        None
    }

    pub fn feed(&mut self, b: u8) {
        if b == 0x1E {
            self.state = State::Packet(0);
            return;
        }
        match self.state {
            State::Packet(n) => {
                self.packet[n] = b;
                let length = match self.packet[0] {
                    b'P' => 5,
                    b'M' => 8,
                    b'K' if n == 0 => 2,
                    b'K' => match (self.packet[1] as char).to_digit(10) {
                        Some(count) if count as usize <= KEYS => 2 + 3 * count as usize,
                        _ => 0,
                    },
                    _ => 0,
                };
                if n + 1 < length {
                    self.state = State::Packet(n + 1);
                    return;
                }
                self.state = State::Text;
                if n + 1 == length {
                    self.read_packet();
                }
            }
            State::Command => {
                self.state = State::Text;
                self.command = Some(b);
            }
            State::Escape => match b {
                b'[' | b'O' => {}
                _ => {
                    self.state = State::Text;
                    self.press(match b {
                        b'A' => UP,
                        b'B' => DOWN,
                        b'C' => RIGHT,
                        b'D' => LEFT,
                        _ => 0,
                    });
                }
            },
            State::Text => {
                self.typed |= b != 0x1D;
                match b {
                    0x1B => self.state = State::Escape,
                    0x1D => self.state = State::Command,
                    b' ' | b'\r' | b'z' => self.press(A),
                    b'x' => self.press(B),
                    _ => {}
                }
            }
        }
    }
}
