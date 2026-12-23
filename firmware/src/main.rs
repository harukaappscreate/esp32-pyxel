//! Pyxel (the Rust core of Pyxel 3) on an ESP32-S3 with an ILI9341 panel.
//!
//! Copyright (c) 2026 haruka_apps. MIT License.
//!
//! Core 0 runs Pyxel and the game. Core 1 sends the screen to the panel, asks
//! Pyxel for its sound, and in between, at least once per millisecond, serves
//! USB (sound for the computer, log, buttons).
//! Pyxel itself is a static library made for ESP-IDF; `sys.c`, `memory.rs`
//! and the `pyxel_port_*` functions here are all it needs from outside.

#![no_std]
#![no_main]
#![feature(asm_experimental_arch)]

extern crate alloc;

mod display;
mod drive;
mod fetch;
mod memory;
mod messages;
mod pad;
mod picture;
mod storage;
mod trace;
mod usb_composite;

use alloc::boxed::Box;
use alloc::format;
use core::cell::RefCell;
use core::fmt::Write as _;
use core::mem::MaybeUninit;
use core::sync::atomic::{AtomicPtr, AtomicBool, AtomicI32, AtomicU32, AtomicU8, Ordering};
use critical_section::Mutex;
use display::{Lcd, TickHook as _, H};
use esp_hal::clock::CpuClock;
use esp_hal::delay::Delay;
use esp_hal::gpio::{Input, InputConfig, Level, Output, OutputConfig, Pull};
use esp_hal::main;
use esp_hal::psram::{FlashFreq, Psram, PsramConfig, PsramMode, SpiRamFreq};
use esp_hal::rtc_cntl::reset_reason;
use esp_hal::spi::master::{Config as SpiConfig, Spi};
use esp_hal::spi::Mode;
use esp_hal::system::{Cpu, CpuControl, Stack};
use esp_hal::time::{Instant, Rate};
use esp_hal::usb::otg::Usb;
use esp_hal::{dma_rx_buffer, dma_tx_buffer};
use esp_println::Printer;
use esp_storage::FlashStorage;
use log::{error, info};
use pad::Pad;
use picture::View;

esp_bootloader_esp_idf::esp_app_desc!();

/// SPI clock of the display (40 MHz = 80 MHz / 2, ~30.7 ms for a full panel).
const LCD_MHZ: u32 = 40;
/// Sound for the USB, in samples per second; Pyxel makes its own rate.
const AUDIO_HZ: u32 = usb_composite::SAMPLE_RATE;
/// Internal SRAM for large pieces of memory, besides the 64 KB that the
/// bootloader leaves.
const SRAM_HEAP: usize = 150 * 1024;

const RED: u16 = 0xF800;
const BLUE: u16 = 0x001F;

// ---------------------------------------------------------------------------
// Log: to the serial port, and its beginning into RAM for later.

const BOOT_LOG_CAP: usize = 4096;

struct BootLog {
    len: usize,
}

static BOOT_LOG: Mutex<RefCell<BootLog>> = Mutex::new(RefCell::new(BootLog { len: 0 }));
/// Its text, guarded by `BOOT_LOG`.
#[esp_hal::ram(unstable(rtc_slow, persistent))]
static mut BOOT_TEXT: [u8; BOOT_LOG_CAP] = [0; BOOT_LOG_CAP];

fn boot_text() -> *mut u8 {
    core::ptr::addr_of_mut!(BOOT_TEXT) as *mut u8
}

const LINE_CAP: usize = 400;

/// A line being formatted, without allocating. Long lines are cut.
struct Line {
    buf: [u8; LINE_CAP],
    len: usize,
}

impl core::fmt::Write for Line {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let n = s.len().min(self.buf.len() - self.len);
        self.buf[self.len..self.len + n].copy_from_slice(&s.as_bytes()[..n]);
        self.len += n;
        Ok(())
    }
}

fn console_write(bytes: &[u8]) {
    #[cfg(feature = "qemu")]
    for &b in bytes {
        unsafe { (0x6000_0000 as *mut u32).write_volatile(b as u32) };
    }
    if usb_composite::USB_CDC_ACTIVE.load(Ordering::Acquire) {
        usb_composite::cdc_write(bytes);
    } else {
        Printer::write_bytes(bytes);
    }
}

fn log_write(bytes: &[u8]) {
    console_write(bytes);
    critical_section::with(|cs| {
        if let Ok(mut l) = BOOT_LOG.borrow(cs).try_borrow_mut() {
            let n = bytes.len().min(BOOT_LOG_CAP - l.len);
            let at = l.len;
            // SAFETY: at + n <= BOOT_LOG_CAP, and the lock is held.
            unsafe { core::ptr::copy_nonoverlapping(bytes.as_ptr(), boot_text().add(at), n) };
            l.len += n;
        }
    });
}

struct Logger;

impl log::Log for Logger {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Info
    }

    fn log(&self, record: &log::Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let mut line = Line { buf: [0; LINE_CAP], len: 0 };
        let ms = Instant::now().duration_since_epoch().as_millis();
        let _ = write!(line, "[{:6}ms {}] {}", ms, record.level(), record.args());
        line.len = line.len.min(line.buf.len() - 2);
        line.buf[line.len..line.len + 2].copy_from_slice(b"\r\n");
        line.len += 2;
        log_write(&line.buf[..line.len]);
    }

    fn flush(&self) {}
}

static LOGGER: Logger = Logger;

/// Not faster than the serial port takes it: its buffer is smaller.
fn dump_boot_log() {
    let len = critical_section::with(|cs| BOOT_LOG.borrow(cs).try_borrow().map_or(0, |l| l.len));
    // SAFETY: the first `len` bytes have been written and will not change.
    let text = unsafe { core::slice::from_raw_parts(boot_text(), len) };
    console_write(b"\r\n--- start-up log ---\r\n");
    for part in text.chunks(1024) {
        for _ in 0..100 {
            if usb_composite::cdc_tx_is_empty() {
                break;
            }
            Delay::new().delay_millis(1);
        }
        console_write(part);
    }
    console_write(b"--- end of start-up log ---\r\n");
}

/// Say it again and again: the terminal may be opened after it happened.
fn repeat(text: &[u8]) -> ! {
    loop {
        dump_boot_log();
        console_write(text);
        Delay::new().delay_millis(5000);
    }
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    let mut line = Line { buf: [0; LINE_CAP], len: 0 };
    let _ = write!(line, "\r\n*** PANIC on core {}: {}\r\n", Cpu::current() as u32, info);
    trace::panicked(Cpu::current() as u32, info.location().map_or(0, |l| l.line()));
    log_write(&line.buf[..line.len]);
    repeat(&line.buf[..line.len]);
}

fn fail(lcd: &mut Lcd<'_>, msg: &str) -> ! {
    error!("{}", msg);
    lcd.fill(RED);
    repeat(b"");
}

// ---------------------------------------------------------------------------
// What sys.c needs

#[no_mangle]
extern "C" fn port_now_us() -> u64 {
    Instant::now().duration_since_epoch().as_micros()
}

#[no_mangle]
unsafe extern "C" fn port_write(text: *const u8, len: u32) {
    log_write(core::slice::from_raw_parts(text, len as usize));
}

#[no_mangle]
unsafe extern "C" fn port_stop(why: *const core::ffi::c_char) -> ! {
    // Back to the list, with a word about it; but not if it is the list that
    // does not work.
    if memory::FAILED.load(Ordering::Relaxed) {
        error!("out of memory: restarting");
        drive::request(drive::Wish::NoMemory);
    }
    if IN_GAME.load(Ordering::Relaxed) {
        error!("Pyxel stopped: restarting");
        drive::request(drive::Wish::Stopped);
    }
    panic!("Pyxel stopped: {}", core::ffi::CStr::from_ptr(why).to_str().unwrap_or("?"));
}

#[no_mangle]
extern "C" fn port_random() -> u32 {
    #[cfg(feature = "qemu")]
    return 0x1234_5678;
    #[cfg(not(feature = "qemu"))]
    esp_hal::rng::Rng::new().random()
}

/// Set `*word` to `locked`, unless it is that already.
#[no_mangle]
#[esp_hal::ram]
unsafe extern "C" fn port_take(word: *mut u32, locked: u32) -> bool {
    critical_section::with(|_| {
        let free = word.read_volatile() != locked;
        if free {
            word.write_volatile(locked);
        }
        free
    })
}

// ---------------------------------------------------------------------------
// Pyxel's port: time and screen

/// What core 0 did since the last report, in microseconds.
struct Spent {
    pictures: u32,
    /// Game and drawing; the longest one.
    work: u32,
    longest: u32,
    /// Until the panel had got the screen before.
    panel: u32,
    copy: u32,
    /// Ahead of time.
    idle: u32,
    since: u64,
    /// When the last screen was handed over, and what of that was idle.
    last: u64,
    last_idle: u32,
}

static mut SPENT: Spent =
    Spent { pictures: 0, work: 0, longest: 0, panel: 0, copy: 0, idle: 0, since: 0, last: 0, last_idle: 0 };
static PICTURES: AtomicU32 = AtomicU32::new(0);
/// How often the game went on, and the milliseconds that took.
static UPDATES: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];

#[no_mangle]
extern "C" fn pyxel_port_note_updates(count: u32, ms: u32) {
    UPDATES[0].fetch_add(count, Ordering::Relaxed);
    UPDATES[1].fetch_add(ms, Ordering::Relaxed);
}
/// Pyxel's place for the screen in its window: x, y, scale (bits of an f32),
/// and the size of the screen.
static PLACE: [AtomicI32; 5] = [const { AtomicI32::new(0) }; 5];

/// Only core 0 uses it.
fn spent() -> &'static mut Spent {
    unsafe { &mut *core::ptr::addr_of_mut!(SPENT) }
}

#[no_mangle]
extern "C" fn pyxel_port_ticks_ms() -> u32 {
    #[cfg(feature = "qemu")]
    let ms = FAKE_MS.load(Ordering::Relaxed);
    #[cfg(not(feature = "qemu"))]
    let ms = Instant::now().duration_since_epoch().as_millis() as u32;
    ms
}

/// In the simulator: a clock that only runs while Pyxel waits, so that two
/// versions show the same pictures.
#[cfg(feature = "qemu")]
static FAKE_MS: AtomicU32 = AtomicU32::new(0);

#[no_mangle]
extern "C" fn pyxel_port_delay_ms(ms: u32) {
    #[cfg(feature = "qemu")]
    FAKE_MS.fetch_add(ms, Ordering::Relaxed);
    let start = port_now_us();
    // Not longer than needed: until the clock of `pyxel_port_ticks_ms` has
    // advanced by `ms`.
    let end = (start / 1000 + ms as u64) * 1000;
    while port_now_us() < end {
        short_pause();
    }
    let us = (port_now_us() - start) as u32;
    spent().idle += us;
    spent().last_idle += us;
}

/// About 20 microseconds without using the flash.
#[esp_hal::ram]
fn short_pause() {
    let mut n = 1_300u32;
    while n != 0 {
        core::hint::black_box(n);
        n -= 1;
    }
}

#[no_mangle]
unsafe extern "C" fn pyxel_port_display_size(w: *mut u32, h: *mut u32) {
    *w = display::W as u32;
    *h = display::H as u32;
}

#[no_mangle]
unsafe extern "C" fn pyxel_port_set_title(title: *const core::ffi::c_char) {
    if spent().pictures > 0 {
        report(spent()); // of the game before
    }
    info!("title: {}", core::ffi::CStr::from_ptr(title).to_str().unwrap_or("?"));
}

#[no_mangle]
extern "C" fn pyxel_port_present_mode() -> u8 {
    b'C'
}

#[no_mangle]
unsafe extern "C" fn pyxel_port_present(
    dots: *const u8,
    w: u32,
    h: u32,
    palette: *const u32,
    colours: u32,
    x: i32,
    y: i32,
    scale: f32,
) {
    let s = spent();
    let start = port_now_us();
    let work = (start - s.last) as u32 - core::mem::take(&mut s.last_idle).min((start - s.last) as u32);
    if s.pictures > 0 || s.since > 0 {
        s.work += work;
        s.longest = s.longest.max(work);
    } else {
        s.since = start;
    }
    while picture::FULL.load(Ordering::Acquire) {
        short_pause();
    }
    let copy = port_now_us();
    s.panel += (copy - start) as u32;
    let less_red = TONE.load(Ordering::Relaxed) == 2;
    picture::hand_over(dots, w as usize, h as usize, palette, colours as usize, less_red);
    PLACE[0].store(x, Ordering::Relaxed);
    PLACE[1].store(y, Ordering::Relaxed);
    PLACE[2].store(scale.to_bits() as i32, Ordering::Relaxed);
    PLACE[3].store(w as i32, Ordering::Relaxed);
    PLACE[4].store(h as i32, Ordering::Relaxed);
    s.last = port_now_us();
    s.copy += (s.last - copy) as u32;
    s.pictures += 1;
    let n = PICTURES.fetch_add(1, Ordering::Relaxed) + 1;
    #[cfg(feature = "qemu")]
    if option_env!("SLOW_PICTURES").is_some() {
        FAKE_MS.fetch_add(200, Ordering::Relaxed); // several updates for each
    }
    #[cfg(feature = "qemu")]
    if option_env!("DUMP_PICTURES").is_some() {
        FAKE_MS.fetch_add(100, Ordering::Relaxed); // the next scene
    }
    #[cfg(feature = "qemu")]
    if n % 10 == 0 {
        // To compare two versions.
        let sum = core::slice::from_raw_parts(dots, (w * h) as usize)
            .iter()
            .fold(0u32, |a, &b| (a ^ b as u32).wrapping_mul(0x0100_0193).rotate_left(5));
        info!("picture {}: {:08x}", n, sum);
        // Whole pictures (tools/compare.py): only those with these numbers.
        if option_env!("DUMP_PICTURES").is_some() && n >= 40 && n % 30 == 10 {
            let mut line = Line { buf: [0; LINE_CAP], len: 0 };
            let _ = write!(line, "\nDUMP {} {} {}", n, w, h);
            for i in 0..colours as usize {
                if i % 32 == 0 {
                    let _ = write!(line, "\nP");
                    log_write(&line.buf[..line.len]);
                    line.len = 0;
                }
                let _ = write!(line, "{:06x}", *palette.add(i));
            }
            for i in 0..(w * h) as usize {
                if i % 80 == 0 {
                    let _ = write!(line, "\nD");
                    log_write(&line.buf[..line.len]);
                    line.len = 0;
                }
                let _ = write!(line, "{:02x}", *dots.add(i));
            }
            let _ = write!(line, "\nEND\n");
            log_write(&line.buf[..line.len]);
        }
    }
    if n == 1 {
        trace::step(0x31);
        info!("first picture: {}x{}, {} colours", w, h, colours);
    }
    if s.pictures == if cfg!(feature = "qemu") { 60 } else { 300 } || s.last - s.since > 10_000_000 {
        report(s);
    }
}

fn report(s: &mut Spent) {
    let n = s.pictures;
    let us = port_now_us() - s.since;
    let fps = n as u64 * 10_000_000 / us;
    let take = |a: &AtomicU32| a.swap(0, Ordering::Relaxed);
    let (updates, update_ms) = (take(&UPDATES[0]), take(&UPDATES[1]));
    let ms = |total: u32| (total / n / 100 / 10, total / n / 100 % 10);
    let (work, panel, copy, idle) = (ms(s.work), ms(s.panel), ms(s.copy), ms(s.idle));
    info!(
        "{}.{} pictures/s | core 0, per picture: Pyxel {}.{} ms (longest {}.{}), wait for panel {}.{}, copy {}.{}, idle {}.{}; {}.{} updates of {}.{} ms",
        fps / 10, fps % 10, work.0, work.1, s.longest / 1000, s.longest / 100 % 10, panel.0, panel.1, copy.0, copy.1, idle.0, idle.1,
        updates * 10 / n / 10, updates * 10 / n % 10, update_ms * 10 / updates.max(1) / 10, update_ms * 10 / updates.max(1) % 10
    );
    let physics = take(unsafe { &*core::ptr::addr_of!(pyxel_phys_us) });
    if physics != 0 {
        info!("physics: {} ms per update", physics / 1000 / updates.max(1));
    }
    let (draws, draw_us, sound_us, samples) = (take(&DRAWS), take(&DRAW_US), take(&SOUND_US), take(&SAMPLES));
    info!(
        "core 1: panel {} times, {} ms each; sound {} ms of each second (longest {} us), {} samples/s, volume {}; usb: {} ms of each second, {} packets/s, {} empty, {} resets, longest pause {} us, late: idle {}, start {}, lines {}, sound {}, end {}",
        draws,
        draw_us / 1000 / draws.max(1),
        sound_us as u64 * 1000 / us,
        take(&SOUND_LONGEST),
        samples as u64 * 1_000_000 / us,
        take(&PEAK),
        take(&USB_US) as u64 * 1000 / us,
        take(&usb_composite::USB_ISO_PACKETS) as u64 * 1_000_000 / us,
        take(&usb_composite::USB_ISO_UNDERRUNS),
        take(&usb_composite::USB_ISO_RESETS),
        take(&usb_composite::USB_LONGEST_GAP) / 240,
        take(&LATE[0]),
        take(&LATE[1]),
        take(&LATE[2]),
        take(&LATE[3]),
        take(&LATE[4]),
    );
    let load = |a: &AtomicU32| a.load(Ordering::Relaxed);
    info!(
        "memory: small {} B, large {} B in SRAM, {} B in PSRAM, SRAM free {} B; {} atomics/s; stack left {} / {} B; cache misses/ms: code {}, data {} + {}",
        load(&memory::SMALL_BYTES),
        load(&memory::LARGE_BYTES),
        load(&memory::PSRAM_BYTES),
        memory::internal_free(),
        take(&ATOMICS) as u64 * 1_000_000 / us,
        stack_left(0),
        stack_left(1),
        cache::code_misses() as u64 * 1000 / us,
        cache::flash_misses() as u64 * 1000 / us,
        cache::psram_misses() as u64 * 1000 / us,
    );
    let since = port_now_us();
    *s = Spent { pictures: 0, work: 0, longest: 0, panel: 0, copy: 0, idle: 0, since, last: s.last, last_idle: s.last_idle };
}

/// Counters of the caches (code and data in flash, data in PSRAM).
mod cache {
    use core::sync::atomic::{AtomicU32, Ordering};
    const EXTMEM: usize = 0x600C_4000;

    fn since_last(offset: usize, last: &AtomicU32) -> u32 {
        let v = unsafe { ((EXTMEM + offset) as *const u32).read_volatile() };
        v.wrapping_sub(last.swap(v, Ordering::Relaxed))
    }
    pub fn code_misses() -> u32 {
        static LAST: AtomicU32 = AtomicU32::new(0);
        since_last(0xC8, &LAST)
    }
    pub fn flash_misses() -> u32 {
        static LAST: AtomicU32 = AtomicU32::new(0);
        since_last(0xD0, &LAST)
    }
    pub fn psram_misses() -> u32 {
        static LAST: AtomicU32 = AtomicU32::new(0);
        since_last(0xD4, &LAST)
    }
}

// ---------------------------------------------------------------------------
// Stacks: how much was never used

const UNUSED: u32 = 0xA5A5_5AA5;

extern "C" {
    #[allow(non_upper_case_globals)]
    static pyxel_phys_us: AtomicU32;
    static mut _stack_start_cpu0: u32;
    static mut _stack_end_cpu0: u32;
}

fn stack_range(core: usize) -> (*mut u32, *mut u32) {
    if core == 0 {
        (core::ptr::addr_of_mut!(_stack_end_cpu0), core::ptr::addr_of_mut!(_stack_start_cpu0))
    } else {
        let s = core::ptr::addr_of_mut!(CORE1_STACK) as *mut u32;
        (s, unsafe { s.add(CORE1_STACK_SIZE / 4) })
    }
}

/// Fill the unused part of a stack. For the one in use, up to `limit`.
unsafe fn paint_stack(core: usize, limit: *mut u32) {
    let (mut p, end) = stack_range(core);
    // The lowest words belong to esp-hal's guard.
    p = p.add(32);
    while p < end.min(limit) {
        p.write_volatile(UNUSED);
        p = p.add(1);
    }
}

fn stack_left(core: usize) -> usize {
    let (start, end) = stack_range(core);
    let mut p = unsafe { start.add(32) };
    while p < end && unsafe { p.read_volatile() } == UNUSED {
        p = unsafe { p.add(1) };
    }
    p as usize - start as usize
}

// ---------------------------------------------------------------------------
// Pyxel's port: buttons

struct Buttons {
    pad: Pad,
    boot: Option<Input<'static>>,
    boot_down: bool,
    before: u16,
    /// The keys of the keyboard held now, and the buttons they stand for.
    keys: [u16; 12],
    key_buttons: u16,
    mouse: Option<pad::Mouse>,
    /// The place touched now, in Pyxel's window.
    touch: Option<(i32, i32)>,
    waiting: u16,
    /// When neither BACK nor the BOOT button was pressed last.
    not_held: u64,
}

static mut BUTTONS: Buttons =
    Buttons { pad: Pad::new(), boot: None, boot_down: false, before: 0, keys: [0; 12], key_buttons: 0, mouse: None, touch: None, waiting: 0, not_held: 0 };
static VIEW: AtomicU8 = AtomicU8::new(0);
/// The colours of the panel: 0 as they are, 1 with another setting of the
/// panel (gamma), 2 with less red.
static TONE: AtomicU8 = AtomicU8::new(1);

const HELP: &str = "\r\nPyxel on ESP32-S3. Keys: arrows, z, space or return = A, x = B.\r\n\
Ctrl+] then: h = back to the list of games, v = next view, c = next colour setting, l = start-up log, b = bootloader\r\n";

#[repr(C)]
struct Touch {
    pressed: bool,
    x: i32,
    y: i32,
}

/// Is the game in C running, which is played by touching the panel?
static TOUCH_PAD: AtomicBool = AtomicBool::new(false);
/// The game shall end (and the launcher come back).
static EXIT: AtomicBool = AtomicBool::new(false);
/// BACK or the BOOT button must be held for this long to end a game.
const HOLD_US: u64 = 800_000;

/// Read what came from the page or a terminal, and the BOOT button. Returns
/// the buttons pressed now. Once per picture, on core 0.
fn poll_buttons(b: &mut Buttons) -> u16 {
    if usb_composite::USB_BOOTLOADER_REQ.load(Ordering::Acquire) {
        Delay::new().delay_millis(150);
        usb_composite::enter_download_mode();
    }
    while let Some(c) = usb_composite::cdc_read_byte() {
        b.pad.feed(c);
        match b.pad.command.take() {
            Some(b'b') => usb_composite::USB_BOOTLOADER_REQ.store(true, Ordering::Release),
            Some(b'h') => EXIT.store(true, Ordering::Relaxed),
            Some(b'v') => {
                VIEW.fetch_add(1, Ordering::Relaxed);
            }
            Some(b'c') => {
                let tone = (TONE.load(Ordering::Relaxed) + 1) % 3;
                TONE.store(tone, Ordering::Relaxed);
                info!("colours: {}", ["as they are", "another setting of the panel", "less red"][tone as usize]);
            }
            Some(b'l') => dump_boot_log(),
            Some(_) => console_write(HELP.as_bytes()),
            None => {}
        }
        if b.pad.packets == 1 {
            b.pad.packets = 2;
            info!("buttons from the page");
        }
        static GREETED: AtomicBool = AtomicBool::new(false);
        if b.pad.typed && !GREETED.swap(true, Ordering::Relaxed) {
            dump_boot_log();
            console_write(HELP.as_bytes());
        }
    }
    let down = b.boot.as_ref().is_some_and(|p| p.is_low()) && !cfg!(feature = "qemu");
    if down && !b.boot_down {
        b.pad.press(pad::A);
    }
    b.boot_down = down;
    #[cfg(feature = "qemu")]
    b.pad.press(robot(PICTURES.load(Ordering::Relaxed)));

    let now = b.pad.take();
    (b.keys, b.key_buttons) = b.pad.take_keys();
    let t = port_now_us();
    if now & pad::BACK == 0 && !down {
        b.not_held = t;
    } else if t > b.not_held + HOLD_US {
        b.not_held = u64::MAX - HOLD_US; // once
        EXIT.store(true, Ordering::Relaxed);
    }
    now
}

/// CUBE DASH is played by touching the panel, which this one cannot feel: each
/// button that goes down becomes a short touch. Python games get the buttons
/// as Pyxel's gamepad and keys instead.
#[no_mangle]
unsafe extern "C" fn pyxel_port_read_touch(out: *mut Touch) -> bool {
    let out = &mut *out;
    *out = Touch { pressed: false, x: 0, y: 0 };
    if !TOUCH_PAD.load(Ordering::Relaxed) {
        return true;
    }
    let b = &mut *core::ptr::addr_of_mut!(BUTTONS);
    let now = poll_buttons(b) | b.key_buttons;
    b.waiting |= now & !b.before;
    b.before = now;
    if let Some((x, y)) = b.touch.take() {
        // Lift the finger for one picture, so that the next touch counts.
        *out = Touch { pressed: false, x, y };
        return true;
    }
    // The volume buttons are at the top right of the title screen.
    const PLACES: [(u16, i32, i32); 5] = [
        (pad::LEFT, 40, 72),
        (pad::RIGHT, 216, 72),
        (pad::A | pad::B | pad::X | pad::Y | pad::START, 128, 72),
        (pad::UP, 248, 6),
        (pad::DOWN, 214, 6),
    ];
    let Some(&(button, x, y)) = PLACES.iter().find(|p| b.waiting & p.0 != 0) else {
        return true;
    };
    b.waiting &= !button;
    let scale = f32::from_bits(PLACE[2].load(Ordering::Relaxed) as u32);
    let at = |v: i32, k: usize| (v as f32 * scale + 0.5) as i32 + PLACE[k].load(Ordering::Relaxed);
    let (x, y) = (at(x, 0), at(y, 1));
    b.touch = Some((x, y));
    *out = Touch { pressed: true, x, y };
    true
}

/// The buttons as Pyxel's keys: always as the gamepad, and, because many games
/// ask for keys only, as the usual ones of the keyboard. Then the keyboard
/// itself, and the buttons of the mouse.
#[no_mangle]
unsafe extern "C" fn pyxel_port_read_keys(keys: *mut u32, max: u32) -> u32 {
    if TOUCH_PAD.load(Ordering::Relaxed) {
        return 0;
    }
    /// GAMEPAD1_BUTTON_A; the others follow in the order of Pyxel's names.
    const PAD1: u32 = 0x5000_0206;
    const KEY: u32 = 0x4000_0000;
    const KEYS: [(u16, u32, &[u32]); 14] = [
        (pad::UP, PAD1 + 11, &[KEY + 82]),
        (pad::DOWN, PAD1 + 12, &[KEY + 81]),
        (pad::LEFT, PAD1 + 13, &[KEY + 80]),
        (pad::RIGHT, PAD1 + 14, &[KEY + 79]),
        (pad::A, PAD1, &[b'z' as u32, b' ' as u32, 13]),
        (pad::B, PAD1 + 1, &[b'x' as u32]),
        (pad::X, PAD1 + 2, &[b'c' as u32]),
        (pad::Y, PAD1 + 3, &[b'v' as u32]),
        (pad::BACK, PAD1 + 4, &[]),
        (pad::START, PAD1 + 6, &[13]),
        (pad::L3, PAD1 + 7, &[]),
        (pad::R3, PAD1 + 8, &[]),
        (pad::L1, PAD1 + 9, &[]), // (not Q: many games end with it)
        (pad::R1, PAD1 + 10, &[]),
    ];
    /// The last ones: shift, ctrl and alt, for both sides.
    const BOTH_SIDES: u32 = 0x5000_0001;
    const MOUSE_LEFT: u32 = 0x5000_0104;
    let b = &mut *core::ptr::addr_of_mut!(BUTTONS);
    let now = poll_buttons(b);
    let mut n = 0;
    let mut add = |k: u32| {
        if n < max && !(0..n).any(|i| keys.add(i as usize).read() == k) {
            keys.add(n as usize).write(k);
            n += 1;
        }
    };
    for (button, pad1, others) in KEYS {
        if (now | b.key_buttons) & button != 0 {
            add(pad1);
        }
        if now & button != 0 {
            others.iter().for_each(|&k| add(k));
        }
    }
    for key in b.keys {
        match key {
            0 => {}
            1..=0x7FF => add(key as u32),
            _ => {
                let number = key as u32 & 0x7FF;
                add(KEY + number);
                match number {
                    0xE1 | 0xE5 => add(BOTH_SIDES),
                    0xE0 | 0xE4 => add(BOTH_SIDES + 1),
                    0xE2 | 0xE6 => add(BOTH_SIDES + 2),
                    _ => {}
                }
            }
        }
    }
    b.mouse = b.pad.take_mouse();
    if let Some(m) = b.mouse {
        for (bit, key) in [(1, MOUSE_LEFT), (2, MOUSE_LEFT + 2), (4, MOUSE_LEFT + 1)] {
            if m.buttons & bit != 0 {
                add(key);
            }
        }
    }
    n
}

/// Where the mouse is, in Pyxel's window. (After pyxel_port_read_keys.)
#[no_mangle]
unsafe extern "C" fn pyxel_port_read_mouse(x: *mut i32, y: *mut i32) -> bool {
    let Some(m) = (*core::ptr::addr_of!(BUTTONS)).mouse else { return false };
    let scale = f32::from_bits(PLACE[2].load(Ordering::Relaxed) as u32);
    for (out, at, k) in [(x, m.x, 0), (y, m.y, 1)] {
        let dot = at as i32 * PLACE[3 + k].load(Ordering::Relaxed) >> 12;
        *out = ((dot as f32 + 0.5) * scale) as i32 + PLACE[k].load(Ordering::Relaxed);
    }
    true
}

/// In the simulator, nobody presses buttons.
#[cfg(feature = "qemu")]
fn robot(picture: u32) -> u16 {
    include!("robot.rs")
}

#[no_mangle]
extern "C" fn port_touch_pad(on: bool) {
    TOUCH_PAD.store(on, Ordering::Relaxed);
}

#[no_mangle]
extern "C" fn pyxel_port_exit_requested() -> bool {
    EXIT.load(Ordering::Relaxed)
}

#[no_mangle]
extern "C" fn pyxel_port_clear_exit() {
    EXIT.store(false, Ordering::Relaxed);
}

#[no_mangle]
extern "C" fn port_expect_screen(w: u32, h: u32) {
    memory::expect_screen(w as usize, h as usize);
}

#[no_mangle]
extern "C" fn port_psram_free() -> u32 {
    memory::psram_free() as u32
}
#[no_mangle]
extern "C" fn port_sram_free() -> u32 {
    memory::internal_free() as u32
}

#[no_mangle]
extern "C" fn pyxel_port_set_vpad(_mode: i32) {}

// ---------------------------------------------------------------------------
// Pyxel's port: sound. Core 1 calls `pyxel_port_audio_fill`; Pyxel guards what
// both cores use with `pyxel_port_audio_lock`.

/// The core that holds the lock, plus one; how often.
static LOCK_OWNER: AtomicU32 = AtomicU32::new(0);
static LOCK_DEPTH: AtomicU32 = AtomicU32::new(0);
static AUDIO_RATE: AtomicU32 = AtomicU32::new(0);
static VOLUME: AtomicI32 = AtomicI32::new(70);

static DRAWS: AtomicU32 = AtomicU32::new(0);
static DRAW_US: AtomicU32 = AtomicU32::new(0);
static SOUND_US: AtomicU32 = AtomicU32::new(0);
static SOUND_LONGEST: AtomicU32 = AtomicU32::new(0);
static SAMPLES: AtomicU32 = AtomicU32::new(0);
static PEAK: AtomicU32 = AtomicU32::new(0);

extern "C" {
    fn pyxel_port_audio_fill(buf: *mut i16, len: u32);
    fn mpy_main(heap: *mut u8, heap_size: u32, stack_size: u32) -> !;
    fn malloc(n: usize) -> *mut u8;
}

/// The partition with the user's games. Only core 0 uses it.
static mut FILES: Option<storage::Shared> = None;

fn files() -> Option<&'static storage::Shared> {
    unsafe { (*core::ptr::addr_of!(FILES)).as_ref() }
}

#[no_mangle]
extern "C" fn port_files_size() -> u32 {
    files().map_or(0, |f| flashfs::flash::Flash::size(&*f.borrow()))
}

#[no_mangle]
unsafe extern "C" fn port_files_read(offset: u32, to: *mut u8, len: u32) -> bool {
    let to = core::slice::from_raw_parts_mut(to, len as usize);
    files().is_some_and(|f| flashfs::Storage::read(&mut *f.borrow_mut(), offset, to))
}

#[no_mangle]
extern "C" fn port_usb_drive() -> ! {
    drive::request(drive::Wish::Drive)
}

/// What the list says about the game before this start: 0 nothing, 1 it needed
/// too much memory, 2 it stopped inside of Pyxel.
static LAST_WORD: AtomicU32 = AtomicU32::new(0);
static IN_GAME: AtomicBool = AtomicBool::new(false);
#[no_mangle]
extern "C" fn port_in_game(yes: bool) {
    IN_GAME.store(yes, Ordering::Relaxed);
}
#[no_mangle]
extern "C" fn port_last_word() -> u32 {
    LAST_WORD.swap(0, Ordering::Relaxed)
}

/// The Python games in the firmware (python/mkromfs.py).
#[repr(C, align(16))]
struct Aligned<T: ?Sized>(T);
const ROMFS_BYTES: usize = include_bytes!("../../lib/romfs.bin").len();
#[no_mangle]
#[allow(non_upper_case_globals)]
static port_romfs: Aligned<[u8; ROMFS_BYTES]> =
    Aligned(*include_bytes!("../../lib/romfs.bin"));
#[no_mangle]
#[allow(non_upper_case_globals)]
static port_romfs_size: u32 = ROMFS_BYTES as u32;

/// Memory for Python's objects, in PSRAM.
/// Python asks for more when it is full (python/port.c).
const PYTHON_HEAP: usize = 1024 * 1024;
/// Of core 0's stack, for what Python calls: Pyxel, and interrupts.
const STACK_FOR_PYXEL: usize = 6 * 1024;

fn try_lock_audio() -> bool {
    let me = Cpu::current() as u32 + 1;
    let free = LOCK_OWNER.load(Ordering::Relaxed) == me
        || LOCK_OWNER.compare_exchange(0, me, Ordering::Acquire, Ordering::Relaxed).is_ok();
    if free {
        LOCK_DEPTH.fetch_add(1, Ordering::Relaxed);
    }
    free
}

#[no_mangle]
extern "C" fn pyxel_port_audio_lock() {
    while !try_lock_audio() {
        core::hint::spin_loop();
    }
}

#[no_mangle]
extern "C" fn pyxel_port_audio_unlock() {
    if LOCK_DEPTH.fetch_sub(1, Ordering::Relaxed) == 1 {
        LOCK_OWNER.store(0, Ordering::Release);
    }
}

#[no_mangle]
extern "C" fn pyxel_port_audio_start(rate: u32, buffer: u32) -> bool {
    info!("sound: {} Hz from Pyxel (buffer {}), {} Hz to the USB", rate, buffer, AUDIO_HZ);
    AUDIO_RATE.store(rate, Ordering::Release);
    true
}

#[no_mangle]
extern "C" fn pyxel_port_audio_pause(_paused: bool) {}

#[no_mangle]
extern "C" fn pyxel_port_audio_stop() {
    AUDIO_RATE.store(0, Ordering::Release);
    // Until core 1 has finished the piece it is working on.
    pyxel_port_audio_lock();
    pyxel_port_audio_unlock();
}

#[no_mangle]
extern "C" fn tab5_board_audio_get_volume() -> i32 {
    VOLUME.load(Ordering::Relaxed)
}

#[no_mangle]
extern "C" fn tab5_board_audio_volume(percent: i32) {
    VOLUME.store(percent.clamp(0, 100), Ordering::Relaxed);
}

const CHUNK: usize = 32;

static USB_US: AtomicU32 = AtomicU32::new(0);

/// What core 1 is doing.
#[derive(Clone, Copy)]
enum Phase {
    Idle,
    Start,
    Lines,
    Sound,
    End,
}
static LATE: [AtomicU32; 5] = [const { AtomicU32::new(0) }; 5];

struct Core1 {
    usb: usb_composite::UsbComposite,
    phase: Phase,
    /// When USB was served last, and when there was a computer last.
    served: u64,
    lonely: u64,
    samples: [i16; CHUNK],
    /// Interleaved stereo at `AUDIO_HZ`: up to 2 for each sample of Pyxel.
    out: [i16; CHUNK * 4],
    last: i32,
    resample: u32,
    /// When sound was made last, if nobody on the computer listens.
    made: u64,
}

impl Core1 {
    /// The computer fetches sound once per millisecond, and whoever comes late
    /// loses that one. Therefore this is called after every two lines for the
    /// panel, after every piece of sound, and between the steps before a
    /// picture. `LATE` counts by what it had to wait for.
    #[inline(never)]
    fn serve_usb(&mut self) {
        let start = port_now_us();
        if start > self.served + 900 {
            LATE[self.phase as usize].fetch_add(1, Ordering::Relaxed);
        }
        self.usb.poll();
        // No computer has come in five seconds: leave the bus for a moment
        // and come back, so that it looks again.
        if usb_composite::USB_STATUS.load(Ordering::Relaxed) & 1 != 0 {
            self.lonely = start;
        } else if start > self.lonely + 5_000_000 {
            usb_composite::soft_disconnect(true);
            if start > self.lonely + 5_200_000 {
                usb_composite::soft_disconnect(false);
                self.lonely = start;
            }
        }
        self.served = port_now_us();
        USB_US.fetch_add((self.served - start) as u32, Ordering::Relaxed);
    }

    /// What comes next, for `LATE`.
    fn enter(&mut self, phase: Phase) {
        self.phase = phase;
    }

    /// Make `CHUNK` samples and put them into the USB's buffer, unless core 0
    /// is just changing the sound.
    #[esp_hal::ram]
    fn make_sound(&mut self, rate: u32, wanted: bool) {
        if !try_lock_audio() {
            return;
        }
        let start = port_now_us();
        let me = self as *mut Self;
        MAKING_SOUND.store(me, Ordering::Relaxed);
        unsafe { pyxel_port_audio_fill((*me).samples.as_mut_ptr(), CHUNK as u32) };
        MAKING_SOUND.store(core::ptr::null_mut(), Ordering::Relaxed);
        pyxel_port_audio_unlock();
        SAMPLES.fetch_add(CHUNK as u32, Ordering::Relaxed);
        let volume = VOLUME.load(Ordering::Relaxed);
        let (mut n, mut peak) = (0, 0);
        for &s in &self.samples {
            let s = s as i32 * volume / 100;
            peak = peak.max(s.unsigned_abs());
            while self.resample < AUDIO_HZ && n + 2 <= self.out.len() {
                let v = (self.last + (s - self.last) * (self.resample / 32) as i32 / (AUDIO_HZ / 32) as i32) as i16;
                self.out[n..n + 2].copy_from_slice(&[v, v]);
                n += 2;
                self.resample += rate;
            }
            self.resample -= AUDIO_HZ;
            self.last = s;
        }
        PEAK.fetch_max(peak, Ordering::Relaxed);
        if wanted {
            self.usb.push_pcm(&self.out[..n]);
        }
        let us = (port_now_us() - start) as u32;
        SOUND_US.fetch_add(us, Ordering::Relaxed);
        SOUND_LONGEST.fetch_max(us, Ordering::Relaxed);
    }
}

/// Set while Pyxel makes sound on core 1.
static MAKING_SOUND: AtomicPtr<Core1> = AtomicPtr::new(core::ptr::null_mut());

/// Pyxel calls this in anything that may take longer on core 1, and while it
/// waits for core 0: the computer goes on fetching sound meanwhile.
#[no_mangle]
extern "C" fn pyxel_port_breathe() {
    let me = MAKING_SOUND.load(Ordering::Relaxed);
    if Cpu::current() == Cpu::AppCpu && !me.is_null() {
        // SAFETY: core 1 itself set it, in make_sound(), which does not touch
        // what is used here until Pyxel returns.
        unsafe {
            if port_now_us() > (*me).served + 300 {
                (*me).serve_usb();
            }
        }
    }
}

impl display::TickHook for Core1 {
    fn quick(&mut self) {
        self.serve_usb();
        self.enter(Phase::Start);
    }

    fn on_tick(&mut self) {
        self.serve_usb();
        self.enter(Phase::Lines);
        let rate = AUDIO_RATE.load(Ordering::Acquire);
        if rate == 0 {
            return;
        }
        let now = port_now_us();
        let streaming = usb_composite::USB_AUDIO_STREAMING.load(Ordering::Acquire);
        if streaming {
            self.made = now;
            // About 24 ms ahead.
            if self.usb.pcm_len_frames() >= 768 {
                return;
            }
        } else {
            // Nobody listens, but the music has to go on: at the same pace.
            self.usb.clear_pcm();
            let step = CHUNK as u64 * 1_000_000 / rate as u64;
            if now > self.made + 100_000 {
                self.made = now;
            }
            if now < self.made + step {
                return;
            }
            self.made += step;
        }
        self.enter(Phase::Sound);
        self.make_sound(rate, streaming);
        self.serve_usb();
        self.enter(Phase::Lines);
    }
}

const CORE1_STACK_SIZE: usize = 8192;
static mut CORE1_STACK: MaybeUninit<Stack<CORE1_STACK_SIZE>> = MaybeUninit::uninit();
static mut SCALER: MaybeUninit<picture::Scaler> = MaybeUninit::uninit();

/// Three small squares in the black border below the picture: is there a
/// computer, has it opened the serial port (the page with the pad), does it
/// fetch the sound?
fn show_usb(lcd: &mut Lcd<'_>, hook: &mut Core1) {
    const OFF: u16 = 0x3186;
    const ON: u16 = 0x07E0;
    let status = usb_composite::USB_STATUS.load(Ordering::Relaxed);
    static SHOWN: AtomicU32 = AtomicU32::new(0);
    let n = SHOWN.fetch_add(1, Ordering::Relaxed);
    // Again and again, because a change of the view erases them.
    if n % 5 == 0 {
        let k = n as usize / 5 % 3;
        for i in 0..4 {
            lcd.rect(6 + k * 12, H - 14 + i * 2, 8, 2, if status >> k & 1 != 0 { ON } else { OFF });
            hook.serve_usb();
        }
    }
}

fn core1_main(mut lcd: Box<Lcd<'static>>, mut me: Core1) -> ! {
    let scaler = unsafe { (*core::ptr::addr_of_mut!(SCALER)).write(picture::Scaler::new()) };
    loop {
        me.on_tick();
        me.enter(Phase::Idle);
        if !picture::FULL.load(Ordering::Acquire) {
            short_pause();
            continue;
        }
        me.enter(Phase::Start);
        let start = port_now_us();
        let mut view = View::Smooth;
        for _ in 0..VIEW.load(Ordering::Relaxed) % 3 {
            view = view.next();
        }
        // SAFETY: core 0 leaves `FRONT` alone while `FULL` is set.
        let front = unsafe { &*core::ptr::addr_of!(picture::FRONT) };
        let tone = (TONE.load(Ordering::Relaxed) == 1) as u8;
        if tone != lcd.tone {
            lcd.set_tone(tone, &mut me);
        }
        scaler.draw(&mut lcd, front, view, &mut me);
        picture::FULL.store(false, Ordering::Release);
        me.enter(Phase::End);
        show_usb(&mut lcd, &mut me);
        DRAWS.fetch_add(1, Ordering::Relaxed);
        DRAW_US.fetch_add((port_now_us() - start) as u32, Ordering::Relaxed);
    }
}

// ---------------------------------------------------------------------------

/// Write and read back the whole PSRAM. Returns the number of bad words.
fn test_psram(start: *mut u8, size: usize) -> usize {
    let p = start as *mut u32;
    let pattern = |i: usize| (i as u32).wrapping_mul(0x9E37_79B9) ^ 0xA5A5_5A5A;
    for i in 0..size / 4 {
        unsafe { p.add(i).write_volatile(pattern(i)) };
    }
    (0..size / 4).filter(|&i| unsafe { p.add(i).read_volatile() } != pattern(i)).count()
}

extern "C" {
    fn __default_exception(cause: u32, frame: *mut u32);
}

/// Atomic instructions done here, since the last report.
static ATOMICS: AtomicU32 = AtomicU32::new(0);

/// Two exceptions are no errors. (`frame`: PC, PS, A0 to A15, ...)
///
/// newlib's `setjmp` (Python's exceptions use it) asks the system to write the
/// callers' registers to their places on the stack: "syscall" with A2 = 0.
/// Saving the registers for the exception has done that already, so that
/// there is nothing left but to go on.
///
/// The ESP32-S3 has no atomic access to PSRAM. In Pyxel's library, the
/// instruction for that is replaced by one that does not exist
/// (trap-atomics.py), and this does what was meant: if the word holds
/// SCOMPARE1, store the register; the register gets the old word.
#[no_mangle]
#[esp_hal::ram]
unsafe extern "C" fn __exception(cause: u32, frame: *mut u32) {
    const ILLEGAL: u32 = 0;
    const SYSCALL: u32 = 1;
    const A0: usize = 2;
    const SCOMPARE1: usize = 25;
    let pc = frame.read();
    if cause == ILLEGAL {
        // The memory for code can only be read as whole words.
        let words = (pc & !3) as *const u32;
        let two = words.read() as u64 | (words.add(1).read() as u64) << 32;
        let code = (two >> ((pc & 3) * 8)) as u32 & 0xFF_FFFF;
        if code & 0xF00F == 0x3002 {
            let word = (frame.add(A0 + (code >> 8 & 15) as usize).read() + (code >> 16 << 2)) as *mut u32;
            let register = frame.add(A0 + (code >> 4 & 15) as usize);
            critical_section::with(|_| {
                let old = word.read_volatile();
                if old == frame.add(SCOMPARE1).read() {
                    word.write_volatile(register.read());
                }
                register.write(old);
            });
            ATOMICS.fetch_add(1, Ordering::Relaxed);
            frame.write(pc + 3);
            return;
        }
    }
    if cause == SYSCALL && frame.add(A0 + 2).read() == 0 {
        frame.write(pc + 3);
    } else {
        __default_exception(cause, frame);
    }
}

/// Does the replaced instruction (see `__exception`) do its work on a word in
/// PSRAM? This is `s32c1i a9, a8, 0` after trap-atomics.py.
unsafe fn test_atomics(word: *mut u32) -> bool {
    let swap = |expected: u32, new: u32| {
        let mut old = new;
        core::arch::asm!(
            "wsr.scompare1 {0}", ".byte 0x92, 0x38, 0x00",
            in(reg) expected, in("a8") word, inout("a9") old
        );
        old
    };
    word.write_volatile(5);
    swap(5, 7) == 5 && word.read_volatile() == 7 && swap(5, 9) == 7 && word.read_volatile() == 7
}

/// Pyxel uses the FPU on both cores.
fn enable_fpu() {
    unsafe { core::arch::asm!("wsr.cpenable {0}", "rsync", in(reg) 1u32) };
}

#[main]
fn main() -> ! {
    unsafe {
        let here = 0u32;
        paint_stack(0, (core::ptr::addr_of!(here) as *mut u32).sub(256));
        paint_stack(1, core::ptr::null_mut::<u32>().wrapping_sub(1));
        let _ = log::set_logger_racy(&LOGGER);
        log::set_max_level_racy(log::LevelFilter::Info);
    }
    let peripherals = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::max()));
    let reason = reset_reason(Cpu::ProCpu);
    let (starts, ended_at, panic_line) = trace::begin();
    let wish = drive::take_request();
    info!("pyxel-esp32s3 {} start (reset_reason={:?})", env!("CARGO_PKG_VERSION"), reason);
    info!("start {} since power on, the one before ended at step {:02X} (panic: line {})", starts, ended_at, panic_line);

    unsafe {
        static mut SRAM: MaybeUninit<[u8; SRAM_HEAP]> = MaybeUninit::uninit();
        memory::add_sram(core::ptr::addr_of_mut!(SRAM) as *mut u8, SRAM_HEAP);
    }
    // After it, so that small pieces do not go here first: a game's screen of
    // 320 x 180 dots needs one large gap.
    esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: 65536);

    let dc = Output::new(peripherals.GPIO2, Level::High, OutputConfig::default());
    let rst = Output::new(peripherals.GPIO1, Level::High, OutputConfig::default());
    let spi =
        Spi::new(peripherals.SPI2, SpiConfig::default().with_frequency(Rate::from_mhz(LCD_MHZ)).with_mode(Mode::_0))
            .unwrap()
            .with_sck(peripherals.GPIO41)
            .with_mosi(peripherals.GPIO42)
            .with_cs(peripherals.GPIO3)
            .with_dma(peripherals.DMA_CH0)
            .with_buffers(dma_rx_buffer!(64).unwrap(), dma_tx_buffer!(64).unwrap());
    let tx_a = dma_tx_buffer!(display::BAND_BYTES).unwrap();
    let tx_b = dma_tx_buffer!(display::BAND_BYTES).unwrap();
    let mut lcd = Box::new(Lcd::new(spi, dc, rst, tx_a, tx_b));
    lcd.init();
    lcd.fill(BLUE);
    for (i, n) in [starts, reason.map_or(0, |r| r as u32), ended_at].into_iter().enumerate() {
        trace::show(&mut lcd, 16 + i * 44, 176, n, 0xFFFF, BLUE);
    }
    info!("panel: SPI {} MHz", LCD_MHZ);
    trace::step(1);

    // 40 MHz needs no timing tuning (esp-hal 1.2 does not do the tuning that
    // 80 MHz octal PSRAM needs); the flash runs at 40 MHz as well.
    let psram = Psram::new(
        peripherals.PSRAM,
        PsramConfig {
            mode: PsramMode::OctalSpi,
            flash_frequency: FlashFreq::FlashFreq40m,
            ram_frequency: SpiRamFreq::Freq40m,
            ..Default::default()
        },
    );
    trace::step(2);
    let (start, size) = psram.raw_parts();
    if size == 0 {
        fail(&mut lcd, "PSRAM not found");
    }
    let t = Instant::now();
    let bad = test_psram(start, size);
    info!("PSRAM: {} bytes at {:p}, test {} bad words in {} ms", size, start, bad, t.elapsed().as_millis());
    if bad != 0 {
        fail(&mut lcd, &format!("PSRAM test: {} bad words", bad));
    }
    if !unsafe { test_atomics(start as *mut u32) } {
        fail(&mut lcd, "atomic instructions in PSRAM do not work");
    }
    info!("atomic instructions in PSRAM: ok");
    extern "C" {
        fn pyxel_tri_check() -> f32;
    }
    info!("quick 1/x of the FPU: off by {:e} at most", unsafe { pyxel_tri_check() });
    let boot = Input::new(peripherals.GPIO0, InputConfig::default().with_pull(Pull::Up));
    let want_drive = wish == drive::Wish::Drive || (boot.is_low() && !cfg!(feature = "qemu"));
    LAST_WORD.store(
        match wish {
            drive::Wish::NoMemory => 1,
            drive::Wish::Stopped => 2,
            _ => 0,
        },
        Ordering::Relaxed,
    );

    // A USB drive needs the PSRAM for what the computer writes.
    // If the last start got stuck here (the RST button leads to this line),
    // the program stays in the flash: slower, but known to work.
    let program = if want_drive || ended_at == 0x10 || cfg!(feature = "flash-only") {
        0
    } else {
        trace::step(0x10);
        let t = Instant::now();
        extern "C" {
            static _cold_start: u8;
            static _cold_end: u8;
        }
        let games = port_romfs.0.as_ptr_range();
        let leave = [
            (games.start as usize, games.end as usize),
            (&raw const _cold_start as usize, &raw const _cold_end as usize),
        ];
        let n = unsafe { fetch::from_psram(start, size, &leave) };
        trace::step(0x11);
        info!("the program runs from PSRAM: {} bytes, copied in {} ms", n, t.elapsed().as_millis());
        n
    };
    unsafe {
        esp_alloc::HEAP.add_region(esp_alloc::HeapRegion::new(start, size - program, esp_alloc::MemoryCapability::External.into()));
    }
    trace::step(3);

    match storage::open_partition(FlashStorage::new(peripherals.FLASH)) {
        Ok(part) => {
            info!("files: {} bytes", flashfs::flash::Flash::size(&*part.borrow()));
            if want_drive {
                let usb = Usb::new_fs(peripherals.USB_FS, peripherals.GPIO20, peripherals.GPIO19);
                drive::run(&mut lcd, part, usb, &boot, drive::Reason::Asked);
            }
            unsafe { FILES = Some(part) };
        }
        Err(e) => error!("{}", e),
    }

    unsafe {
        (*core::ptr::addr_of_mut!(BUTTONS)).boot_down = boot.is_low();
        (*core::ptr::addr_of_mut!(BUTTONS)).boot = Some(boot);
    }
    let (usb_fs, usb_dp, usb_dm) = (peripherals.USB_FS, peripherals.GPIO20, peripherals.GPIO19);
    let mut cpu_control = CpuControl::new(peripherals.CPU_CTRL);
    // SAFETY: a stack needs no first value.
    let stack = unsafe { (*core::ptr::addr_of_mut!(CORE1_STACK)).assume_init_mut() };
    let _core1 = cpu_control
        .start_app_core(stack, move || {
            enable_fpu();
            usb_composite::USB_CDC_ACTIVE.store(true, Ordering::Release);
            let before = usb_composite::other_device_off();
            let usb = usb_composite::UsbComposite::new(Usb::new_fs(usb_fs, usb_dp, usb_dm));
            usb_composite::other_device_done(before);
            let now = port_now_us();
            core1_main(lcd, Core1 {
                usb,
                phase: Phase::Idle,
                served: now,
                lonely: now,
                samples: [0; CHUNK],
                out: [0; CHUNK * 4],
                last: 0,
                resample: 0,
                made: 0,
            });
        })
        .unwrap();
    info!("core 1 started; SRAM free {} B", memory::internal_free());
    enable_fpu();
    trace::step(0x30);
    unsafe {
        let heap = malloc(PYTHON_HEAP);
        if heap.is_null() {
            panic!("no memory for Python");
        }
        let here = 0u32;
        let stack = core::ptr::addr_of!(here) as usize - stack_range(0).0 as usize;
        info!("stack of core 0: {} B free", stack);
        mpy_main(heap, PYTHON_HEAP as u32, (stack - STACK_FOR_PYXEL) as u32)
    }
}
