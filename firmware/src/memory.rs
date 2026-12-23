//! `malloc` for Pyxel.
//!
//! Copyright (c) 2026 haruka_apps. MIT License.
//!
//! There is little fast memory (internal SRAM). A part of it is only for the
//! two pieces that are used for every dot: Pyxel's screen and the depths of the
//! 3D pictures. If small pieces were in there, too, the next game would not
//! find a place without gaps. The other part is for small pieces; when it is
//! full (many models), and for all other large ones, there is PSRAM.

use core::alloc::Layout;
use core::sync::atomic::{AtomicU32, AtomicU8, AtomicUsize, Ordering};
use enumset::EnumSet;
use esp_alloc::{EspHeap, HeapRegion, MemoryCapability, HEAP};

/// "Small" in bytes.
const SMALL: usize = 4096;
/// The part for the screen and the depths: enough for both of a game with
/// 256 x 144 dots, or for the depths of 320 x 180.
const SCREENS_SIZE: usize = 320 * 180 * 2 + 96;
static SCREENS: EspHeap = EspHeap::empty();
static SCREENS_AT: AtomicUsize = AtomicUsize::new(0);

/// Where shall the game's screen and depths be? Sizes, and one of the places.
static SCREEN: (AtomicUsize, AtomicU8) = (AtomicUsize::new(0), AtomicU8::new(PSRAM));
static DEPTH: (AtomicUsize, AtomicU8) = (AtomicUsize::new(0), AtomicU8::new(PSRAM));
const PSRAM: u8 = 0;
const WITH_SMALL: u8 = 1;
const IN_SCREENS: u8 = 2;
/// SRAM that a screen among the small pieces must leave for them.
const RESERVE: usize = 12 * 1024;
/// Before each piece: its size, and how far behind the start of the piece that
/// `malloc` returned it begins (0, except from `posix_memalign`).
const HEAD: usize = 16;

/// Bytes in small and in large pieces, both in SRAM, and in PSRAM.
pub static SMALL_BYTES: AtomicU32 = AtomicU32::new(0);
pub static LARGE_BYTES: AtomicU32 = AtomicU32::new(0);
/// Something did not get its memory.
pub static FAILED: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
pub static PSRAM_BYTES: AtomicU32 = AtomicU32::new(0);

fn caps(c: MemoryCapability) -> EnumSet<MemoryCapability> {
    c.into()
}

/// `size` bytes of SRAM at `start`: a part for the screens, the rest for small
/// pieces, together with what is in `HEAP` already.
///
/// # Safety
/// Nobody else uses this memory.
pub unsafe fn add_sram(start: *mut u8, size: usize) {
    let internal = || caps(MemoryCapability::Internal);
    SCREENS.add_region(HeapRegion::new(start, SCREENS_SIZE, internal()));
    SCREENS_AT.store(start as usize, Ordering::Relaxed);
    HEAP.add_region(HeapRegion::new(start.add(SCREENS_SIZE), size - SCREENS_SIZE, internal()));
}

/// The next game's screen will have this size. (The last game's screen is not
/// yet given back.)
pub fn expect_screen(w: usize, h: usize) {
    empty_pool();
    let (screen, depth) = (w * h, w * h * 2);
    let places = if screen + depth + 2 * HEAD <= SCREENS_SIZE {
        (IN_SCREENS, IN_SCREENS)
    } else if depth + HEAD <= SCREENS_SIZE {
        (WITH_SMALL, IN_SCREENS)
    } else if screen + HEAD <= SCREENS_SIZE {
        (IN_SCREENS, PSRAM)
    } else {
        (PSRAM, PSRAM)
    };
    SCREEN.0.store(screen, Ordering::Relaxed);
    SCREEN.1.store(places.0, Ordering::Relaxed);
    DEPTH.0.store(depth, Ordering::Relaxed);
    DEPTH.1.store(places.1, Ordering::Relaxed);
}

pub fn internal_free() -> usize {
    HEAP.free_caps(caps(MemoryCapability::Internal))
}

pub fn psram_free() -> usize {
    HEAP.free_caps(caps(MemoryCapability::External))
}

/// Memory in SRAM for this piece, or null.
unsafe fn alloc_sram(n: usize, layout: Layout) -> *mut u8 {
    let internal = caps(MemoryCapability::Internal);
    if n <= SMALL {
        return HEAP.alloc_caps(internal, layout);
    }
    for (size, place) in [&SCREEN, &DEPTH] {
        if size.load(Ordering::Relaxed) != n {
            continue;
        }
        // Once: other pieces of the same size are something else.
        size.store(0, Ordering::Relaxed);
        match place.load(Ordering::Relaxed) {
            IN_SCREENS => return SCREENS.alloc_caps(internal, layout),
            WITH_SMALL if internal_free() >= n + RESERVE => return HEAP.alloc_caps(internal, layout),
            _ => {}
        }
    }
    core::ptr::null_mut()
}

fn counter(p: *mut u8, n: usize) -> &'static AtomicU32 {
    if (p as usize) < 0x3FC0_0000 {
        &PSRAM_BYTES
    } else if n <= SMALL {
        &SMALL_BYTES
    } else {
        &LARGE_BYTES
    }
}

/// A piece with its head. Always a multiple of 16: smaller gaps would be of no
/// use to anybody.
fn layout(n: usize) -> Layout {
    unsafe { Layout::from_size_align_unchecked((n + HEAD).next_multiple_of(HEAD), HEAD) }
}

/// The smallest pieces come and go very often (the engine's vectors): core 0
/// keeps some that it has given back, by size in units of 16 bytes. The next
/// one of this size is there without a search, and without a lock. Only pieces
/// in SRAM: kept ones in PSRAM would cut the room for the next game's large
/// pieces to bits.
struct Pool {
    first: [*mut u8; POOLED],
    count: [u8; POOLED],
}
const POOLED: usize = 13;
/// Not more bytes than this of one size.
const POOL_BYTES: usize = 1024;
static mut POOL: Pool = Pool { first: [core::ptr::null_mut(); POOLED], count: [0; POOLED] };

/// None on core 1.
///
/// # Safety
/// Only for this moment: no interrupt uses `malloc`.
unsafe fn pool() -> Option<&'static mut Pool> {
    (esp_hal::system::Cpu::current() as usize == 0).then(|| &mut *core::ptr::addr_of_mut!(POOL))
}

/// Give back what is kept.
fn empty_pool() {
    let Some(pool) = (unsafe { pool() }) else { return };
    for units in 0..POOLED {
        while !pool.first[units].is_null() {
            let p = pool.first[units];
            unsafe {
                pool.first[units] = *(p as *mut *mut u8);
                core::alloc::GlobalAlloc::dealloc(&HEAP, p, layout(units * HEAD - HEAD));
            }
        }
        pool.count[units] = 0;
    }
}

extern "C" {
    /// Python's garbage collection, when there is no memory left (port.c).
    fn port_rescue() -> bool;
}

#[no_mangle]
unsafe extern "C" fn malloc(n: usize) -> *mut u8 {
    get(n, true)
}

/// For Python's memory: if there is none, this is no failure.
#[no_mangle]
unsafe extern "C" fn port_try_malloc(n: usize) -> *mut u8 {
    get(n, false)
}

unsafe fn get(n: usize, must: bool) -> *mut u8 {
    if n > isize::MAX as usize - 2 * HEAD {
        return core::ptr::null_mut();
    }
    let layout = layout(n);
    let units = layout.size() / HEAD;
    if let (true, Some(pool)) = (units < POOLED, pool()) {
        let p = pool.first[units];
        if !p.is_null() {
            pool.first[units] = *(p as *mut *mut u8);
            pool.count[units] -= 1;
            counter(p, n).fetch_add(n as u32, Ordering::Relaxed);
            (p as *mut [usize; 2]).write([n, 0]);
            return p.add(HEAD);
        }
    }
    let mut p = alloc_sram(n, layout);
    if p.is_null() {
        p = HEAP.alloc_caps(caps(MemoryCapability::External), layout);
    }
    if p.is_null() && must && port_rescue() {
        log::info!("memory: {} bytes needed, collected Python's garbage: {} B free", n, psram_free());
        p = HEAP.alloc_caps(caps(MemoryCapability::External), layout);
    }
    if p.is_null() && !must {
        return p;
    }
    if p.is_null() {
        log::error!("no memory for {} bytes; PSRAM: {} B in use, {} B free", n, PSRAM_BYTES.load(Ordering::Relaxed), psram_free());
        FAILED.store(true, Ordering::Relaxed);
        return p;
    }
    static TOLD: AtomicU32 = AtomicU32::new(0);
    if n > SMALL && TOLD.fetch_add(1, Ordering::Relaxed) < 12 || p as usize >= 0x3FC0_0000 && n > SMALL {
        log::info!("memory: {} bytes at {:p} ({})", n, p, if (p as usize) < 0x3FC0_0000 { "PSRAM" } else { "SRAM" });
    }
    counter(p, n).fetch_add(n as u32, Ordering::Relaxed);
    (p as *mut [usize; 2]).write([n, 0]);
    if must && n >= LOADED {
        LAST_LOADED.store((crate::port_now_us() / 1000) as u32, Ordering::Relaxed);
    }
    if must && (p as usize) < 0x3FC0_0000 {
        keep_some();
    }
    p.add(HEAD)
}

/// When the engine got its last piece of this size: it loads something.
const LOADED: usize = 16 * 1024;
static LAST_LOADED: AtomicU32 = AtomicU32::new(0);

/// Has nothing been loaded for some seconds? Then Python may use more memory.
#[no_mangle]
extern "C" fn port_settled() -> bool {
    (crate::port_now_us() / 1000) as u32 - LAST_LOADED.load(Ordering::Relaxed) > 5000
}

/// The sound (on core 1) cannot collect Python's garbage when it needs memory:
/// so do it before nothing is left. Not again until much more is in use.
const KEEP: usize = 256 * 1024;
unsafe fn keep_some() {
    static AGAIN: AtomicU32 = AtomicU32::new(0);
    if psram_free() >= KEEP {
        AGAIN.store(0, Ordering::Relaxed);
    } else if PSRAM_BYTES.load(Ordering::Relaxed) >= AGAIN.load(Ordering::Relaxed) {
        port_rescue();
        AGAIN.store(PSRAM_BYTES.load(Ordering::Relaxed) + 48 * 1024, Ordering::Relaxed);
    }
}

/// zlib asks for pieces that begin at multiples of 64.
#[no_mangle]
unsafe extern "C" fn posix_memalign(out: *mut *mut u8, align: usize, n: usize) -> i32 {
    const EINVAL: i32 = 22;
    const ENOMEM: i32 = 12;
    if !align.is_power_of_two() || align > 1024 {
        return EINVAL;
    }
    let whole = if align <= HEAD { n } else { n + align };
    let p = malloc(whole);
    if p.is_null() {
        return ENOMEM;
    }
    let gap = p.align_offset(align);
    if gap != 0 {
        (p.add(gap - HEAD) as *mut [usize; 2]).write([n, gap]);
    }
    *out = p.add(gap);
    0
}

#[no_mangle]
unsafe extern "C" fn free(p: *mut u8) {
    if p.is_null() {
        return;
    }
    let [_, gap] = (p.sub(HEAD) as *mut [usize; 2]).read();
    let p = p.sub(gap + HEAD);
    let n = (p as *mut usize).read();
    counter(p, n).fetch_sub(n as u32, Ordering::Relaxed);
    let units = layout(n).size() / HEAD;
    if let (true, true, Some(pool)) = (units < POOLED, p as usize >= 0x3FC0_0000, pool()) {
        if (pool.count[units] as usize) < POOL_BYTES / (units * HEAD) {
            *(p as *mut *mut u8) = pool.first[units];
            pool.first[units] = p;
            pool.count[units] += 1;
            return;
        }
    }
    let screens = SCREENS_AT.load(Ordering::Relaxed);
    let heap = if (screens..screens + SCREENS_SIZE).contains(&(p as usize)) { &SCREENS } else { &HEAP };
    core::alloc::GlobalAlloc::dealloc(heap, p, layout(n));
}

#[no_mangle]
unsafe extern "C" fn realloc(p: *mut u8, n: usize) -> *mut u8 {
    if p.is_null() {
        return malloc(n);
    }
    let old = (p.sub(HEAD) as *mut usize).read();
    let q = malloc(n);
    if !q.is_null() {
        core::ptr::copy_nonoverlapping(p, q, old.min(n));
        free(p);
    }
    q
}
