//! O(log k) LCG skip-ahead via affine-map binary exponentiation.

use super::constants::{A, A_INV, C, C_INV, MASK};

#[must_use]
pub fn lcg_advance_k(state: u64, k: u64) -> u64 {
    let (ak, ck) = affine_pow(A, C, k);
    ak.wrapping_mul(state).wrapping_add(ck) & MASK
}

#[must_use]
pub fn lcg_advance_k_inverse(state: u64, k: u64) -> u64 {
    let (ak_inv, ck_inv) = affine_pow(A_INV, C_INV, k);
    ak_inv.wrapping_mul(state).wrapping_add(ck_inv) & MASK
}

#[inline]
pub(crate) fn affine_pow(mut cur_a: u64, mut cur_c: u64, mut k: u64) -> (u64, u64) {
    let mut acc_a: u64 = 1;
    let mut acc_c: u64 = 0;
    while k > 0 {
        if k & 1 != 0 {
            acc_c = cur_a.wrapping_mul(acc_c).wrapping_add(cur_c) & MASK;
            acc_a = cur_a.wrapping_mul(acc_a) & MASK;
        }
        cur_c = cur_a.wrapping_mul(cur_c).wrapping_add(cur_c) & MASK;
        cur_a = cur_a.wrapping_mul(cur_a) & MASK;
        k >>= 1;
    }
    (acc_a, acc_c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lcg::constants::MASK;

    fn step_n(mut state: u64, n: u64) -> u64 {
        for _ in 0..n {
            state = state.wrapping_mul(A).wrapping_add(C) & MASK;
        }
        state
    }

    #[test]
    fn advance_zero_is_identity() {
        let s = 0xCAFE_BABE_1234u64;
        assert_eq!(lcg_advance_k(s, 0), s);
    }
    #[test]
    fn advance_one_matches_single_step() {
        let s = 12345u64;
        assert_eq!(
            lcg_advance_k(s, 1),
            s.wrapping_mul(A).wrapping_add(C) & MASK
        );
    }
    #[test]
    fn advance_k_matches_sequential_for_many_values() {
        for &s in &[0u64, 1, 11, 999, 0xFFFF_FFFF_FFFFu64] {
            for &k in &[1u64, 2, 7, 50, 100, 1_000, 1_000_000] {
                assert_eq!(lcg_advance_k(s, k), step_n(s, k), "seed={s:#x}, k={k}");
            }
        }
    }
    #[test]
    fn inverse_roundtrip_property() {
        for &s in &[0u64, 42, 1 << 40, MASK] {
            for &k in &[1u64, 100, 65536, 1_000_000] {
                let fwd = lcg_advance_k(s, k);
                assert_eq!(lcg_advance_k_inverse(fwd, k), s, "seed={s:#x}, k={k}");
            }
        }
    }
    #[test]
    fn advance_large_k_stays_masked() {
        assert!(lcg_advance_k(MASK, u64::MAX) <= MASK);
    }
    #[test]
    fn affine_pow_identity_k0() {
        let (a, c) = affine_pow(A, C, 0);
        assert_eq!(a, 1);
        assert_eq!(c, 0);
    }
    #[test]
    fn affine_pow_k1_is_original() {
        let (a, c) = affine_pow(A, C, 1);
        assert_eq!(a, A & MASK);
        assert_eq!(c, C & MASK);
    }
}
