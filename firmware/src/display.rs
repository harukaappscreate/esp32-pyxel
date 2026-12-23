//! ILI9341 (320x240, SPI).
//!
//! Copyright (c) 2026 haruka_apps. MIT License.
//!
//! Wiring (fixed): SCK=GPIO41, MOSI=GPIO42, DC=GPIO2, RESET=GPIO1, CS=GPIO3,
//! LED to 3V3 (always on). MISO is not connected.

use crate::messages::Message;
use esp_hal::dma::DmaTxBuf;
use esp_hal::gpio::Output;
use esp_hal::spi::master::SpiDma;
use esp_hal::time::{Duration, Instant};
use esp_hal::Blocking;

pub const W: usize = 320;
pub const H: usize = 240;

/// Lines sent per GDMA transfer (2 lines = 1,280 B max = ~256 us at 40 MHz SPI).
pub const BAND: usize = 2;
pub const BAND_BYTES: usize = W * 2 * BAND;

/// Callback invoked between GDMA bands to keep USB and audio live without
/// allocating closures in Flash.
pub trait TickHook {
    fn on_tick(&mut self);
    /// The part of it that cannot wait at all.
    fn quick(&mut self) {}
}

impl TickHook for () {
    #[inline(always)]
    fn on_tick(&mut self) {}
}

pub struct Lcd<'d> {
    spi: Option<SpiDma<'d, Blocking>>,
    dc: Output<'d>,
    rst: Output<'d>,
    tx_a: Option<DmaTxBuf>,
    tx_b: Option<DmaTxBuf>,
    pub rotate180: bool,
    /// Colour setting, see `set_tone`.
    pub tone: u8,
}

/// Number of colour settings.
pub const TONES: u8 = 3;

impl<'d> Lcd<'d> {
    pub fn new(
        spi: SpiDma<'d, Blocking>,
        dc: Output<'d>,
        rst: Output<'d>,
        tx_a: DmaTxBuf,
        tx_b: DmaTxBuf,
    ) -> Self {
        Lcd {
            spi: Some(spi),
            dc,
            rst,
            tx_a: Some(tx_a),
            tx_b: Some(tx_b),
            rotate180: false,
            tone: 0,
        }
    }

    fn cmd(&mut self, c: u8, data: &[u8]) {
        let spi = self.spi.as_mut().unwrap();
        self.dc.set_low();
        let _ = spi.write(&[c]);
        if !data.is_empty() {
            self.dc.set_high();
            let _ = spi.write(data);
        }
    }

    fn write_buf_repeat(&mut self, len: usize, count: usize) {
        self.write_buf_repeat_with_hook(len, count, &mut ());
    }

    fn write_buf_repeat_with_hook<T: TickHook>(&mut self, len: usize, count: usize, hook: &mut T) {
        let mut spi = self.spi.take().unwrap();
        let mut buf = self.tx_a.take().unwrap();
        buf.set_length(len);
        for _ in 0..count {
            let xfer = match spi.write_buffer(len, buf) {
                Ok(x) => x,
                Err(_) => panic!("SPI DMA write failed"),
            };
            hook.on_tick();
            let (s, b) = xfer.wait();
            spi = s;
            buf = b;
        }
        self.spi = Some(spi);
        self.tx_a = Some(buf);
    }

    /// Double-buffered non-blocking GDMA loop: fills the next band while DMA
    /// transmits the previous band and calls `on_tick` to keep USB/audio live.
    fn stream_bands(
        &mut self,
        bands: usize,
        band_bytes: usize,
        mut fill_band: impl FnMut(usize, &mut [u8]),
        mut on_tick: impl FnMut(),
    ) {
        let spi = self.spi.take().unwrap();
        let mut cur_buf = self.tx_a.take().unwrap();
        let mut alt_buf = self.tx_b.take().unwrap();

        cur_buf.set_length(band_bytes);
        fill_band(0, &mut cur_buf.as_mut_slice()[..band_bytes]);
        let mut xfer = match spi.write_buffer(band_bytes, cur_buf) {
            Ok(x) => x,
            Err(_) => panic!("SPI DMA start failed"),
        };
        on_tick();

        for band in 1..bands {
            alt_buf.set_length(band_bytes);
            fill_band(band, &mut alt_buf.as_mut_slice()[..band_bytes]);
            on_tick();
            let (spi_back, done_buf) = xfer.wait();
            xfer = match spi_back.write_buffer(band_bytes, alt_buf) {
                Ok(x) => x,
                Err(_) => panic!("SPI DMA chain failed"),
            };
            alt_buf = done_buf;
        }

        let (spi_back, done_buf) = xfer.wait();
        on_tick();
        self.spi = Some(spi_back);
        self.tx_a = Some(done_buf);
        self.tx_b = Some(alt_buf);
    }

    pub fn init(&mut self) {
        self.init_with_hook(&mut ());
    }

    /// Takes about half a second, during which `hook` is called all the time.
    #[cold]
    #[inline(never)]
    fn init_with_hook<T: TickHook>(&mut self, hook: &mut T) {
        let mut pause = |ms: u64| {
            let start = Instant::now();
            while start.elapsed() < Duration::from_millis(ms) {
                hook.on_tick();
            }
        };
        self.rst.set_high();
        pause(5);
        self.rst.set_low();
        pause(20);
        self.rst.set_high();
        pause(150);
        self.cmd(0x01, &[]); // software reset
        pause(150);
        self.cmd(0xCB, &[0x39, 0x2C, 0x00, 0x34, 0x02]);
        self.cmd(0xCF, &[0x00, 0xC1, 0x30]);
        self.cmd(0xE8, &[0x85, 0x00, 0x78]);
        self.cmd(0xEA, &[0x00, 0x00]);
        self.cmd(0xED, &[0x64, 0x03, 0x12, 0x81]);
        self.cmd(0xF7, &[0x20]);
        self.cmd(0xC0, &[0x23]);
        self.cmd(0xC1, &[0x10]);
        self.cmd(0xC5, &[0x3E, 0x28]);
        self.cmd(0xC7, &[0x86]);
        self.set_rotation(false);
        self.cmd(0x3A, &[0x55]); // 16 bits per pixel
        self.cmd(0xB1, &[0x00, 0x1F]); // ~61 Hz frame rate
        self.cmd(0xB6, &[0x08, 0x82, 0x27]);
        self.cmd(0x11, &[]); // sleep out
        pause(120);
        self.cmd(0x29, &[]); // display on
        pause(20);
        self.tone = 0;
    }

    /// Colour setting: 0 = the panel's own gamma curve, 1 = the curve used by
    /// most ILI9341 drivers, 2 = the same with stronger colours.
    #[cold]
    #[inline(never)]
    pub fn set_tone<T: TickHook>(&mut self, tone: u8, hook: &mut T) {
        if tone == 0 && self.tone != 0 {
            // Back to the panel's own curve: only a reset does that.
            self.init_with_hook(hook);
        } else if tone != 0 && self.tone == 0 {
            self.cmd(0xF2, &[0x00]); // no 3-gamma
            self.cmd(0x26, &[0x01]);
            self.cmd(0xE0, &[0x0F, 0x31, 0x2B, 0x0C, 0x0E, 0x08, 0x4E, 0xF1, 0x37, 0x07, 0x10, 0x03, 0x0E, 0x09, 0x00]);
            self.cmd(0xE1, &[0x00, 0x0E, 0x14, 0x03, 0x11, 0x07, 0x31, 0xC1, 0x48, 0x08, 0x0F, 0x0C, 0x31, 0x36, 0x0F]);
        }
        self.tone = tone;
    }

    /// Landscape, optionally turned by 180 degrees.
    pub fn set_rotation(&mut self, rotate180: bool) {
        self.rotate180 = rotate180;
        // MADCTL: MV (row/column exchange) | BGR, with MX/MY for 180 degrees.
        let madctl = if rotate180 { 0x20 | 0x08 | 0xC0 } else { 0x20 | 0x08 };
        self.cmd(0x36, &[madctl]);
    }

    fn window(&mut self, x0: u16, y0: u16, x1: u16, y1: u16) {
        self.cmd(0x2A, &[(x0 >> 8) as u8, x0 as u8, (x1 >> 8) as u8, x1 as u8]);
        self.cmd(0x2B, &[(y0 >> 8) as u8, y0 as u8, (y1 >> 8) as u8, y1 as u8]);
    }

    /// Fill the whole panel with one colour (RGB565).
    pub fn fill(&mut self, colour: u16) {
        self.fill_with_hook(colour, &mut ());
    }

    /// Fill the whole panel with one colour while invoking `hook` between DMA chunks.
    fn fill_with_hook<T: TickHook>(&mut self, colour: u16, hook: &mut T) {
        {
            let buf = self.tx_a.as_mut().unwrap();
            for px in buf.as_mut_slice()[..BAND_BYTES].chunks_exact_mut(2) {
                px[0] = (colour >> 8) as u8;
                px[1] = colour as u8;
            }
        }
        self.window(0, 0, (W - 1) as u16, (H - 1) as u16);
        self.cmd(0x2C, &[]);
        self.dc.set_high();
        self.write_buf_repeat_with_hook(BAND_BYTES, H / BAND, hook);
    }

    /// Draw a message, every dot `scale` dots wide and high.
    pub fn text(&mut self, x: usize, y: usize, m: &Message, scale: usize, fg: u16, bg: u16) {
        let w = m.width as usize;
        let row_bytes = w * scale * 2;
        if row_bytes > BAND_BYTES || x + w * scale > W || y + 16 * scale > H {
            return;
        }
        self.window(x as u16, y as u16, (x + w * scale - 1) as u16, (y + 16 * scale - 1) as u16);
        self.cmd(0x2C, &[]);
        self.dc.set_high();
        for row in m.bits.chunks(w / 8) {
            let buf = self.tx_a.as_mut().unwrap();
            for (i, px) in buf.as_mut_slice()[..row_bytes].chunks_exact_mut(2).enumerate() {
                let dot = i / scale;
                let on = row[dot / 8] >> (7 - dot % 8) & 1 != 0;
                px.copy_from_slice(&(if on { fg } else { bg }).to_be_bytes());
            }
            self.write_buf_repeat(row_bytes, scale);
        }
    }

    /// Fill a small rectangle (row by row using the DMA buffer).
    pub fn rect(&mut self, x: usize, y: usize, w: usize, h: usize, colour: u16) {
        let w = w.min(W);
        let row_bytes = w * 2;
        {
            let buf = self.tx_a.as_mut().unwrap();
            for px in buf.as_mut_slice()[..row_bytes].chunks_exact_mut(2) {
                px[0] = (colour >> 8) as u8;
                px[1] = colour as u8;
            }
        }
        self.window(x as u16, y as u16, (x + w - 1) as u16, (y + h - 1) as u16);
        self.cmd(0x2C, &[]);
        self.dc.set_high();
        self.write_buf_repeat(row_bytes, h);
    }

    /// Send `h` lines of 320 dots that `fill(line, out)` makes (RGB565, high
    /// byte first), beginning at line `y`; `h` is even. `hook` is called for
    /// every two lines, about every 0.25 ms.
    pub fn stream<T: TickHook>(&mut self, y: usize, h: usize, mut fill: impl FnMut(usize, &mut [u16]), hook: &mut T) {
        // Getting ready takes longer than one would think: do not make the
        // others wait for all of it.
        hook.quick();
        self.window(0, y as u16, (W - 1) as u16, (y + h - 1) as u16);
        hook.quick();
        self.cmd(0x2C, &[]);
        self.dc.set_high();
        hook.quick();
        self.stream_bands(
            h / BAND,
            BAND_BYTES,
            |band, dst| {
                // SAFETY: the DMA buffers are aligned to words.
                let dst = unsafe { core::slice::from_raw_parts_mut(dst.as_mut_ptr() as *mut u16, W * BAND) };
                for (i, row) in dst.chunks_exact_mut(W).enumerate() {
                    fill(band * BAND + i, row);
                }
            },
            || hook.on_tick(),
        );
    }
}
