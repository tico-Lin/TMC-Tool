//! # Stronghold Locator and Concentric Ring Geometry
//!
//! Uses `cubiomes`'s `initFirstStronghold` / `nextStronghold` (including authentic
//! biome alignment via `locateBiome` and staircase chunk offset `(4, 4)`) as the
//! single source of truth for Minecraft Java Edition stronghold coordinates.
//!
//! Portal Eye pre-activation estimation helpers are isolated behind the
//! `experimental` feature and deprecated because they do not simulate stronghold
//! piece layout or portal room RNG state in MC 1.18–1.21.

use crate::features::biome::native::Generator;
use crate::features::biome::{BiomeGenerator, Dimension};
use crate::features::version::GameVersion;
use serde::{Deserialize, Serialize};

/// Number of strongholds in each of the 8 concentric rings (1.9+).
pub const STRONGHOLD_RING_COUNTS: [usize; 8] = [3, 6, 10, 15, 21, 28, 36, 9];
pub const TOTAL_STRONGHOLDS: usize = 128;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct BridgeStrongholdPos {
    index: i32,
    ring: i32,
    index_in_ring: i32,
    x: i32,
    z: i32,
}

extern "C" {
    fn cubiomes_get_strongholds(
        ctx: *const Generator,
        mc_version: i32,
        seed: u64,
        out: *mut BridgeStrongholdPos,
        max_out: i32,
    ) -> i32;
}

/// Information about a biome-aligned stronghold placement.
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
    /// Staircase block coordinates (`(chunk_x * 16 + 4, chunk_z * 16 + 4)`)
    pub block_x: i64,
    pub block_z: i64,
    /// Approximate distance in blocks from world origin (0, 0)
    pub distance_from_origin: f64,
}

/// Generates biome-aligned stronghold locations for a given 64-bit world seed
/// via `cubiomes::initFirstStronghold` / `cubiomes::nextStronghold`.
#[must_use]
pub fn get_strongholds(seed: i64, version: GameVersion, limit: usize) -> Vec<StrongholdLocation> {
    let target_count = limit.min(TOTAL_STRONGHOLDS);
    if target_count == 0 {
        return Vec::new();
    }

    let biome_gen = BiomeGenerator::new_with_version(seed as u64, Dimension::Overworld, version);
    let mut buf = vec![BridgeStrongholdPos::default(); target_count];
    let count = unsafe {
        cubiomes_get_strongholds(
            biome_gen.native_ptr(),
            version.to_cubiomes_version(),
            seed as u64,
            buf.as_mut_ptr(),
            target_count as i32,
        )
    };
    let valid_n = (count.max(0) as usize).min(target_count);

    buf[..valid_n]
        .iter()
        .map(|p| {
            let block_x = p.x as i64;
            let block_z = p.z as i64;
            let distance_from_origin = ((block_x * block_x + block_z * block_z) as f64).sqrt();
            StrongholdLocation {
                index: p.index as usize,
                ring: p.ring as usize,
                index_in_ring: p.index_in_ring as usize,
                chunk_x: p.x >> 4,
                chunk_z: p.z >> 4,
                block_x,
                block_z,
                distance_from_origin,
            }
        })
        .collect()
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

/// **Experimental & inaccurate in MC 1.18–1.21.**
///
/// Approximates pre-activated Eyes of Ender (0..12) from a chunk seed without
/// simulating stronghold jigsaw/piece layout or the portal room's actual RNG
/// state. It must NOT be used in production scoring or reported to players as
/// verified vanilla data.
#[cfg(feature = "experimental")]
#[deprecated(
    since = "0.2.0",
    note = "Inaccurate in MC 1.18-1.21: does not simulate stronghold piece layout or portal room RNG state. Excluded from production scoring."
)]
#[must_use]
pub fn estimate_portal_eyes(seed: i64, stronghold: &StrongholdLocation) -> u32 {
    let mut rng = crate::lcg::JavaRng::from_seed(seed);
    let a = rng.next_long() | 1;
    let b = rng.next_long() | 1;
    let chunk_seed = ((stronghold.chunk_x as i64).wrapping_mul(a)
        ^ (stronghold.chunk_z as i64).wrapping_mul(b)
        ^ seed)
        & (crate::lcg::constants::MASK as i64);

    let mut piece_rng = crate::lcg::JavaRng::from_seed(chunk_seed);
    let mut eyes = 0u32;
    for _ in 0..12 {
        if piece_rng.next_float() < 0.10 {
            eyes += 1;
        }
    }
    eyes
}

/// **Experimental & inaccurate in MC 1.18–1.21.**
///
/// Calls the deprecated [`estimate_portal_eyes`] heuristic across strongholds
/// up to `limit`. Excluded from production scoring.
#[cfg(feature = "experimental")]
#[deprecated(
    since = "0.2.0",
    note = "Inaccurate in MC 1.18-1.21: does not simulate stronghold piece layout or portal room RNG state. Excluded from production scoring."
)]
#[must_use]
#[allow(deprecated)]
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

/// **Experimental & inaccurate in MC 1.18–1.21.**
///
/// Calls [`find_all_stronghold_portal_eyes`] and returns the stronghold with
/// the highest heuristic eye count. Excluded from production scoring.
#[cfg(feature = "experimental")]
#[deprecated(
    since = "0.2.0",
    note = "Inaccurate in MC 1.18-1.21: does not simulate stronghold piece layout or portal room RNG state. Excluded from production scoring."
)]
#[must_use]
#[allow(deprecated)]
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
            assert_eq!(sh.block_x.rem_euclid(16), 4);
            assert_eq!(sh.block_z.rem_euclid(16), 4);
            // Distance accounting for vanilla ±112-block locateBiome shift
            assert!(
                sh.distance_from_origin >= 1100.0 && sh.distance_from_origin <= 3000.0,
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

    #[cfg(feature = "experimental")]
    #[test]
    #[allow(deprecated)]
    fn test_estimate_portal_eyes_range_and_determinism() {
        let shs = get_strongholds(1234567, GameVersion::V1_21, 5);
        for sh in &shs {
            let eyes1 = estimate_portal_eyes(1234567, sh);
            let eyes2 = estimate_portal_eyes(1234567, sh);
            assert_eq!(eyes1, eyes2, "Portal eyes must be deterministic");
            assert!(eyes1 <= 12, "Portal eyes cannot exceed 12");
        }
    }

    #[cfg(feature = "experimental")]
    #[test]
    #[allow(deprecated)]
    fn test_find_highest_eye_stronghold() {
        let highest = find_highest_eye_stronghold(999, GameVersion::V1_21, 10);
        assert!(highest.is_some());
        let (sh, eyes) = highest.unwrap();
        assert!(eyes <= 12);
        assert!(sh.ring <= 2);
    }
}
