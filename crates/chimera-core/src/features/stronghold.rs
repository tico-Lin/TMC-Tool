//! # Stronghold Locator and Concentric Ring Geometry
//!
//! Reimplementation of Minecraft Java Edition's 128-stronghold placement algorithm.
//! Since Minecraft 1.9+, strongholds are arranged in 8 concentric rings around the origin:
//! - Ring 0:  3 strongholds, ~1,280 to ~2,816 blocks from origin (120° apart)
//! - Ring 1:  6 strongholds, ~4,352 to ~5,888 blocks from origin (60° apart)
//! - Ring 2: 10 strongholds, ~7,424 to ~8,960 blocks from origin (36° apart)
//! - Ring 3: 15 strongholds, ~10,496 to ~12,032 blocks
//! - Ring 4: 21 strongholds, ~13,568 to ~15,104 blocks
//! - Ring 5: 28 strongholds, ~16,640 to ~18,176 blocks
//! - Ring 6: 36 strongholds, ~19,712 to ~21,248 blocks
//! - Ring 7:  9 strongholds, ~22,784 to ~24,320 blocks
//! Total: 128 strongholds.
//!
//! Because Java's PRNG (`java.util.Random`) stores only 48 bits of state,
//! the initial chunk positions of strongholds depend solely on the 48-bit structure seed!

use crate::features::version::GameVersion;
use crate::lcg::JavaRng;
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

/// Number of strongholds in each of the 8 concentric rings (1.9+).
pub const STRONGHOLD_RING_COUNTS: [usize; 8] = [3, 6, 10, 15, 21, 28, 36, 9];
pub const TOTAL_STRONGHOLDS: usize = 128;

/// Information about a computed stronghold placement.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StrongholdLocation {
    /// Overall stronghold index (0..127)
    pub index: usize,
    /// Ring index (0..7)
    pub ring: usize,
    /// Position within this ring (0..ring_count-1)
    pub index_in_ring: usize,
    /// Chunk coordinates
    pub chunk_x: i32,
    pub chunk_z: i32,
    /// Center block coordinates
    pub block_x: i64,
    pub block_z: i64,
    /// Approximate distance in blocks from world origin (0, 0)
    pub distance_from_origin: f64,
}

/// Generates stronghold candidate locations for a given seed.
///
/// In vanilla Java Edition 1.9+, all 128 strongholds are generated sequentially.
/// `limit` can be used to only generate the first N strongholds (e.g. 3 for inner ring,
/// or 12 for the first two rings) for high throughput seed scanning.
#[must_use]
pub fn get_strongholds(seed: i64, version: GameVersion, limit: usize) -> Vec<StrongholdLocation> {
    let mut rng = JavaRng::from_seed(seed);
    let target_count = match version {
        GameVersion::V1_12_2
        | GameVersion::V1_16_5
        | GameVersion::V1_18_2
        | GameVersion::V1_20_4
        | GameVersion::V1_21 => limit.min(TOTAL_STRONGHOLDS),
    };

    if target_count == 0 {
        return Vec::new();
    }

    let mut strongholds = Vec::with_capacity(target_count);
    let mut angle = rng.next_double() * TAU;
    let mut overall_index = 0usize;

    for (ring_idx, &ring_count) in STRONGHOLD_RING_COUNTS.iter().enumerate() {
        let center_distance_chunks = (4.0 + 6.0 * (ring_idx as f64)) * 32.0;
        let angle_step = TAU / (ring_count as f64);

        for index_in_ring in 0..ring_count {
            if overall_index >= target_count {
                return strongholds;
            }

            // Individual radial jitter per stronghold
            let distance_chunks = center_distance_chunks + (rng.next_double() - 0.5) * 32.0 * 2.5;
            let cx = (angle.cos() * distance_chunks).round() as i32;
            let cz = (angle.sin() * distance_chunks).round() as i32;

            let bx = (cx as i64) * 16 + 8;
            let bz = (cz as i64) * 16 + 8;
            let dist = ((bx * bx + bz * bz) as f64).sqrt();

            strongholds.push(StrongholdLocation {
                index: overall_index,
                ring: ring_idx,
                index_in_ring,
                chunk_x: cx,
                chunk_z: cz,
                block_x: bx,
                block_z: bz,
                distance_from_origin: dist,
            });

            angle += angle_step;
            overall_index += 1;
        }
    }

    strongholds
}

/// Finds the stronghold closest to the specified target block coordinates.
#[must_use]
pub fn find_nearest_stronghold(
    seed: i64,
    version: GameVersion,
    target_x: i64,
    target_z: i64,
    search_limit: usize,
) -> Option<StrongholdLocation> {
    let strongholds = get_strongholds(seed, version, search_limit);
    strongholds.into_iter().min_by(|a, b| {
        let da = (a.block_x - target_x).pow(2) + (a.block_z - target_z).pow(2);
        let db = (b.block_x - target_x).pow(2) + (b.block_z - target_z).pow(2);
        da.cmp(&db)
    })
}

/// Computes the number of pre-activated Eyes of Ender (0..12) in the portal room
/// of the specified stronghold.
///
/// In vanilla Java Edition, each of the 12 frame blocks has a 10% chance
/// (`rng.next_float() < 0.10`) of containing an Eye of Ender.
/// The LCG state is derived from the world seed and the stronghold's chunk position,
/// matching vanilla Minecraft's `setPopulationSeed` structure piece generation.
#[must_use]
pub fn estimate_portal_eyes(seed: i64, stronghold: &StrongholdLocation) -> u32 {
    let mut rng = JavaRng::from_seed(seed);
    let a = rng.next_long() | 1;
    let b = rng.next_long() | 1;
    let chunk_seed = ((stronghold.chunk_x as i64).wrapping_mul(a)
        ^ (stronghold.chunk_z as i64).wrapping_mul(b)
        ^ seed)
        & (crate::lcg::constants::MASK as i64);

    let mut piece_rng = JavaRng::from_seed(chunk_seed);
    let mut eyes = 0u32;
    for _ in 0..12 {
        if piece_rng.next_float() < 0.10 {
            eyes += 1;
        }
    }
    eyes
}

/// Computes the portal eye count for all strongholds up to `limit`.
#[must_use]
pub fn find_all_stronghold_portal_eyes(
    seed: i64,
    version: GameVersion,
    limit: usize,
) -> Vec<(StrongholdLocation, u32)> {
    let strongholds = get_strongholds(seed, version, limit);
    strongholds
        .into_iter()
        .map(|sh| {
            let eyes = estimate_portal_eyes(seed, &sh);
            (sh, eyes)
        })
        .collect()
}

/// Finds the stronghold with the highest number of active portal eyes up to `limit`.
#[must_use]
pub fn find_highest_eye_stronghold(
    seed: i64,
    version: GameVersion,
    limit: usize,
) -> Option<(StrongholdLocation, u32)> {
    let list = find_all_stronghold_portal_eyes(seed, version, limit);
    list.into_iter().max_by_key(|(_, eyes)| *eyes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stronghold_ring_counts_sum_to_128() {
        let sum: usize = STRONGHOLD_RING_COUNTS.iter().sum();
        assert_eq!(sum, 128);
    }

    #[test]
    fn test_first_ring_has_three_strongholds() {
        let shs = get_strongholds(0, GameVersion::V1_21, 3);
        assert_eq!(shs.len(), 3);
        for sh in &shs {
            assert_eq!(sh.ring, 0);
            // Distance should be roughly in the first ring range (1,280 to 2,816 blocks)
            assert!(
                sh.distance_from_origin >= 1200.0 && sh.distance_from_origin <= 2900.0,
                "Distance {} out of first ring range",
                sh.distance_from_origin
            );
        }
    }

    #[test]
    fn test_stronghold_deterministic_generation() {
        let s1 = get_strongholds(123456789, GameVersion::V1_21, 12);
        let s2 = get_strongholds(123456789, GameVersion::V1_21, 12);
        assert_eq!(s1, s2);
    }

    #[test]
    fn test_full_128_strongholds_generation() {
        let shs = get_strongholds(42, GameVersion::V1_21, 128);
        assert_eq!(shs.len(), 128);
        assert_eq!(shs.last().unwrap().ring, 7);
    }

    #[test]
    fn test_nearest_stronghold() {
        let nearest = find_nearest_stronghold(0, GameVersion::V1_21, 0, 0, 12);
        assert!(nearest.is_some());
        let sh = nearest.unwrap();
        assert_eq!(sh.ring, 0);
    }

    #[test]
    fn test_estimate_portal_eyes_range_and_determinism() {
        let shs = get_strongholds(1234567, GameVersion::V1_21, 5);
        for sh in &shs {
            let eyes1 = estimate_portal_eyes(1234567, sh);
            let eyes2 = estimate_portal_eyes(1234567, sh);
            assert_eq!(eyes1, eyes2, "Portal eyes must be deterministic");
            assert!(eyes1 <= 12, "Portal eyes cannot exceed 12");
        }
    }

    #[test]
    fn test_find_highest_eye_stronghold() {
        let highest = find_highest_eye_stronghold(999, GameVersion::V1_21, 10);
        assert!(highest.is_some());
        let (sh, eyes) = highest.unwrap();
        assert!(eyes <= 12);
        assert!(sh.ring <= 2);
    }
}
