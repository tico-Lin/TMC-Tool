#![allow(clippy::all)]
//! Property-based tests using proptest.

use chimera_core::lcg::{advance::{lcg_advance_k, lcg_advance_k_inverse}, constants::{A, C, MASK}};
use chimera_core::JavaRng;
use proptest::prelude::*;

fn any_state() -> impl Strategy<Value = u64> { 0u64..=MASK }
fn any_steps() -> impl Strategy<Value = u64> { 0u64..=(1u64 << 20) }

proptest! {
    #[test] fn prop_state_stays_masked(seed in any::<i64>()) { let mut rng = JavaRng::from_seed(seed); for _ in 0..1000 { rng.next_bits(32); prop_assert!(rng.state() <= MASK); } }
    #[test] fn prop_skip_roundtrip(state in any_state(), k in any_steps()) { let fwd = lcg_advance_k(state, k); prop_assert_eq!(lcg_advance_k_inverse(fwd, k), state); }
    #[test] fn prop_advance_additive(state in any_state(), k1 in any_steps(), k2 in any_steps()) { prop_assert_eq!(lcg_advance_k(state, k1 + k2), lcg_advance_k(lcg_advance_k(state, k1), k2)); }
    #[test] fn prop_advance_zero_identity(state in any_state()) { prop_assert_eq!(lcg_advance_k(state, 0), state); prop_assert_eq!(lcg_advance_k_inverse(state, 0), state); }
    #[test] fn prop_advance_one_matches_step(state in any_state()) { let expected = state.wrapping_mul(A).wrapping_add(C) & MASK; prop_assert_eq!(lcg_advance_k(state, 1), expected); }
    #[test] fn prop_next_int_bounded_in_range(seed in any::<i64>(), bound in 1u32..=0x7FFF_FFFF) { let mut rng = JavaRng::from_seed(seed); for _ in 0..20 { let v = rng.next_int_bounded(bound); prop_assert!(v < bound); } }
    #[test] fn prop_next_float_in_range(seed in any::<i64>()) { let mut rng = JavaRng::from_seed(seed); for _ in 0..100 { let f = rng.next_float(); prop_assert!(f >= 0.0 && f < 1.0); } }
    #[test] fn prop_next_double_in_range(seed in any::<i64>()) { let mut rng = JavaRng::from_seed(seed); for _ in 0..100 { let d = rng.next_double(); prop_assert!(d >= 0.0 && d < 1.0); } }
    #[test]
    #[cfg(target_arch = "x86_64")]
    fn prop_simd_matches_scalar(s0 in 0u64..=MASK, s1 in 0u64..=MASK, s2 in 0u64..=MASK, s3 in 0u64..=MASK) {
        use chimera_core::lcg::simd::{step_seeds, step_seeds_scalar};
        let init = [s0, s1, s2, s3];
        let mut scalar = init;
        step_seeds_scalar(&mut scalar);
        let mut dispatch = init;
        step_seeds(&mut dispatch);
        prop_assert_eq!(scalar, dispatch);
    }
}
