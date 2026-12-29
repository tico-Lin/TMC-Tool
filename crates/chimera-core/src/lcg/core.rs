//! Scalar JavaRng — exact emulation of java.util.Random.

use super::constants::{A, C, MASK, SEED_XOR};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct JavaRng {
    state: u64,
}

impl JavaRng {
    #[inline(always)]
    #[must_use]
    pub fn from_seed(world_seed: i64) -> Self {
        Self {
            state: (world_seed as u64 ^ SEED_XOR) & MASK,
        }
    }

    #[inline(always)]
    #[must_use]
    pub fn from_state(state48: u64) -> Self {
        debug_assert!(state48 <= MASK);
        Self {
            state: state48 & MASK,
        }
    }

    #[inline(always)]
    #[must_use]
    pub fn state(&self) -> u64 {
        self.state
    }

    #[inline(always)]
    pub fn next_bits(&mut self, bits: u32) -> u32 {
        self.state = self.state.wrapping_mul(A).wrapping_add(C) & MASK;
        (self.state >> (48 - bits)) as u32
    }

    #[inline(always)]
    pub fn next_int(&mut self) -> i32 {
        self.next_bits(32) as i32
    }

    #[inline(always)]
    pub fn next_int_bounded(&mut self, bound: u32) -> u32 {
        assert!(
            bound > 0 && bound <= 0x7FFF_FFFF,
            "bound must be positive and fit in signed 32-bit int"
        );
        if bound.is_power_of_two() {
            let bits = self.next_bits(31) as u64;
            return ((bound as u64 * bits) >> 31) as u32;
        }
        loop {
            let bits = self.next_bits(31) as i32;
            let val = bits % (bound as i32);
            if bits.wrapping_sub(val).wrapping_add(bound as i32 - 1) >= 0 {
                return val as u32;
            }
        }
    }

    #[inline(always)]
    pub fn next_long(&mut self) -> i64 {
        let hi = self.next_bits(32) as i32 as i64;
        let lo = self.next_bits(32) as i32 as i64;
        (hi << 32).wrapping_add(lo)
    }

    #[inline(always)]
    pub fn next_float(&mut self) -> f32 {
        self.next_bits(24) as f32 * f32::from_bits(0x3380_0000)
    }

    #[inline(always)]
    pub fn next_double(&mut self) -> f64 {
        let hi = self.next_bits(26) as u64;
        let lo = self.next_bits(27) as u64;
        ((hi << 27) | lo) as f64 * (1.0_f64 / (1u64 << 53) as f64)
    }

    #[inline(always)]
    pub fn next_bool(&mut self) -> bool {
        self.next_bits(1) != 0
    }

    #[inline(always)]
    pub fn skip(&mut self, k: u64) {
        self.state = super::advance::lcg_advance_k(self.state, k);
    }

    #[inline(always)]
    pub fn skip_back(&mut self, k: u64) {
        self.state = super::advance::lcg_advance_k_inverse(self.state, k);
    }
}

impl Default for JavaRng {
    fn default() -> Self {
        Self::from_seed(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lcg::constants::MASK;

    const SEED0_NEXT_INT: [i32; 20] = [
        -1155484576,
        -723955400,
        1033096058,
        -1690734402,
        -1557280266,
        1327362106,
        -1930858313,
        502539523,
        -1728529858,
        -938301587,
        1431162155,
        1085665355,
        1654374947,
        -1661998771,
        -65105105,
        -73789608,
        -518907128,
        99135751,
        -252332814,
        755814641,
    ];
    const SEED0_NEXT_INT_10: [u32; 20] =
        [0, 8, 9, 7, 5, 3, 1, 1, 9, 4, 7, 7, 3, 2, 5, 4, 4, 5, 1, 0];
    const SEED42_NEXT_LONG: [i64; 5] = [
        -5025562857975149833,
        -5843495416241995736,
        5694868678511409995,
        5111195811822994797,
        -6169532649852302182,
    ];

    #[test]
    fn test_next_int_seed0_regression() {
        let mut rng = JavaRng::from_seed(0);
        for (i, &expected) in SEED0_NEXT_INT.iter().enumerate() {
            assert_eq!(rng.next_int(), expected, "[{i}]");
        }
    }
    #[test]
    fn test_next_int_bounded_seed0_regression() {
        let mut rng = JavaRng::from_seed(0);
        for (i, &expected) in SEED0_NEXT_INT_10.iter().enumerate() {
            assert_eq!(rng.next_int_bounded(10), expected, "[{i}]");
        }
    }
    #[test]
    fn test_next_long_seed42_regression() {
        let mut rng = JavaRng::from_seed(42);
        for (i, &expected) in SEED42_NEXT_LONG.iter().enumerate() {
            assert_eq!(rng.next_long(), expected, "[{i}]");
        }
    }
    #[test]
    fn test_state_mask_invariant() {
        let mut rng = JavaRng::from_seed(i64::MAX);
        for _ in 0..100_000 {
            rng.next_bits(32);
            assert!(rng.state <= MASK);
        }
    }
    #[test]
    fn test_next_int_bounded_power_of_two() {
        for &seed in &[0i64, 1, -1, 999_999] {
            let mut rng = JavaRng::from_seed(seed);
            for bound in [2u32, 4, 8, 16, 32, 64, 128, 256] {
                let v = rng.next_int_bounded(bound);
                assert!(v < bound);
            }
        }
    }
    #[test]
    fn test_next_float_range() {
        let mut r = JavaRng::from_seed(777);
        for _ in 0..100_000 {
            let f = r.next_float();
            assert!((0.0..1.0).contains(&f));
        }
    }
    #[test]
    fn test_next_double_range() {
        let mut r = JavaRng::from_seed(888);
        for _ in 0..100_000 {
            let d = r.next_double();
            assert!((0.0..1.0).contains(&d));
        }
    }
    #[test]
    fn test_skip_equivalence() {
        for k in [0u64, 1, 7, 100, 999, 65536] {
            let mut seq = JavaRng::from_seed(0xCAFE_BABE_i64);
            for _ in 0..k {
                seq.next_bits(1);
            }
            let mut skipped = JavaRng::from_seed(0xCAFE_BABE_i64);
            skipped.skip(k);
            assert_eq!(seq.state, skipped.state, "skip({k})");
        }
    }
    #[test]
    fn test_skip_back_equivalence() {
        let mut fwd = JavaRng::from_seed(0xDEAD_BEEF_i64);
        fwd.skip(500);
        let mut back = fwd;
        back.skip_back(500);
        assert_eq!(JavaRng::from_seed(0xDEAD_BEEF_i64).state, back.state);
    }
}
