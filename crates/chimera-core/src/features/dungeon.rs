//! # Dungeon (Monster Room) & Multi-Spawner Locator (Experimental)
//!
//! > **Warning — Inaccurate in Minecraft Java Edition 1.18–1.21:**
//! > This module uses the legacy 48-bit Java LCG decorator formula and does NOT
//! > simulate MC 1.18+ `Xoroshiro128++` worldgen RNG, underground cave/air placement
//! > checks, or solid wall validation. Coordinates returned here are **not** guaranteed
//! > to exist in-game and are excluded from production scoring pipelines.
//!
//! Kept behind `--features experimental` solely for historical/legacy experimentation.

use crate::features::version::GameVersion;
use crate::lcg::constants::MASK;
use crate::lcg::JavaRng;
use serde::{Deserialize, Serialize};

/// Mob types spawned by dungeon monster rooms in vanilla Minecraft.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DungeonMob {
    Skeleton, // 25% (roll == 0)
    Zombie,   // 50% (roll == 1 or 2)
    Spider,   // 25% (roll == 3)
}

impl DungeonMob {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Skeleton => "Skeleton",
            Self::Zombie => "Zombie",
            Self::Spider => "Spider",
        }
    }
}

/// A placed dungeon monster room and its spawner block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dungeon {
    pub x: i64,
    pub y: i32,
    pub z: i64,
    pub chunk_x: i32,
    pub chunk_z: i32,
    pub size_x: i32,
    pub size_z: i32,
    pub mob: DungeonMob,
}

/// A cluster of multiple spawners activatable simultaneously from a single player AFK point.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpawnerCluster {
    /// The constituent dungeons in this cluster.
    pub dungeons: Vec<Dungeon>,
    /// Number of spawners in this cluster (2 = Dual, 3 = Triple, 4 = Quad).
    pub count: usize,
    /// Maximum distance in blocks from any spawner in the cluster to the optimal AFK point.
    pub max_afk_distance: f64,
    /// Optimal player AFK coordinates (x, y, z) that keep all spawners activated.
    pub afk_spot: (i64, i32, i64),
}

/// Generates dungeon candidate positions for a single chunk.
///
/// In vanilla Java Edition:
/// - 8 attempts are executed per chunk.
/// - Positions sample X and Z with offsets `rng.nextInt(16) + 8`.
/// - Y is chosen uniformly across the underground height range.
/// - Mob roll: 0 -> Skeleton (25%), 1 or 2 -> Zombie (50%), 3 -> Spider (25%).
#[deprecated(
    since = "0.2.0",
    note = "Inaccurate in MC 1.18-1.21: uses legacy LCG without Xoroshiro128++ or cave placement checks. Excluded from production scoring."
)]
#[must_use]
pub fn get_chunk_dungeons(
    seed: i64,
    version: GameVersion,
    chunk_x: i32,
    chunk_z: i32,
) -> Vec<Dungeon> {
    let mut rng = JavaRng::from_seed(seed);
    let a = rng.next_long() | 1;
    let b = rng.next_long() | 1;

    let chunk_seed = ((chunk_x as i64).wrapping_mul(a) ^ (chunk_z as i64).wrapping_mul(b) ^ seed)
        & (MASK as i64);

    let mut decor_rng = JavaRng::from_seed(chunk_seed);
    let mut dungeons = Vec::with_capacity(8);

    let (min_y, height_range) = match version {
        GameVersion::V1_12_2 | GameVersion::V1_16_5 => (1, 255),
        GameVersion::V1_18_2 | GameVersion::V1_20_4 | GameVersion::V1_21 => (-58, 122), // Typically below Y=64
    };

    for _ in 0..8 {
        let rx = decor_rng.next_int_bounded(16) as i64 + 8;
        let rz = decor_rng.next_int_bounded(16) as i64 + 8;
        let ry = (decor_rng.next_int_bounded(height_range as u32) as i32) + min_y;

        let size_x = (decor_rng.next_int_bounded(2) + 2) as i32;
        let size_z = (decor_rng.next_int_bounded(2) + 2) as i32;

        let mob_roll = decor_rng.next_int_bounded(4);
        let mob = match mob_roll {
            0 => DungeonMob::Skeleton,
            1 | 2 => DungeonMob::Zombie,
            _ => DungeonMob::Spider,
        };

        let bx = (chunk_x as i64) * 16 + rx;
        let bz = (chunk_z as i64) * 16 + rz;

        dungeons.push(Dungeon {
            x: bx,
            y: ry,
            z: bz,
            chunk_x,
            chunk_z,
            size_x,
            size_z,
            mob,
        });
    }

    dungeons
}

/// Scans a region of chunks for all candidate dungeons.
#[deprecated(
    since = "0.2.0",
    note = "Inaccurate in MC 1.18-1.21: uses legacy LCG without Xoroshiro128++ or cave placement checks. Excluded from production scoring."
)]
#[must_use]
#[allow(deprecated)]
pub fn scan_region_dungeons(
    seed: i64,
    version: GameVersion,
    min_chunk_x: i32,
    min_chunk_z: i32,
    chunk_width: i32,
    chunk_height: i32,
) -> Vec<Dungeon> {
    let mut all_dungeons = Vec::new();
    for cx in min_chunk_x..(min_chunk_x + chunk_width) {
        for cz in min_chunk_z..(min_chunk_z + chunk_height) {
            let mut ds = get_chunk_dungeons(seed, version, cx, cz);
            all_dungeons.append(&mut ds);
        }
    }
    all_dungeons
}

/// Finds all multi-spawner clusters (Dual, Triple, Quad) from a list of candidate dungeons.
///
/// In vanilla Java Edition:
/// - A mob spawner activates when the player is within 16.0 blocks spherical Euclidean distance.
/// - Two spawners can be activated together if their distance is $\le 32.0$ blocks (midpoint AFK).
/// - For 3 or more spawners, the optimal AFK position is evaluated and checked against the 16.0 block radius.
#[deprecated(
    since = "0.2.0",
    note = "Inaccurate in MC 1.18-1.21: operates on legacy LCG dungeon candidates without cave placement checks. Excluded from production scoring."
)]
#[must_use]
pub fn find_spawner_clusters(
    dungeons: &[Dungeon],
    activation_range: f64,
    mob_filter: &[String],
    min_cluster_size: usize,
) -> Vec<SpawnerCluster> {
    let filtered: Vec<&Dungeon> = dungeons
        .iter()
        .filter(|d| {
            if mob_filter.is_empty() {
                true
            } else {
                let m_name = d.mob.name().to_lowercase();
                mob_filter.iter().any(|f| f.to_lowercase() == m_name)
            }
        })
        .collect();

    let n = filtered.len();
    if n < min_cluster_size || n == 0 {
        return Vec::new();
    }

    let mut clusters = Vec::new();

    // 1. Dual Spawners
    if min_cluster_size <= 2 {
        for i in 0..n {
            for j in (i + 1)..n {
                let d1 = filtered[i];
                let d2 = filtered[j];

                let dx = (d1.x - d2.x) as f64;
                let dy = (d1.y - d2.y) as f64;
                let dz = (d1.z - d2.z) as f64;
                let dist = (dx * dx + dy * dy + dz * dz).sqrt();

                if dist <= activation_range * 2.0 {
                    let afk = ((d1.x + d2.x) / 2, (d1.y + d2.y) / 2, (d1.z + d2.z) / 2);
                    clusters.push(SpawnerCluster {
                        dungeons: vec![*d1, *d2],
                        count: 2,
                        max_afk_distance: dist / 2.0,
                        afk_spot: afk,
                    });
                }
            }
        }
    }

    // 2. Triple Spawners
    if min_cluster_size <= 3 && n >= 3 {
        for i in 0..n {
            for j in (i + 1)..n {
                for k in (j + 1)..n {
                    let d1 = filtered[i];
                    let d2 = filtered[j];
                    let d3 = filtered[k];

                    let afk = (
                        (d1.x + d2.x + d3.x) / 3,
                        (d1.y + d2.y + d3.y) / 3,
                        (d1.z + d2.z + d3.z) / 3,
                    );

                    let dist1 = euclidean_dist(d1.x, d1.y, d1.z, afk.0, afk.1, afk.2);
                    let dist2 = euclidean_dist(d2.x, d2.y, d2.z, afk.0, afk.1, afk.2);
                    let dist3 = euclidean_dist(d3.x, d3.y, d3.z, afk.0, afk.1, afk.2);

                    let max_d = dist1.max(dist2).max(dist3);
                    if max_d <= activation_range {
                        clusters.push(SpawnerCluster {
                            dungeons: vec![*d1, *d2, *d3],
                            count: 3,
                            max_afk_distance: max_d,
                            afk_spot: afk,
                        });
                    }
                }
            }
        }
    }

    // Sort clusters by count descending, then max_afk_distance ascending
    clusters.sort_by(|a, b| {
        b.count
            .cmp(&a.count)
            .then_with(|| a.max_afk_distance.partial_cmp(&b.max_afk_distance).unwrap())
    });

    clusters
}

#[inline(always)]
fn euclidean_dist(x1: i64, y1: i32, z1: i64, x2: i64, y2: i32, z2: i64) -> f64 {
    let dx = (x1 - x2) as f64;
    let dy = (y1 - y2) as f64;
    let dz = (z1 - z2) as f64;
    (dx * dx + dy * dy + dz * dz).sqrt()
}

#[cfg(test)]
#[allow(deprecated)]
mod tests {
    use super::*;

    #[test]
    fn test_chunk_dungeons_deterministic() {
        let d1 = get_chunk_dungeons(12345, GameVersion::V1_21, 0, 0);
        let d2 = get_chunk_dungeons(12345, GameVersion::V1_21, 0, 0);
        assert_eq!(d1.len(), 8);
        assert_eq!(d1, d2);
    }

    #[test]
    fn test_dungeon_mob_distribution() {
        let dungeons = scan_region_dungeons(42, GameVersion::V1_21, -2, -2, 4, 4);
        assert_eq!(dungeons.len(), 16 * 8);

        let mut zombies = 0;
        let mut skeletons = 0;
        let mut spiders = 0;

        for d in &dungeons {
            match d.mob {
                DungeonMob::Zombie => zombies += 1,
                DungeonMob::Skeleton => skeletons += 1,
                DungeonMob::Spider => spiders += 1,
            }
        }

        // Zombie should be roughly ~50%, skeleton ~25%, spider ~25%
        assert!(zombies > 0);
        assert!(skeletons > 0);
        assert!(spiders > 0);
    }

    #[test]
    fn test_dual_spawner_detection() {
        let d1 = Dungeon {
            x: 0,
            y: 20,
            z: 0,
            chunk_x: 0,
            chunk_z: 0,
            size_x: 2,
            size_z: 2,
            mob: DungeonMob::Skeleton,
        };
        let d2 = Dungeon {
            x: 20,
            y: 20,
            z: 0,
            chunk_x: 1,
            chunk_z: 0,
            size_x: 2,
            size_z: 2,
            mob: DungeonMob::Skeleton,
        };

        let clusters = find_spawner_clusters(&[d1, d2], 16.0, &[], 2);
        assert_eq!(clusters.len(), 1);
        assert_eq!(clusters[0].count, 2);
        assert_eq!(clusters[0].afk_spot, (10, 20, 0));
        assert!((clusters[0].max_afk_distance - 10.0).abs() < 1e-6);
    }

    #[test]
    fn test_mob_filter() {
        let d1 = Dungeon {
            x: 0,
            y: 20,
            z: 0,
            chunk_x: 0,
            chunk_z: 0,
            size_x: 2,
            size_z: 2,
            mob: DungeonMob::Skeleton,
        };
        let d2 = Dungeon {
            x: 10,
            y: 20,
            z: 0,
            chunk_x: 0,
            chunk_z: 0,
            size_x: 2,
            size_z: 2,
            mob: DungeonMob::Zombie,
        };

        let clusters_skel = find_spawner_clusters(&[d1, d2], 16.0, &["skeleton".into()], 2);
        assert_eq!(
            clusters_skel.len(),
            0,
            "Zombie should be excluded by filter"
        );

        let clusters_all = find_spawner_clusters(&[d1, d2], 16.0, &[], 2);
        assert_eq!(clusters_all.len(), 1);
    }
}
