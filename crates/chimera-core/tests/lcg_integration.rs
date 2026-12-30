#![allow(clippy::all)]
//! Integration test suite for chimera-core LCG module.

use chimera_core::{
    lcg::{
        advance::{lcg_advance_k, lcg_advance_k_inverse},
        structure::witch_hut_pos,
    },
    JavaRng,
};

#[test]
fn java_rng_constructs_without_panic() {
    let _ = JavaRng::from_seed(0);
    let _ = JavaRng::from_seed(i64::MIN);
    let _ = JavaRng::from_seed(i64::MAX);
    let _ = JavaRng::from_state(0);
}
#[test]
fn java_rng_next_int_bounded_exhaustive_bounds() {
    let mut rng = JavaRng::from_seed(0xFEED_BEEF_i64);
    for bound in 1u32..=1000 {
        for _ in 0..10 {
            let v = rng.next_int_bounded(bound);
            assert!(v < bound);
        }
    }
}
#[test]
fn java_rng_state_is_48_bit_always() {
    let mask = (1u64 << 48) - 1;
    let mut rng = JavaRng::from_seed(-1);
    for _ in 0..1_000_000 {
        rng.next_bits(32);
        assert!(rng.state() <= mask);
    }
}
#[test]
fn skip_roundtrip_many_seeds_and_steps() {
    for &seed in &[0i64, 1, -1, 999_999_999] {
        for &k in &[0u64, 1, 2, 10, 1_000, 1 << 16] {
            let original = JavaRng::from_seed(seed).state();
            let advanced = lcg_advance_k(original, k);
            let back = lcg_advance_k_inverse(advanced, k);
            assert_eq!(back, original, "seed={seed}, k={k}");
        }
    }
}
#[test]
fn advance_is_additive() {
    let s = 0xABCD_1234_u64;
    assert_eq!(
        lcg_advance_k(s, 1500),
        lcg_advance_k(lcg_advance_k(s, 1000), 500)
    );
}
#[test]
fn advance_zero_identity_all_states() {
    let mask = (1u64 << 48) - 1;
    for s in [0u64, 1, mask / 2, mask] {
        assert_eq!(lcg_advance_k(s, 0), s);
        assert_eq!(lcg_advance_k_inverse(s, 0), s);
    }
}
#[test]
fn witch_hut_position_is_deterministic() {
    assert_eq!(witch_hut_pos(12345, 0, 0), witch_hut_pos(12345, 0, 0));
}
#[test]
fn witch_hut_pos_block_range() {
    for seed in [0i64, 1, -1, 999] {
        let (bx, bz) = witch_hut_pos(seed, 0, 0);
        assert!(bx >= 2 && bx < 32 * 16 + 2);
        assert!(bz >= 2 && bz < 32 * 16 + 2);
    }
}
#[test]
fn next_int_bounded_approximate_uniformity() {
    const N: usize = 1_000_000;
    let mut counts = [0usize; 10];
    let mut rng = JavaRng::from_seed(0);
    for _ in 0..N {
        counts[rng.next_int_bounded(10) as usize] += 1;
    }
    let expected = N / 10;
    for (i, &c) in counts.iter().enumerate() {
        let dev = (c as f64 - expected as f64).abs() / expected as f64;
        assert!(dev < 0.03, "bucket {i}: dev={dev:.3}");
    }
}
#[test]
fn next_int_10_can_return_zero() {
    let mut rng = JavaRng::from_seed(0);
    let mut found = false;
    for _ in 0..1000 {
        if rng.next_int_bounded(10) == 0 {
            found = true;
            break;
        }
    }
    assert!(found);
}
