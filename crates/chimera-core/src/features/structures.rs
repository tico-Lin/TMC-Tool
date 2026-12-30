//! Unified Structure Registry for Minecraft Java Edition.
//!
//! All structure types, their salts, spacing, separation, block offsets,
//! and biome requirements are centralized here.

use crate::features::biome::BiomeID;
use crate::features::geometry::{minimum_enclosing_circle, Point};
use crate::lcg::constants::*;
use serde::{Deserialize, Serialize};

/// All supported structure types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StructureKind {
    WitchHut,
    OceanMonument,
    PillagerOutpost,
    TrialChambers,
    NetherFortress,
    BlazeSpawner, // Virtual — derived from fortress piece gen
    Village,
    DesertTemple,
    JungleTemple,
    Igloo,
    Mansion,
    AncientCity,
    Dungeon, // Spawner based — requires chunk-level analysis
}

/// Backwards-compatibility alias for StructureKind
pub type StructureType = StructureKind;

impl StructureKind {
    #[inline(always)]
    #[must_use]
    pub const fn block_offset(self) -> i64 {
        match self {
            Self::WitchHut => 2,
            Self::TrialChambers => 8,
            _ => 0,
        }
    }
}

/// Result of a cluster search for multi-structures.
#[derive(Debug, Clone, PartialEq)]
pub struct ClusterResult {
    pub count: u32,
    pub positions: Vec<(i64, i64)>,
    pub mec_radius: f64,
    pub center: (i64, i64),
}

/// Configuration for a structure type in a specific game version.
#[derive(Debug, Clone, Copy)]
pub struct StructureConfig {
    pub salt: u64,
    pub spacing: u32,
    pub separation: u32,
    pub block_offset: i64,
    pub valid_biomes: &'static [BiomeID],
}

impl StructureConfig {
    #[inline(always)]
    #[must_use]
    pub const fn chunk_range(&self) -> u32 {
        self.spacing - self.separation
    }
}

/// Nether biome bonus multipliers for fortress searches.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct NetherBiomeBonus {
    pub soul_sand_valley: f64,
    pub warped_forest: f64,
    pub nether_wastes: f64,
    pub crimson_forest: f64,
    pub basalt_deltas: f64,
}

impl Default for NetherBiomeBonus {
    fn default() -> Self {
        Self {
            soul_sand_valley: 1.5,
            warped_forest: 3.0,
            nether_wastes: 1.0,
            crimson_forest: 1.0,
            basalt_deltas: 0.5,
        }
    }
}

impl NetherBiomeBonus {
    #[must_use]
    pub fn multiplier_for(&self, biome: BiomeID) -> f64 {
        match biome {
            BiomeID::SoulSandValley => self.soul_sand_valley,
            BiomeID::WarpedForest => self.warped_forest,
            BiomeID::NetherWastes => self.nether_wastes,
            BiomeID::CrimsonForest => self.crimson_forest,
            BiomeID::BasaltDeltas => self.basalt_deltas,
            _ => 1.0,
        }
    }
}

/// Get structure configuration for a given version.
pub fn get_structure_config(
    kind: StructureKind,
    version: crate::features::version::GameVersion,
) -> Option<StructureConfig> {
    use crate::features::version::GameVersion::*;
    match kind {
        StructureKind::WitchHut => match version {
            V1_12_2 => Some(StructureConfig {
                salt: SALT_SCATTERED_FEATURE,
                spacing: 32,
                separation: 8,
                block_offset: 2,
                valid_biomes: &[BiomeID::Swamp],
            }),
            _ => Some(StructureConfig {
                salt: SALT_SWAMP_HUT,
                spacing: 32,
                separation: 8,
                block_offset: 2,
                valid_biomes: &[BiomeID::Swamp],
            }),
        },
        StructureKind::OceanMonument => Some(StructureConfig {
            salt: SALT_MONUMENT,
            spacing: 32,
            separation: 5,
            block_offset: 0,
            valid_biomes: &[BiomeID::Ocean],
        }),
        StructureKind::PillagerOutpost => match version {
            V1_12_2 => None,
            _ => Some(StructureConfig {
                salt: SALT_PILLAGER_OUTPOST,
                spacing: 32,
                separation: 8,
                block_offset: 0,
                valid_biomes: &[BiomeID::Plains, BiomeID::Desert],
            }),
        },
        StructureKind::TrialChambers => match version {
            V1_21 => Some(StructureConfig {
                salt: SALT_TRIAL_CHAMBERS,
                spacing: 34,
                separation: 12,
                block_offset: 8,
                valid_biomes: &[],
            }),
            _ => None,
        },
        StructureKind::NetherFortress => match version {
            V1_12_2 => Some(StructureConfig {
                salt: SALT_FORTRESS,
                spacing: 16,
                separation: 8,
                block_offset: 0,
                valid_biomes: &[],
            }),
            _ => Some(StructureConfig {
                salt: SALT_FORTRESS,
                spacing: 27,
                separation: 4,
                block_offset: 0,
                valid_biomes: &[],
            }),
        },
        StructureKind::Village => Some(StructureConfig {
            salt: SALT_VILLAGE,
            spacing: 34,
            separation: 8,
            block_offset: 0,
            valid_biomes: &[BiomeID::Plains, BiomeID::Desert],
        }),
        StructureKind::Mansion => Some(StructureConfig {
            salt: SALT_MANSION,
            spacing: 80,
            separation: 20,
            block_offset: 0,
            valid_biomes: &[],
        }),
        StructureKind::AncientCity => match version {
            V1_12_2 | V1_16_5 => None,
            _ => Some(StructureConfig {
                salt: SALT_ANCIENT_CITY,
                spacing: 24,
                separation: 8,
                block_offset: 0,
                valid_biomes: &[],
            }),
        },
        _ => None,
    }
}

/// Finds the optimal multi-structure cluster (up to 4-connected in standard 2x2 region junction)
/// within a radius of regions around the origin.
#[must_use]
pub fn find_structure_cluster(
    seed48: u64,
    kind: StructureKind,
    version: crate::features::version::GameVersion,
    radius_regions: i32,
    max_radius: f64,
) -> ClusterResult {
    let config = match get_structure_config(kind, version) {
        Some(c) => c,
        None => {
            return ClusterResult {
                count: 0,
                positions: Vec::new(),
                mec_radius: 0.0,
                center: (0, 0),
            }
        }
    };

    let chunk_range = config.chunk_range();
    let rs = config.spacing as i64;
    let off = config.block_offset;
    let salt = config.salt;
    let max_dist = max_radius * 2.0;
    let max_dist_sq = (max_dist * max_dist) as i64;

    let mut best_count = 0u32;
    let mut best_positions = Vec::new();
    let mut best_mec = max_radius;
    let mut best_center = (0i64, 0i64);

    let r_i64 = radius_regions as i64;
    for jx in -r_i64..=r_i64 {
        for jz in -r_i64..=r_i64 {
            let regions = [(-1 + jx, -1 + jz), (jx, -1 + jz), (-1 + jx, jz), (jx, jz)];

            let mut pts: Vec<(i64, i64)> = Vec::with_capacity(4);
            for &(rx, rz) in &regions {
                let struct_seed = seed48
                    .wrapping_add((rx as u64).wrapping_mul(crate::lcg::constants::REGION_MIX_X))
                    .wrapping_add((rz as u64).wrapping_mul(crate::lcg::constants::REGION_MIX_Z))
                    .wrapping_add(salt)
                    & crate::lcg::constants::MASK;
                let (ox, oz) = crate::lcg::structure::get_chunk_offsets(
                    struct_seed as i64,
                    0,
                    0,
                    0,
                    chunk_range,
                );
                let px = (rx * rs + ox as i64) * 16 + off;
                let pz = (rz * rs + oz as i64) * 16 + off;
                pts.push((px, pz));
            }

            // Check 4-connected
            let p_arr: [Point; 4] = [
                Point::new(pts[0].0 as f64, pts[0].1 as f64),
                Point::new(pts[1].0 as f64, pts[1].1 as f64),
                Point::new(pts[2].0 as f64, pts[2].1 as f64),
                Point::new(pts[3].0 as f64, pts[3].1 as f64),
            ];
            if let Some(c) = minimum_enclosing_circle(&p_arr) {
                if c.radius <= max_radius {
                    return ClusterResult {
                        count: 4,
                        positions: pts,
                        mec_radius: c.radius,
                        center: (c.center.x.round() as i64, c.center.z.round() as i64),
                    };
                }
            }

            // Check 3-connected
            if best_count < 3 {
                for i in 0..4 {
                    let sub: Vec<Point> = (0..4)
                        .filter(|&idx| idx != i)
                        .map(|idx| p_arr[idx])
                        .collect();
                    if let Some(c) = minimum_enclosing_circle(&[sub[0], sub[1], sub[2]]) {
                        if c.radius <= max_radius {
                            best_count = 3;
                            best_positions =
                                (0..4).filter(|&idx| idx != i).map(|idx| pts[idx]).collect();
                            best_mec = c.radius;
                            best_center = (c.center.x.round() as i64, c.center.z.round() as i64);
                        }
                    }
                }
            }

            // Check 2-connected
            if best_count < 2 {
                for i in 0..4 {
                    for j in (i + 1)..4 {
                        let dx = pts[i].0 - pts[j].0;
                        let dz = pts[i].1 - pts[j].1;
                        let dist_sq = dx * dx + dz * dz;
                        if dist_sq <= max_dist_sq {
                            best_count = 2;
                            best_positions = vec![pts[i], pts[j]];
                            best_mec = (dist_sq as f64).sqrt() / 2.0;
                            best_center = ((pts[i].0 + pts[j].0) / 2, (pts[i].1 + pts[j].1) / 2);
                        }
                    }
                }
            }
        }
    }

    if best_count == 0 {
        let struct_seed = seed48.wrapping_add(salt) & crate::lcg::constants::MASK;
        let (ox, oz) =
            crate::lcg::structure::get_chunk_offsets(struct_seed as i64, 0, 0, 0, chunk_range);
        let px = (ox as i64) * 16 + off;
        let pz = (oz as i64) * 16 + off;
        return ClusterResult {
            count: 1,
            positions: vec![(px, pz)],
            mec_radius: 0.0,
            center: (px, pz),
        };
    }

    ClusterResult {
        count: best_count,
        positions: best_positions,
        mec_radius: best_mec,
        center: best_center,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::version::GameVersion;

    #[test]
    fn test_structure_config_retrieval() {
        let cfg = get_structure_config(StructureKind::WitchHut, GameVersion::V1_21);
        assert!(cfg.is_some());
        let c = cfg.unwrap();
        assert_eq!(c.spacing, 32);
        assert_eq!(c.separation, 8);
        assert_eq!(c.chunk_range(), 24);
        assert_eq!(c.block_offset, 2);
    }

    #[test]
    fn test_find_structure_cluster_runs() {
        let cluster =
            find_structure_cluster(12345, StructureKind::WitchHut, GameVersion::V1_21, 1, 128.0);
        // Should execute deterministically without panicking
        assert!(cluster.count <= 4);
        if cluster.count > 0 {
            assert!(!cluster.positions.is_empty());
            assert_eq!(cluster.positions.len(), cluster.count as usize);
        }

        let c875 = find_structure_cluster(
            875063645,
            StructureKind::WitchHut,
            GameVersion::V1_21,
            3,
            128.0,
        );
        assert_eq!(c875.count, 4);
        assert_eq!(c875.center, (-90, 1462));
    }

    /// Cross-validates Rust LCG structure positions against cubiomes C library positions.
    #[test]
    fn test_rust_lcg_vs_cubiomes_position_match() {
        let seed64: i64 = 95701492956686685;
        let seed48: u64 = seed64 as u64 & 0xFFFF_FFFF_FFFF;

        // Rust LCG geometric positions (48-bit seed)
        let cluster = find_structure_cluster(
            seed48,
            StructureKind::WitchHut,
            GameVersion::V1_21,
            3,
            128.0,
        );
        assert_eq!(
            cluster.count, 4,
            "Rust LCG must find 4 geometric hut positions"
        );
        eprintln!("Rust LCG positions: {:?}", cluster.positions);

        // Cubiomes positions (64-bit seed, biome-validated)
        let cubiomes = crate::features::seed_map::find_structures_in_bounds(
            seed64,
            "1.21",
            "overworld",
            -500,
            500,
            1000,
            2000,
            &["witch_hut".to_string()],
        )
        .expect("cubiomes find_structures_in_bounds failed");
        eprintln!(
            "Cubiomes witch huts: {:?}",
            cubiomes.iter().map(|s| (s.x, s.z)).collect::<Vec<_>>()
        );

        assert_eq!(cubiomes.len(), 4,
            "Cubiomes must find exactly 4 witch huts for verified seed 95701492956686685. Found: {:?}",
            cubiomes.iter().map(|s| (s.x, s.z)).collect::<Vec<_>>());

        // Each Rust LCG position must have a matching cubiomes position within 16 blocks
        for (rx, rz) in &cluster.positions {
            let matched = cubiomes
                .iter()
                .any(|s| (s.x as i64 - rx).abs() <= 16 && (s.z as i64 - rz).abs() <= 16);
            assert!(
                matched,
                "Rust LCG position ({}, {}) has no cubiomes match! cubiomes={:?}",
                rx,
                rz,
                cubiomes.iter().map(|s| (s.x, s.z)).collect::<Vec<_>>()
            );
        }
    }

    /// Verify that seed48 as 64-bit (upper=0) has NO witch huts (wrong biome).
    #[test]
    fn test_seed48_as_64bit_has_no_witch_huts() {
        let seed48_as_64: i64 = 875063645;
        let cubiomes = crate::features::seed_map::find_structures_in_bounds(
            seed48_as_64,
            "1.21",
            "overworld",
            -500,
            500,
            1000,
            2000,
            &["witch_hut".to_string()],
        )
        .expect("cubiomes failed");
        eprintln!(
            "Cubiomes witch huts for seed48-as-64 {}: {:?}",
            seed48_as_64,
            cubiomes.iter().map(|s| (s.x, s.z)).collect::<Vec<_>>()
        );
        assert!(
            cubiomes.is_empty(),
            "Seed 875063645 with upper=0 must have NO witch huts (Plains biome). Found: {:?}",
            cubiomes.iter().map(|s| (s.x, s.z)).collect::<Vec<_>>()
        );
    }
}
