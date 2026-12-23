// Outlines (Node.outline) for boards with little memory.
//
// outline_buffer.rs keeps 16 bytes and more for each dot. Here the dots of an
// outlined node only get a mark in the upper bits of their colour, which costs
// nothing while drawing (the palette hands it out). At the end of the picture
// each mark is taken away, and a dot beside a marked, nearer one gets the ink.
//
// The marks: 3 inks with up to 64 colours, 1 with up to 128, none with more.
// Nodes with the same ink are one shape.
//
// Copyright (c) 2026 haruka_apps. MIT License.

use super::depth::{self, Cell};
use super::raster::ClipRect;
use crate::image::Image;

#[derive(Default)]
pub struct Contour {
    /// The marks are above this bit; 0: there are none in this picture.
    shift: u32,
    ink: [Option<u8>; 3],
    /// The mark that the palette hands out now
    now: u8,
}

impl Contour {
    pub fn begin(&mut self) {
        *self = Self::default();
    }

    /// The mark for this ink (0: none).
    pub fn mark(&mut self, ink: i32) -> u8 {
        let Ok(ink) = u8::try_from(ink) else { return 0 };
        if self.shift == 0 {
            self.shift = match crate::colors().len() {
                0..=64 => 6,
                65..=128 => 7,
                _ => return 0,
            };
        }
        let room = (256 >> self.shift) - 1;
        for (k, place) in self.ink[..room].iter_mut().enumerate() {
            if place.is_none_or(|old| old == ink) {
                *place = Some(ink);
                return k as u8 + 1;
            }
        }
        room as u8
    }

    /// From now on everything that is drawn gets this mark.
    pub fn use_mark(&mut self, target: &mut Image, mark: u8) {
        if self.now == mark {
            return;
        }
        self.now = mark;
        let low = (1u8 << self.shift) - 1;
        let mark = mark << self.shift;
        let mut same = true;
        for (i, c) in target.palette.iter_mut().enumerate() {
            *c = *c & low | mark;
            same &= usize::from(*c) == i;
        }
        // (The colours beyond the marks are not in use.)
        target.palette_is_identity = same;
    }

    pub fn finish(&mut self, target: &mut Image, table: &[Cell], clip: ClipRect) {
        if self.shift == 0 {
            return;
        }
        self.now = 0;
        let shift = self.shift;
        self.shift = 0;
        let low = (1u8 << shift) - 1;
        for (i, c) in target.palette.iter_mut().enumerate() {
            *c = if i > usize::from(low) { i as u8 } else { *c & low };
        }
        target.palette_is_identity = target.palette.iter().enumerate().all(|(i, &c)| i == usize::from(c));
        if clip.left > clip.right || clip.top > clip.bottom {
            return;
        }
        let ink = self.ink.map(|c| c.map_or(0, |c| target.palette[usize::from(c)]));
        let wide = target.width() as usize;
        let (left, right) = (clip.left as usize, clip.right as usize);
        let n = right - left + 1;
        // The rows as they were drawn: above, this one (one dot more on both sides)
        let mut rows = [vec![0u8; n + 2], vec![0u8; n + 2]];
        let data = &mut target.canvas.data;
        // From the first marked dot to behind the last one
        let marks = u32::from(!low) * 0x0101_0101;
        let part = |row: &[u8]| -> (usize, usize) {
            let four = |c: &[u8]| c.try_into().map_or(!0, u32::from_ne_bytes) & marks != 0;
            match row.chunks(4).position(four) {
                None => (n, 0),
                Some(first) => (first * 4, row.rchunks(4).position(four).map_or(n, |k| n - k * 4)),
            }
        };
        let mut marked = [(n, 0); 2];
        rows[1][1..=n].copy_from_slice(&data[clip.top as usize * wide + left..][..n]);
        marked[1] = part(&rows[1][1..=n]);
        for y in clip.top as usize..=clip.bottom as usize {
            rows.swap(0, 1);
            marked.swap(0, 1);
            // rows[0] is this row now, and rows[1] the one above
            let start = y * wide + left;
            let last = y == clip.bottom as usize;
            let next = if last { (n, 0) } else { part(&data[start + wide..][..n]) };
            let first = marked[0].0.min(marked[1].0).min(next.0).saturating_sub(1);
            let end = (marked[0].1.max(marked[1].1).max(next.1) + 1).min(n);
            if first < end {
                let (this, above) = (&rows[0], &rows[1]);
                for x in first..end {
                    let c = this[x + 1];
                    let sides = [this[x], this[x + 2], above[x + 1], if last { 0 } else { data[start + wide + x] }];
                    // All with the same mark: nothing to draw here
                    let own = c >> shift;
                    let differ = (sides[0] ^ c) | (sides[1] ^ c) | (sides[2] ^ c) | (sides[3] ^ c);
                    if differ <= low {
                        if own != 0 {
                            data[start + x] = c & low;
                        }
                        continue;
                    }
                    let mut colour = c & low;
                    let at = start + x;
                    let mut best = table[at];
                    for (side, from) in sides.into_iter().zip([at.wrapping_sub(1), at + 1, at.wrapping_sub(wide), at + wide]) {
                        let other = side >> shift;
                        if other != 0 && other != own && !depth::behind(table[from], best) {
                            best = table[from];
                            colour = ink[usize::from(other) - 1];
                        }
                    }
                    data[at] = colour;
                }
            }
            if !last {
                // The next row, into the place of the one above
                rows[1][1..=n].copy_from_slice(&data[start + wide..][..n]);
                marked[1] = next;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Every dot on its own, straight from the rules
    #[test]
    fn test_contour_marks_and_inks() {
        let mut seed = 1u32;
        let mut random = |n: u32| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            (seed >> 16) % n
        };
        for round in 0..200 {
            let (w, h) = (1 + random(23) as usize, 1 + random(17) as usize);
            let image = Image::new(w as u32, h as u32);
            let mut target = image.borrow_mut();
            let mut contour = Contour::default();
            contour.begin();
            contour.shift = 6;
            contour.ink = [Some(7), Some(5), Some(9)];
            contour.use_mark(&mut target, 2);
            assert_eq!(target.palette[3], 3 | 2 << 6);
            let few = round % 4;
            let table: Vec<Cell> = (0..w * h).map(|_| depth::cell(depth::even(random(100) as f32 / 100.0))).collect();
            let dots: Vec<u8> = (0..w * h).map(|_| if random(1 + few * 8) == 0 { random(256) } else { random(16) } as u8).collect();
            target.canvas.data.copy_from_slice(&dots);
            let clip = ClipRect {
                left: random(w as u32) as i32 / 2,
                top: random(h as u32) as i32 / 2,
                right: (w - 1) as i32 - random(w as u32) as i32 / 2,
                bottom: (h - 1) as i32 - random(h as u32) as i32 / 2,
            };
            contour.finish(&mut target, &table, clip);
            assert!(target.palette_is_identity && target.palette[200] == 200);
            for y in 0..h as i32 {
                for x in 0..w as i32 {
                    let at = |x: i32, y: i32| y as usize * w + x as usize;
                    let own = dots[at(x, y)];
                    let mut want = own;
                    if clip.contains(x, y) {
                        want = own & 63;
                        let mut best = table[at(x, y)];
                        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                            let (x, y) = (x + dx, y + dy);
                            if clip.contains(x, y) {
                                let mark = dots[at(x, y)] >> 6;
                                if mark != 0 && mark != own >> 6 && !depth::behind(table[at(x, y)], best) {
                                    best = table[at(x, y)];
                                    want = [7, 5, 9][mark as usize - 1];
                                }
                            }
                        }
                    }
                    assert_eq!(target.canvas.data[at(x, y)], want, "round {round}, {x},{y} of {w}x{h}");
                }
            }
        }
    }
}
