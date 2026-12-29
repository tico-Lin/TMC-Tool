//! SIMD-vectorised LCG stepping (AVX-512 8-lane batch, AVX2 4-lane batch, and scalar fallback).

#[cfg(target_arch = "x86_64")]
pub use avx512::step_seeds_avx512;
#[cfg(target_arch = "x86_64")]
pub use avx2::step_seeds_avx2;
pub use scalar::step_seeds_scalar;

/// Steps a slice of 48-bit Java LCG seeds forward by 1 iteration.
/// Automatically selects AVX-512 (8 lanes), AVX2 (4 lanes), or scalar at runtime.
pub fn step_seeds(seeds: &mut [u64]) {
    #[cfg(target_arch = "x86_64")]
    {
        if is_x86_feature_detected!("avx512f") && is_x86_feature_detected!("avx512dq") {
            unsafe { avx512::step_seeds_avx512(seeds) };
            return;
        }
        if is_x86_feature_detected!("avx2") {
            unsafe { avx2::step_seeds_avx2(seeds) };
            return;
        }
    }
    scalar::step_seeds_scalar(seeds);
}

/// Steps a slice of 48-bit Java LCG seeds forward by `k` iterations in O(log k) time.
/// Uses runtime CPU vector dispatch (AVX-512 -> AVX2 -> Scalar).
pub fn step_seeds_k(seeds: &mut [u64], k: u64) {
    if k == 0 {
        return;
    }
    if k == 1 {
        step_seeds(seeds);
        return;
    }

    use crate::lcg::constants::{A, C};
    use crate::lcg::advance::affine_pow;
    let (ak, ck) = affine_pow(A, C, k);

    #[cfg(target_arch = "x86_64")]
    {
        if is_x86_feature_detected!("avx512f") && is_x86_feature_detected!("avx512dq") {
            unsafe { avx512::step_seeds_affine_avx512(seeds, ak, ck) };
            return;
        }
        if is_x86_feature_detected!("avx2") {
            unsafe { avx2::step_seeds_affine_avx2(seeds, ak, ck) };
            return;
        }
    }
    scalar::step_seeds_affine_scalar(seeds, ak, ck);
}

/// Fallback helper to advance seeds by k steps using scalar LCG.
pub fn step_seeds_k_scalar(seeds: &mut [u64], k: u64) {
    use crate::lcg::advance::lcg_advance_k;
    for s in seeds.iter_mut() {
        *s = lcg_advance_k(*s, k);
    }
}

pub mod scalar {
    use crate::lcg::constants::{A, C, MASK};

    #[inline]
    pub fn step_seeds_scalar(seeds: &mut [u64]) {
        step_seeds_affine_scalar(seeds, A, C);
    }

    #[inline]
    pub fn step_seeds_affine_scalar(seeds: &mut [u64], a: u64, c: u64) {
        for s in seeds.iter_mut() {
            *s = s.wrapping_mul(a).wrapping_add(c) & MASK;
        }
    }
}

#[cfg(target_arch = "x86_64")]
pub mod avx2 {
    use std::arch::x86_64::*;
    use crate::lcg::constants::{A, C, MASK};

    #[target_feature(enable = "avx2")]
    pub unsafe fn step_seeds_avx2(seeds: &mut [u64]) {
        step_seeds_affine_avx2(seeds, A, C);
    }

    #[target_feature(enable = "avx2")]
    pub unsafe fn step_seeds_affine_avx2(seeds: &mut [u64], a: u64, c: u64) {
        let len = seeds.len();
        let mut i = 0usize;
        let a_lo = (a & 0xFFFF_FFFF) as i32;
        let a_hi = (a >> 32) as i32;

        let va_lo = _mm256_set1_epi32(a_lo);
        let va_hi = _mm256_set1_epi32(a_hi);
        let vc = _mm256_set1_epi64x(c as i64);
        let vmask = _mm256_set1_epi64x(MASK as i64);

        while i + 4 <= len {
            let chunk = &mut seeds[i..i + 4];
            let vstate = _mm256_loadu_si256(chunk.as_ptr() as *const __m256i);
            let term1 = _mm256_mul_epu32(vstate, va_lo);
            let vstate_hi = _mm256_srli_epi64(vstate, 32);
            let term2_lo = _mm256_mul_epu32(vstate_hi, va_lo);
            let term2 = _mm256_slli_epi64(term2_lo, 32);
            let term3_lo = _mm256_mul_epu32(vstate, va_hi);
            let term3 = _mm256_slli_epi64(term3_lo, 32);
            let sum = _mm256_add_epi64(
                _mm256_add_epi64(_mm256_add_epi64(term1, term2), term3),
                vc,
            );
            let result = _mm256_and_si256(sum, vmask);
            _mm256_storeu_si256(chunk.as_mut_ptr() as *mut __m256i, result);
            i += 4;
        }

        while i < len {
            seeds[i] = seeds[i].wrapping_mul(a).wrapping_add(c) & MASK;
            i += 1;
        }
    }

    #[inline]
    pub(super) unsafe fn step_seeds_avx2_checked(seeds: &mut [u64]) {
        step_seeds_avx2(seeds);
    }

    #[allow(dead_code)]
    pub unsafe fn extract_bits_from_lanes(states: __m256i, bits: u32) -> [u32; 4] {
        let mut arr = [0u64; 4];
        _mm256_storeu_si256(arr.as_mut_ptr() as *mut _, states);
        let shift = 48u32.saturating_sub(bits);
        [
            (arr[0] >> shift) as u32,
            (arr[1] >> shift) as u32,
            (arr[2] >> shift) as u32,
            (arr[3] >> shift) as u32,
        ]
    }
}

#[cfg(target_arch = "x86_64")]
pub mod avx512 {
    use std::arch::x86_64::*;
    use crate::lcg::constants::{A, C, MASK};

    /// 8-lane 512-bit vectorised LCG step using native hardware 64-bit integer multiplier.
    #[target_feature(enable = "avx512f,avx512dq")]
    pub unsafe fn step_seeds_avx512(seeds: &mut [u64]) {
        step_seeds_affine_avx512(seeds, A, C);
    }

    /// 8-lane 512-bit vectorised affine LCG step: `s' = s * a + c (mod 2^48)`.
    #[target_feature(enable = "avx512f,avx512dq")]
    pub unsafe fn step_seeds_affine_avx512(seeds: &mut [u64], a: u64, c: u64) {
        let len = seeds.len();
        let mut i = 0usize;
        let va = _mm512_set1_epi64(a as i64);
        let vc = _mm512_set1_epi64(c as i64);
        let vmask = _mm512_set1_epi64(MASK as i64);

        while i + 8 <= len {
            let chunk = &mut seeds[i..i + 8];
            let vstate = _mm512_loadu_si512(chunk.as_ptr() as *const _);
            // Native 64-bit integer multiplication in 1 cycle
            let mul = _mm512_mullo_epi64(vstate, va);
            let sum = _mm512_add_epi64(mul, vc);
            let res = _mm512_and_si512(sum, vmask);
            _mm512_storeu_si512(chunk.as_mut_ptr() as *mut _, res);
            i += 8;
        }

        while i < len {
            seeds[i] = seeds[i].wrapping_mul(a).wrapping_add(c) & MASK;
            i += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lcg::constants::{A, C, MASK};

    fn manual_step(seeds: &[u64]) -> Vec<u64> {
        seeds
            .iter()
            .map(|&s| s.wrapping_mul(A).wrapping_add(C) & MASK)
            .collect()
    }

    #[test]
    fn scalar_step_matches_manual() {
        let mut s = vec![0u64, 1, MASK, 12345678];
        let e = manual_step(&s);
        scalar::step_seeds_scalar(&mut s);
        assert_eq!(s, e);
    }

    #[test]
    fn scalar_step_empty_slice() {
        let mut s: Vec<u64> = vec![];
        scalar::step_seeds_scalar(&mut s);
    }

    #[test]
    #[cfg(target_arch = "x86_64")]
    fn avx2_step_matches_scalar() {
        if !is_x86_feature_detected!("avx2") {
            return;
        }
        for len in [1, 2, 3, 4, 5, 7, 8, 11, 16, 17, 100] {
            let init: Vec<u64> = (0..len as u64)
                .map(|i| (i * 0x9E3779B9 + 0xCAFEBABE) & MASK)
                .collect();
            let expected = manual_step(&init);
            let mut avx2_seeds = init.clone();
            unsafe { avx2::step_seeds_avx2(&mut avx2_seeds) };
            assert_eq!(avx2_seeds, expected, "len={len}");
        }
    }

    #[test]
    #[cfg(target_arch = "x86_64")]
    fn avx512_step_matches_scalar() {
        if !is_x86_feature_detected!("avx512f") || !is_x86_feature_detected!("avx512dq") {
            return;
        }
        for len in [1, 2, 7, 8, 9, 15, 16, 17, 32, 65, 128] {
            let init: Vec<u64> = (0..len as u64)
                .map(|i| (i * 0x9E3779B9 + 0xCAFEBABE) & MASK)
                .collect();
            let expected = manual_step(&init);
            let mut avx512_seeds = init.clone();
            unsafe { avx512::step_seeds_avx512(&mut avx512_seeds) };
            assert_eq!(avx512_seeds, expected, "AVX-512 len={len}");
        }
    }

    #[test]
    fn dispatch_step_seeds_correctness() {
        let init: Vec<u64> = (0u64..32)
            .map(|i| (i * 0xDEAD_BEEF + 7) & MASK)
            .collect();
        let e = manual_step(&init);
        let mut s = init;
        step_seeds(&mut s);
        assert_eq!(s, e);
    }

    #[test]
    fn dispatch_step_seeds_k_correctness() {
        use crate::lcg::advance::lcg_advance_k;
        for k in [0, 1, 5, 20, 1000] {
            let init: Vec<u64> = (0u64..32)
                .map(|i| (i * 0xDEAD_BEEF + 7) & MASK)
                .collect();
            let expected: Vec<u64> = init.iter().map(|&s| lcg_advance_k(s, k)).collect();
            let mut s = init;
            step_seeds_k(&mut s, k);
            assert_eq!(s, expected, "k={k}");
        }
    }

    #[test]
    fn step_seeds_preserves_mask_invariant() {
        let mut s = vec![MASK, MASK - 1, MASK / 2, 0];
        step_seeds(&mut s);
        for &x in &s {
            assert!(x <= MASK);
        }
    }

    #[test]
    fn step_k_correctness() {
        use crate::lcg::advance::lcg_advance_k;
        let init = vec![0u64, 1, 100, 999];
        for k in [0u64, 1, 10, 1000] {
            let e: Vec<u64> = init.iter().map(|&s| lcg_advance_k(s, k)).collect();
            let mut g = init.clone();
            step_seeds_k_scalar(&mut g, k);
            assert_eq!(g, e, "k={k}");
        }
    }
}
