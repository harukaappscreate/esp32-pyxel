// What the table of depths holds for each dot of the screen.
//
// Pyxel keeps the depth of the projection (-1 near, 1 far) as an f32. With the
// feature "small_depth", for boards with little fast memory, it is a u16: a
// small floating point number (4 bits exponent, 12 bits mantissa) of 2 near / w,
// so that the steps are 1/4096 or less of the distance everywhere.
//
// Copyright (c) 2026 haruka_apps. MIT License.

#[cfg(not(feature = "small_depth"))]
mod kind {
    pub type Cell = f32;
    pub const FAR: Cell = f32::INFINITY;

    pub fn set_range(_near: f32, _far: f32, _ortho: bool) {}
    /// even = (k - z) * s, where it is so (tri.c)
    pub fn range() -> (f32, f32) {
        (0.0, 0.0)
    }
    /// Something that changes evenly over the screen if the depth does.
    #[inline(always)]
    pub fn even(z: f32) -> f32 {
        z
    }
    #[inline(always)]
    pub fn cell(even: f32) -> Cell {
        even
    }
    /// Is this at or behind what the table holds?
    #[inline(always)]
    pub fn behind(new: Cell, old: Cell) -> bool {
        new >= old
    }
    #[inline(always)]
    pub fn read(cell: Cell) -> f32 {
        cell
    }
}

#[cfg(feature = "small_depth")]
mod kind {
    pub type Cell = u16;
    pub const FAR: Cell = 0;
    const SHIFT: u32 = 11;
    /// 2^-15
    const BASE: i32 = 0x3800_0000 >> SHIFT;

    // even = (k - z) * s
    static mut RANGE: (f32, f32) = (1.0, 0.99);

    pub fn set_range(near: f32, far: f32, ortho: bool) {
        let wide = far - near;
        let (k, s) = if ortho || !(near > 0.0 && wide > 0.0 && far.is_finite()) {
            (1.0, 0.99)
        } else {
            (1.0 + 2.0 * near / wide, 0.99 * wide / far)
        };
        // Never less than 2^-14 (z = 1): below 2^-15 there are no numbers.
        let range = (f32::max(k, 1.0 + 6.2e-5 / s), s);
        // SAFETY: only Pyxel's thread draws.
        unsafe { *core::ptr::addr_of_mut!(RANGE) = range };
    }
    pub fn range() -> (f32, f32) {
        unsafe { *core::ptr::addr_of!(RANGE) }
    }
    #[inline(always)]
    pub fn even(z: f32) -> f32 {
        let (k, s) = range();
        (k - z) * s
    }
    #[inline(always)]
    pub fn cell(even: f32) -> Cell {
        // (Never 0: that is what nothing was drawn on.)
        (((even.to_bits() as i32) >> SHIFT) - BASE).max(1) as u16
    }
    #[inline(always)]
    pub fn behind(new: Cell, old: Cell) -> bool {
        new <= old
    }
    pub fn read(cell: Cell) -> f32 {
        if cell == FAR {
            return f32::INFINITY;
        }
        let (k, s) = range();
        let even = f32::from_bits((((i32::from(cell) + BASE) << SHIFT) + (1 << (SHIFT - 1))) as u32);
        k - even / s
    }
}

pub use kind::*;

#[cfg(all(test, feature = "small_depth"))]
mod tests {
    use super::*;

    #[test]
    fn steps_are_small_everywhere() {
        for (near, far) in [(0.1_f32, 1000.0_f32), (0.1, 420.0), (0.5, 60.0), (0.01, 100.0), (1.0, 5000.0), (0.01, 1000.0)] {
            set_range(near, far, false);
            let z = |w: f64| ((f64::from(far) + f64::from(near)) / (f64::from(far) - f64::from(near)) - 2.0 * f64::from(far) * f64::from(near) / ((f64::from(far) - f64::from(near)) * w)) as f32;
            let mut w = f64::from(near);
            let mut last = u16::MAX;
            let mut worst = 0.0_f64;
            while w < f64::from(far) {
                let c = cell(even(z(w)));
                assert!(c >= 1 && c <= last, "{near} {far} {w}: {c} after {last}");
                last = c;
                let back = f64::from(read(c));
                let w2 = 2.0 * f64::from(far) * f64::from(near) / (f64::from(far) - f64::from(near)) / ((f64::from(far) + f64::from(near)) / (f64::from(far) - f64::from(near)) - back);
                worst = worst.max((w2 / w - 1.0).abs());
                w *= 1.0007;
            }
            println!("triangle: near {near} far {far}: distance is off by {:.3} % at most, last cell {last}", worst * 100.0);
            assert!(worst < 0.002);
        }
    }
}
