use std::cell::RefCell;
use std::f32::consts::PI;

#[cfg(not(feature = "small_memory"))]
use noise::{NoiseFn, Perlin};
use rand::{RngExt, SeedableRng};
use rand_xoshiro::Xoshiro256StarStar;

use crate::pyxel::Pyxel;

const DEG_TO_RAD: f32 = PI / 180.0;
const RAD_TO_DEG: f32 = 180.0 / PI;

thread_local! {
    static RNG: RefCell<Xoshiro256StarStar> = RefCell::new(new_rng());
    static PERLIN: RefCell<Perlin> = RefCell::new(new_perlin());
}

impl Pyxel {
    // Basic math

    pub fn ceil(x: f32) -> i32 {
        x.ceil() as i32
    }

    pub fn floor(x: f32) -> i32 {
        x.floor() as i32
    }

    pub fn sqrt(x: f32) -> f32 {
        x.sqrt()
    }

    pub fn sin(deg: f32) -> f32 {
        (deg * DEG_TO_RAD).sin()
    }

    pub fn cos(deg: f32) -> f32 {
        (deg * DEG_TO_RAD).cos()
    }

    pub fn atan2(y: f32, x: f32) -> f32 {
        f32::atan2(y, x) * RAD_TO_DEG
    }

    // Random

    pub fn random_seed(seed: u32) {
        with_rng(|rng| *rng = Xoshiro256StarStar::seed_from_u64(seed as u64));
    }

    pub fn random_int(min: i32, max: i32) -> i32 {
        let (min, max) = if min < max { (min, max) } else { (max, min) };
        with_rng(|rng| rng.random_range(min..=max))
    }

    pub fn random_float(min: f32, max: f32) -> f32 {
        let (min, max) = if min < max { (min, max) } else { (max, min) };
        with_rng(|rng| rng.random_range(min..=max))
    }

    // Noise

    pub fn noise_seed(seed: u32) {
        with_perlin(|perlin| *perlin = Perlin::new(seed));
    }

    #[cfg(not(feature = "small_memory"))]
    pub fn noise(x: f32, y: f32, z: f32) -> f32 {
        with_perlin(|perlin| perlin.get([x as f64, y as f64, z as f64]) as f32)
    }

    #[cfg(feature = "small_memory")]
    pub fn noise(x: f32, y: f32, z: f32) -> f32 {
        with_perlin(|perlin| perlin.get(x, y, z))
    }
}

/// The same noise as that of the `noise` crate (Perlin, three dimensions),
/// for chips that have no `f64`: it is calculated with `f32`.
#[cfg(feature = "small_memory")]
struct Perlin([u8; 256]);

#[cfg(feature = "small_memory")]
impl Perlin {
    fn new(seed: u32) -> Self {
        use noise::permutationtable::{NoiseHasher, PermutationTable};
        let table = PermutationTable::new(seed);
        Self(std::array::from_fn(|i| table.hash(&[i as isize]) as u8))
    }

    fn get(&self, x: f32, y: f32, z: f32) -> f32 {
        fn split(v: f32) -> (usize, f32) {
            let mut i = v as i32; // as `noise`: rounded down
            if v < i as f32 {
                i = i.wrapping_sub(1);
            }
            (i as usize, v - i as f32)
        }
        fn curve(t: f32) -> f32 {
            let t = t.clamp(0.0, 1.0);
            t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
        }
        fn mix(a: f32, b: f32, t: f32) -> f32 {
            a + (b - a) * t
        }
        let ((cx, x), (cy, y), (cz, z)) = (split(x), split(y), split(z));
        let hash = |i: usize| self.0[i & 255] as usize;
        let edge = |dx: usize, dy: usize, dz: usize| {
            let (x, y, z) = (x - dx as f32, y - dy as f32, z - dz as f32);
            let h = hash(hash(hash(cx.wrapping_add(dx)) ^ (cy.wrapping_add(dy) & 255)) ^ (cz.wrapping_add(dz) & 255));
            match h & 15 {
                0 | 12 => x + y,
                1 | 13 => y - x,
                2 => x - y,
                3 => -x - y,
                4 => x + z,
                5 => z - x,
                6 => x - z,
                7 => -x - z,
                8 => y + z,
                9 | 14 => z - y,
                10 => y - z,
                _ => -y - z,
            }
        };
        let (u, v, w) = (curve(x), curve(y), curve(z));
        let side = |dx| {
            mix(
                mix(edge(dx, 0, 0), edge(dx, 0, 1), w),
                mix(edge(dx, 1, 0), edge(dx, 1, 1), w),
                v,
            )
        };
        (mix(side(0), side(1), u) * 1.154_700_5).clamp(-1.0, 1.0)
    }
}

// Helpers

fn new_rng() -> Xoshiro256StarStar {
    Xoshiro256StarStar::from_rng(&mut rand::rng())
}

fn with_rng<T>(f: impl FnOnce(&mut Xoshiro256StarStar) -> T) -> T {
    RNG.with(|rng| f(&mut rng.borrow_mut()))
}

fn new_perlin() -> Perlin {
    Perlin::new(rand::rng().random())
}

fn with_perlin<T>(f: impl FnOnce(&mut Perlin) -> T) -> T {
    PERLIN.with(|perlin| f(&mut perlin.borrow_mut()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_state_is_isolated_between_threads() {
        Pyxel::random_seed(123);
        let expected = Pyxel::random_int(i32::MIN, i32::MAX);

        Pyxel::random_seed(123);
        std::thread::spawn(|| {
            Pyxel::random_seed(999);
            Pyxel::random_int(i32::MIN, i32::MAX);
        })
        .join()
        .unwrap();

        assert_eq!(Pyxel::random_int(i32::MIN, i32::MAX), expected);
    }

    #[cfg(feature = "small_memory")]
    #[test]
    fn noise_is_that_of_the_crate() {
        use noise::NoiseFn;
        let real = noise::Perlin::new(77);
        Pyxel::noise_seed(77);
        let mut most = 0.0f32;
        for i in 0..200_000 {
            let f = |k: i32| ((i * k) % 4001 - 2000) as f32 * 0.013;
            let (x, y, z) = (f(17), f(31), f(7));
            let a = real.get([x as f64, y as f64, z as f64]) as f32;
            most = most.max((a - Pyxel::noise(x, y, z)).abs());
        }
        assert!(most < 2e-5, "{most}");
    }

    #[test]
    fn noise_state_is_isolated_between_threads() {
        const POINT: (f32, f32, f32) = (1.5, 2.5, 3.5);
        Pyxel::noise_seed(123);
        let expected = Pyxel::noise(POINT.0, POINT.1, POINT.2);

        Pyxel::noise_seed(123);
        std::thread::spawn(|| {
            Pyxel::noise_seed(999);
            Pyxel::noise(POINT.0, POINT.1, POINT.2);
        })
        .join()
        .unwrap();

        assert_eq!(Pyxel::noise(POINT.0, POINT.1, POINT.2), expected);
    }
}
