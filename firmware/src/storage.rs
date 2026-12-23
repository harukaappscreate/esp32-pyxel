//! The flash partition with the user's games: a FAT16 volume, which the
//! computer fills in USB drive mode (`drive`) and MicroPython reads
//! (python/modboard.c).
//!
//! Copyright (c) 2026 haruka_apps. MIT License. (From esp32-x68k, same
//! author, without writing while core 1 runs.)
//!
//! Everything that changes the flash goes through `Partition`, which cannot
//! reach anything outside its partition (bootloader, partition table and the
//! program itself).

use alloc::rc::Rc;
use alloc::string::String;
use core::cell::RefCell;
use esp_bootloader_esp_idf::partitions::{self, DataPartitionSubType, PartitionType};
use esp_storage::FlashStorage;
use flashfs::flash::{Flash, PAGE, SECTOR};
use flashfs::Storage;

/// Byte-addressed access to one flash partition.
pub struct Partition {
    flash: FlashStorage<'static>,
    base: u32,
    len: u32,
}

/// Erasing and writing: only while core 1 does not run (`drive`). Then nothing
/// can be read from the flash, which includes program code.
impl Flash for Partition {
    fn size(&self) -> u32 {
        self.len
    }
    fn read(&mut self, offset: u32, buf: &mut [u8]) -> bool {
        Storage::read(self, offset, buf)
    }
    fn erase_sector(&mut self, offset: u32) -> bool {
        let n = SECTOR as u32;
        if offset % n != 0 || offset >= self.len || self.len - offset < n {
            return false;
        }
        self.flash.erase(self.base + offset, self.base + offset + n).is_ok()
    }
    fn program(&mut self, offset: u32, data: &[u8]) -> bool {
        if data.len() > PAGE || offset > self.len || self.len - offset < data.len() as u32 {
            return false;
        }
        // From aligned internal RAM (the stack), not from PSRAM.
        #[repr(align(4))]
        struct Aligned([u8; PAGE]);
        let mut page = Aligned([0xFF; PAGE]);
        page.0[..data.len()].copy_from_slice(data);
        self.flash.write_nor(self.base + offset, &page.0[..data.len()]).is_ok()
    }
}

impl Storage for Partition {
    fn read(&mut self, offset: u32, buf: &mut [u8]) -> bool {
        if offset as u64 + buf.len() as u64 > self.len as u64 {
            return false;
        }
        self.flash.read(self.base + offset, buf).is_ok()
    }
}

pub type Shared = Rc<RefCell<Partition>>;

/// The partition for `usbdrive::cache` (core 1 does not run then).
pub struct Raw(pub Shared);

impl Flash for Raw {
    fn size(&self) -> u32 {
        Flash::size(&*self.0.borrow())
    }
    fn read(&mut self, offset: u32, buf: &mut [u8]) -> bool {
        Storage::read(&mut *self.0.borrow_mut(), offset, buf)
    }
    fn erase_sector(&mut self, offset: u32) -> bool {
        self.0.borrow_mut().erase_sector(offset)
    }
    fn program(&mut self, offset: u32, data: &[u8]) -> bool {
        self.0.borrow_mut().program(offset, data)
    }
}

/// Find the partition for files (data, FAT) in the partition table.
pub fn open_partition(flash: FlashStorage<'static>) -> Result<Shared, String> {
    // Safety: core 1 does not run while the flash is written.
    let mut flash = unsafe { flash.multicore_ignore() };
    let mut buf = [0u8; partitions::PARTITION_TABLE_MAX_LEN];
    let table = partitions::read_partition_table(&mut flash, &mut buf)
        .map_err(|e| alloc::format!("partition table: {:?}", e))?;
    let found = table
        .iter()
        .find(|p| matches!(p.partition_type(), PartitionType::Data(DataPartitionSubType::Fat)))
        .map(|p| (p.offset(), p.len()));
    let (base, len) = found.ok_or("no partition for files (data, fat)")?;
    Ok(Rc::new(RefCell::new(Partition { flash, base, len })))
}
