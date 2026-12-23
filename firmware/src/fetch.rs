//! The program runs from PSRAM.
//!
//! The flash gives 10 MB/s (DIO, 40 MHz), the PSRAM 80 MB/s (octal, both
//! edges, 40 MHz). What the caches do not hold comes from there much sooner.
//! The pages (64 KB) with instructions and constants are copied, and the
//! table that says where an address lies (MMU) points to the copies then.
//! ESP-IDF can do the same (CONFIG_SPIRAM_FETCH_INSTRUCTIONS).
//!
//! Copyright (c) 2026 haruka_apps. MIT License.

use esp_hal::ram;

const PAGE: usize = 0x1_0000;
const DATA: usize = 0x3C00_0000; // the data bus; instructions are at 0x4200_0000
const TABLE: *mut u32 = 0x600C_5000 as *mut u32; // one entry for both of them
const STATE: *const u32 = 0x600C_4130 as *const u32; // EXTMEM_CACHE_STATE
const INVALID: u32 = 1 << 14;
const IN_PSRAM: u32 = 1 << 15;

extern "C" {
    fn Cache_WriteBack_All();
    fn Cache_Invalidate_ICache_All();
    #[link_name = "rom_Cache_Suspend_ICache"]
    fn Cache_Suspend_ICache() -> u32;
    fn Cache_Resume_ICache(autoload: u32);
    #[link_name = "rom_Cache_Suspend_DCache"]
    fn Cache_Suspend_DCache() -> u32;
    fn Cache_Resume_DCache(autoload: u32);
}

/// Copy the program to the end of the PSRAM (`size` bytes at `start`), except
/// the pages that lie completely in one of `leave` (from, to). Returns the
/// bytes in use there.
///
/// # Safety
/// Nothing else may run or use this memory: before core 1 starts.
pub unsafe fn from_psram(start: *mut u8, size: usize, leave: &[(usize, usize)]) -> usize {
    // (Instructions and data at the same place have the same page.)
    let page_of = |a: usize| (a & 0x01FF_FFFF) / PAGE;
    let stays = |i: usize| leave.iter().any(|&(from, to)| i >= page_of(from + PAGE - 1) && i < page_of(to));
    let mut page = size / PAGE;
    // The pages of the program are the first ones, the PSRAM comes next.
    for i in 0..(start as usize - DATA) / PAGE {
        let here = DATA + i * PAGE;
        if TABLE.add(i).read_volatile() & (INVALID | IN_PSRAM) != 0 || stays(i) {
            continue;
        }
        page -= 1;
        core::ptr::copy_nonoverlapping(here as *const u8, start.add(page * PAGE), PAGE);
        Cache_WriteBack_All();
        // `start` is page 0 of the PSRAM.
        point(i, page as u32 | IN_PSRAM);
    }
    size - page * PAGE
}

/// This one is in the SRAM: while it changes the table, no program can come
/// through the caches.
#[ram]
unsafe fn point(entry: usize, value: u32) {
    critical_section::with(|_| {
        let i = Cache_Suspend_ICache();
        let d = Cache_Suspend_DCache();
        // The ROM does not wait until the caches rest: both parts of the
        // state are 1 then. (A limit, for the simulator.)
        for _ in 0..10_000 {
            if STATE.read_volatile() & 0xFF_FFFF == 0x00_1001 {
                break;
            }
        }
        TABLE.add(entry).write_volatile(value);
        Cache_Invalidate_ICache_All();
        Cache_Resume_DCache(d);
        Cache_Resume_ICache(i);
    });
}
