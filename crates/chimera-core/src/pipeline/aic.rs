//! # Autonomous Intelligent Calculation (AIC) Engine
//!
//! Autonomous TMC seed evaluation pipeline backed by `cubiomes` as the single
//! source of truth for biomes, terrain surface heights, world spawn, and
//! Nether Fortress locations.
//!
//! Experimental/inaccurate MC 1.18–1.21 modules (legacy LCG dungeons and
//! unsimulated stronghold portal eye counts) are strictly excluded from scoring.

use crate::features::biome::{BiomeGenerator, BiomeID, Dimension};
use crate::features::geometry::AFK_RADIUS;
use crate::features::pieces::HeuristicFortressApproximator;
use crate::features::slime::{slime_density_map, SlimeGrid};
use crate::features::spawn::{spawn_distance, SpawnPoint};
use crate::features::structures::StructureKind;
use crate::features::version::GameVersion;
use crate::ipc::{ModuleScoreDto, SeedInfoDto, SlimeHeatmapDto, StructureDto};
use crate::pipeline::compound::has_village_nearby;
use serde::{Deserialize, Serialize};

/// Autonomous evaluation result generated purely by the AIC algorithm.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AicEvaluation {
    pub seed: i64,
    pub total_score: f64,
    pub tier_grade: String, // "S+", "S", "A", "B", "C"
    pub afk_sweet_spot: (i64, i64, i64),
    pub nether_hub_coords: (i64, i64),
    pub synergy_multiplier: f64,
    pub logistics_factor: f64,
    pub structures: Vec<StructureDto>,
    pub score_breakdown: Vec<ModuleScoreDto>,
    pub slime_heatmap: Option<SlimeHeatmapDto>,
    pub technical_summary: String,
}

impl AicEvaluation {
    /// Convert to the standard SeedInfoDto for frontend/CLI IPC consumption.
    pub fn to_seed_info_dto(&self) -> SeedInfoDto {
        SeedInfoDto {
            seed: self.seed,
            structures: self.structures.clone(),
            module_scores: self.score_breakdown.clone(),
            slime_heatmap: self.slime_heatmap.clone(),
            score: self.total_score,
            tier_grade: Some(self.tier_grade.clone()),
            afk_sweet_spot: Some(self.afk_sweet_spot),
            nether_coords: Some(self.nether_hub_coords),
            synergy_multiplier: Some(self.synergy_multiplier),
        }
    }
}

/// AIC Autonomous Calculation Pipeline Configuration
#[derive(Debug, Clone)]
pub struct AicConfig {
    pub version: GameVersion,
    pub scan_radius_regions: i32,
    pub max_afk_radius: f64,
}

impl Default for AicConfig {
    fn default() -> Self {
        Self {
            version: GameVersion::default(),
            scan_radius_regions: 6, // ~3000 blocks radius around spawn
            max_afk_radius: AFK_RADIUS,
        }
    }
}

pub struct AicEngine {
    config: AicConfig,
}

impl AicEngine {
    pub fn new(config: AicConfig) -> Self {
        Self { config }
    }

    /// Autonomously evaluate a seed across all verified AIC stages.
    pub fn evaluate_seed(&self, seed: i64) -> AicEvaluation {
        let seed64 = seed as u64;
        let seed48 = seed64 & crate::lcg::constants::MASK;
        let overworld_gen =
            BiomeGenerator::new_with_version(seed64, Dimension::Overworld, self.config.version);

        let mut structures = Vec::new();
        let mut score_breakdown = Vec::new();
        let mut distinct_farm_types = Vec::new();
        let mut base_total_score = 0.0f64;

        // -------------------------------------------------------------
        // STAGE 1: Witch Hut Cluster Evaluation (Pack Spawning & MEC)
        // -------------------------------------------------------------
        let (witch_count, witch_positions, witch_mec, witch_center) =
            self.find_optimal_cluster(seed48, StructureKind::WitchHut, &overworld_gen);
        let mut witch_avg_y: Option<i32> = None;

        if witch_count > 0 {
            distinct_farm_types.push("WitchHut");
            // Production exponent: 1->1, 2->2.5, 3->6.25, 4->16.0 (TMC exponential value of multi-huts)
            let base_output = 160.0 * 2.5f64.powi(witch_count as i32 - 1);

            // Geometric compactness efficiency: closer huts allow tighter player standing radius
            let geom_eff = ((self.config.max_afk_radius - witch_mec).max(0.0)
                / self.config.max_afk_radius)
                .powf(1.1);
            let geom_factor = 0.75 + 0.25 * geom_eff;

            // Real approximate terrain height per hut via cubiomes::mapApproxHeight
            let witch_heights: Vec<i32> = witch_positions
                .iter()
                .map(|(px, pz)| overworld_gen.get_surface_height(*px as i32, *pz as i32))
                .collect();
            let avg_y = (witch_heights.iter().map(|&h| h as f64).sum::<f64>()
                / witch_heights.len() as f64)
                .round() as i32;
            witch_avg_y = Some(avg_y);

            // Pack spawn height efficiency: sea level Y=64 gets 1.0; lower terrain gets bonus
            let height_bonus = 1.0 + (64 - avg_y).max(0) as f64 * 0.05;

            let score = base_output * geom_factor * height_bonus;
            base_total_score += score;

            for (i, (px, pz)) in witch_positions.iter().enumerate() {
                structures.push(StructureDto {
                    kind: format!("witch_hut_{}", i + 1),
                    x: *px,
                    z: *pz,
                    y: Some(witch_heights[i]),
                    count: Some(witch_count),
                    details: Some(format!(
                        "Hut {} of {} (MEC 半徑: {:.1}m, Y={})",
                        i + 1,
                        witch_count,
                        witch_mec,
                        witch_heights[i]
                    )),
                });
            }

            score_breakdown.push(ModuleScoreDto {
                module_type: "WitchHutCluster".into(),
                raw_value: witch_count as f64,
                weighted_score: score,
                details: format!(
                    "{}-連女巫小屋聚落 (MEC={:.1}m, 平均Y={}, 物理生怪效率={:.2}x)",
                    witch_count,
                    witch_mec,
                    avg_y,
                    geom_factor * height_bonus
                ),
            });
        }

        // -------------------------------------------------------------
        // STAGE 2: Ocean Monument Cluster Evaluation
        // -------------------------------------------------------------
        let (monument_count, monument_positions, monument_mec, _monument_center) =
            self.find_optimal_cluster(seed48, StructureKind::OceanMonument, &overworld_gen);

        if monument_count > 0 {
            distinct_farm_types.push("OceanMonument");
            let base_output = 140.0 * 2.4f64.powi(monument_count as i32 - 1);
            let geom_factor = 0.8
                + 0.2
                    * ((self.config.max_afk_radius - monument_mec).max(0.0)
                        / self.config.max_afk_radius);
            let score = base_output * geom_factor;
            base_total_score += score;

            for (i, (px, pz)) in monument_positions.iter().enumerate() {
                let my = overworld_gen.get_surface_height(*px as i32, *pz as i32);
                structures.push(StructureDto {
                    kind: format!("ocean_monument_{}", i + 1),
                    x: *px,
                    z: *pz,
                    y: Some(my),
                    count: Some(monument_count),
                    details: Some(format!(
                        "Monument {} of {} (MEC 半徑: {:.1}m)",
                        i + 1,
                        monument_count,
                        monument_mec
                    )),
                });
            }

            score_breakdown.push(ModuleScoreDto {
                module_type: "OceanMonumentCluster".into(),
                raw_value: monument_count as f64,
                weighted_score: score,
                details: format!(
                    "{}-連海底神殿 (MEC={:.1}m, 守衛者產能評分={:.1})",
                    monument_count, monument_mec, score
                ),
            });
        }

        // -------------------------------------------------------------
        // STAGE 3: Pillager Outpost (Village Interference Clearance)
        // -------------------------------------------------------------
        let (_outpost_count, outpost_positions, _outpost_mec, _outpost_center) =
            self.find_optimal_cluster(seed48, StructureKind::PillagerOutpost, &overworld_gen);

        // Filter outposts with natural village collision within 160m (10 chunks)
        let valid_outposts: Vec<(i64, i64)> = outpost_positions
            .into_iter()
            .filter(|(px, pz)| !has_village_nearby(seed48, (*px >> 4) as i32, (*pz >> 4) as i32))
            .collect();

        if !valid_outposts.is_empty() {
            distinct_farm_types.push("PillagerOutpost");
            let count = valid_outposts.len() as u32;
            let base_output = 150.0 * 2.5f64.powi(count as i32 - 1);
            let score = base_output;
            base_total_score += score;

            for (i, (px, pz)) in valid_outposts.iter().enumerate() {
                let oy = overworld_gen.get_surface_height(*px as i32, *pz as i32);
                structures.push(StructureDto {
                    kind: format!("pillager_outpost_{}", i + 1),
                    x: *px,
                    z: *pz,
                    y: Some(oy),
                    count: Some(count),
                    details: Some(format!(
                        "前哨站 {} of {} (已排除天然村莊干擾)",
                        i + 1,
                        count
                    )),
                });
            }

            score_breakdown.push(ModuleScoreDto {
                module_type: "PillagerOutpostRaid".into(),
                raw_value: count as f64,
                weighted_score: score,
                details: format!("{}-連前哨站 (無村莊床鋪干擾，支持極限堆疊突襲農場)", count),
            });
        }

        // -------------------------------------------------------------
        // STAGE 4: Nether Fortress & Wither Skeleton Spawning Topo
        // -------------------------------------------------------------
        let nether_gen =
            BiomeGenerator::new_with_version(seed64, Dimension::Nether, self.config.version);
        let nether_radius = (self.config.scan_radius_regions * 64).max(1024);
        let real_fortresses = nether_gen.find_nether_fortresses_in_bounds(
            -nether_radius,
            nether_radius,
            -nether_radius,
            nether_radius,
        );

        let mut best_fortress: Option<(
            i32,
            i32,
            BiomeID,
            f64,
            u32,
            u32,
            Vec<(i64, i32, i64)>,
            bool,
        )> = None;
        let mut best_key: (i64, i64) = (i64::MIN, i64::MIN);
        let mut fortress_gen = HeuristicFortressApproximator::new();

        for (fx, fz) in real_fortresses {
            let biome = nether_gen.get_biome_at(fx, 64, fz);
            let ssv_bonus = if biome == BiomeID::SoulSandValley {
                1.6
            } else {
                1.0
            };
            fortress_gen.evaluate(fx >> 4, fz >> 4, seed48);
            let crossroads = fortress_gen.crossroads_count;
            let base_output = (crossroads as f64).powf(1.4) * 35.0;
            let cr_score = (base_output * ssv_bonus).round() as i64;
            let dist_sq = (fx as i64) * (fx as i64) + (fz as i64) * (fz as i64);
            let key = (cr_score, -dist_sq);
            if key > best_key {
                best_key = key;
                let duals = fortress_gen.find_dual_blaze_spawners(32.0);
                let spawner_coords = fortress_gen
                    .spawner_locations
                    .iter()
                    .map(|sp| (sp.x, sp.y, sp.z))
                    .collect();
                best_fortress = Some((
                    fx,
                    fz,
                    biome,
                    ssv_bonus,
                    crossroads,
                    fortress_gen.blaze_spawners_count,
                    spawner_coords,
                    !duals.is_empty(),
                ));
            }
        }

        if let Some((fx, fz, biome, ssv_bonus, crossroads, blaze_spawners, spawners, has_dual)) =
            best_fortress
        {
            if crossroads >= 2 {
                distinct_farm_types.push("NetherFortress");
                let base_output = (crossroads as f64).powf(1.4) * 35.0;
                let score = base_output * ssv_bonus;
                base_total_score += score;

                let biome_label = if biome == BiomeID::SoulSandValley {
                    "SoulSandValley, SSV 加成 1.6x"
                } else {
                    "非靈魂沙谷, 無 SSV 加成 1.0x"
                };

                structures.push(StructureDto {
                    kind: "nether_fortress".into(),
                    x: fx as i64,
                    z: fz as i64,
                    y: Some(64),
                    count: Some(crossroads),
                    details: Some(format!(
                        "{} 個凋靈骷髏生成十字路口 [Nether Fortress] ({:?})",
                        crossroads, biome
                    )),
                });

                score_breakdown.push(ModuleScoreDto {
                    module_type: "FortressCrossroads".into(),
                    raw_value: crossroads as f64,
                    weighted_score: score,
                    details: format!(
                        "{} 個交叉路口堡壘 ({}, {}) [{}]",
                        crossroads, fx, fz, biome_label
                    ),
                });
            }

            if blaze_spawners > 0 {
                distinct_farm_types.push("BlazeSpawner");
                let dual_mult = if has_dual { 1.5 } else { 1.0 };
                let blaze_score = (blaze_spawners as f64).powf(1.3) * 40.0 * dual_mult;
                base_total_score += blaze_score;

                if let Some(&(sx, sy, sz)) = spawners.first() {
                    structures.push(StructureDto {
                        kind: "blaze_spawner".into(),
                        x: sx,
                        z: sz,
                        y: Some(sy),
                        count: Some(blaze_spawners),
                        details: Some(format!(
                            "{} 個烈焰人刷怪籠 [Blaze Spawner]{}",
                            blaze_spawners,
                            if has_dual {
                                " (具備單一掛機點雙刷怪籠!)"
                            } else {
                                ""
                            }
                        )),
                    });
                }

                score_breakdown.push(ModuleScoreDto {
                    module_type: "BlazeSpawner".into(),
                    raw_value: blaze_spawners as f64,
                    weighted_score: blaze_score,
                    details: format!(
                        "{} 個烈焰人刷怪籠{}",
                        blaze_spawners,
                        if has_dual {
                            " (雙刷怪籠有效距離加成 1.5x)"
                        } else {
                            ""
                        }
                    ),
                });
            }
        }

        // -------------------------------------------------------------
        // STAGE 5: Slime Chunk Factory Density & Sliding Window
        // -------------------------------------------------------------
        let primary_center = if witch_count > 0 {
            witch_center
        } else if let Some(s) = structures.first() {
            (s.x, s.z)
        } else {
            (0, 0)
        };

        let center_cx = (primary_center.0 >> 4) as i32;
        let center_cz = (primary_center.1 >> 4) as i32;
        let slime_grid = SlimeGrid::new(seed, center_cx - 16, center_cz - 16, 32, 32);
        let slime_density = slime_density_map(&slime_grid, 16, 16);
        let peak_slime = slime_density.max_score();

        if peak_slime >= 12 {
            distinct_farm_types.push("SlimeChunk");
            let base_output = (peak_slime as f64).powf(1.15) * 8.0;
            base_total_score += base_output;

            score_breakdown.push(ModuleScoreDto {
                module_type: "SlimeProductivity".into(),
                raw_value: peak_slime as f64,
                weighted_score: base_output,
                details: format!("掛機點周圍 16x16 窗口峰值: {} 史萊姆區塊", peak_slime),
            });
        }

        // -------------------------------------------------------------
        // STAGE 6: Synergy Multiplier & Logistics Feasibility
        // -------------------------------------------------------------
        // Cross-Farm Hub Synergy: having multiple distinct TMC farms in the same seed provides exponential utility!
        let distinct_count = distinct_farm_types.len();
        let synergy_multiplier = if distinct_count > 1 {
            1.0 + 0.20 * (distinct_count as f64 - 1.0)
        } else {
            1.0
        };

        // Nether 8:1 Transit Logistics:
        // Measure real transit distance from the cubiomes-verified world spawn point
        let spawn = overworld_gen
            .get_world_spawn()
            .map(|(sx, sz)| SpawnPoint::new(sx as i64, sz as i64, true))
            .unwrap_or_default();
        let primary_dist_ow = spawn_distance(primary_center.0, primary_center.1, spawn);
        let nether_dist = primary_dist_ow / 8.0;
        let nether_hub = (primary_center.0 / 8, primary_center.1 / 8);

        // Smooth Sigmoid decay: negligible friction under 250 Nether blocks (~2000 OW blocks)
        let logistics_factor =
            (1.0 / (1.0 + ((nether_dist - 250.0) / 80.0).exp())).clamp(0.40, 1.0);

        let final_total_score = base_total_score * synergy_multiplier * logistics_factor;

        // -------------------------------------------------------------
        // STAGE 7: Autonomous TMC Tier Grade Assignment
        // -------------------------------------------------------------
        let tier_grade = if final_total_score >= 1200.0 || witch_count >= 4 || monument_count >= 4 {
            "S+".to_string()
        } else if final_total_score >= 800.0 || witch_count >= 3 || monument_count >= 3 {
            "S".to_string()
        } else if final_total_score >= 500.0 || witch_count >= 2 {
            "A".to_string()
        } else if final_total_score >= 250.0 {
            "B".to_string()
        } else {
            "C".to_string()
        };

        // Optimal 3D Elevated AFK Sweet Spot coordinate:
        // Uses actual primary base surface Y + sqrt(128^2 - mec^2) to minimize
        // underground cave mob spawning and perimeter clearing effort.
        let primary_base_y = witch_avg_y.unwrap_or_else(|| {
            overworld_gen.get_surface_height(primary_center.0 as i32, primary_center.1 as i32)
        }) as i64;
        let optimal_afk_y = if witch_count >= 2 && witch_mec > 0.0 && witch_mec < 127.0 {
            let max_elevation = (128.0 * 128.0 - witch_mec * witch_mec).sqrt() - 3.0;
            primary_base_y + (max_elevation.max(0.0) as i64)
        } else {
            primary_base_y
        };
        let afk_sweet_spot = (primary_center.0, optimal_afk_y, primary_center.1);

        // Slime Heatmap around primary center
        let slime_heatmap = self.generate_slime_heatmap(seed, primary_center.0, primary_center.1);

        // Generate Human-Readable Technical Viability Summary
        let technical_summary = format!(
            "等級: {} | 總評分: {:.1} (基礎 {:.1} × 綜效 {:.2}x × 交通 {:.2}x) | 主農場3D高空掛機點: ({}, {}, {}) | 地獄樞紐通道: ({}, 120, {}) [下界距離: {:.0}m]",
            tier_grade,
            final_total_score,
            base_total_score,
            synergy_multiplier,
            logistics_factor,
            afk_sweet_spot.0, afk_sweet_spot.1, afk_sweet_spot.2,
            nether_hub.0, nether_hub.1,
            nether_dist
        );

        AicEvaluation {
            seed,
            total_score: final_total_score,
            tier_grade,
            afk_sweet_spot,
            nether_hub_coords: nether_hub,
            synergy_multiplier,
            logistics_factor,
            structures,
            score_breakdown,
            slime_heatmap,
            technical_summary,
        }
    }

    /// Finds the optimal multi-structure cluster and calculates its Welzl MEC and geometric center, verified by cubiomes biome.
    fn find_optimal_cluster(
        &self,
        seed48: u64,
        kind: StructureKind,
        biome_gen: &BiomeGenerator,
    ) -> (u32, Vec<(i64, i64)>, f64, (i64, i64)) {
        let res = crate::features::structures::find_structure_cluster(
            seed48,
            kind,
            self.config.version,
            self.config.scan_radius_regions,
            self.config.max_afk_radius,
        );
        if res.count == 0 {
            return (0, Vec::new(), 0.0, (0, 0));
        }
        let valid_positions: Vec<(i64, i64)> = res
            .positions
            .into_iter()
            .filter(|&(px, pz)| biome_gen.is_valid_structure_biome(px as i32, pz as i32, kind))
            .collect();
        if valid_positions.is_empty() {
            return (0, Vec::new(), 0.0, (0, 0));
        }
        let pts: Vec<crate::features::geometry::Point> = valid_positions
            .iter()
            .map(|&(x, z)| crate::features::geometry::Point::new(x as f64, z as f64))
            .collect();
        if let Some(c) = crate::features::geometry::minimum_enclosing_circle(&pts) {
            if c.radius <= self.config.max_afk_radius {
                return (
                    valid_positions.len() as u32,
                    valid_positions,
                    c.radius,
                    (c.center.x.round() as i64, c.center.z.round() as i64),
                );
            }
        }
        (0, Vec::new(), 0.0, (0, 0))
    }

    /// Generates a 32x32 chunk Slime bitmap centered at the given block coordinate.
    fn generate_slime_heatmap(
        &self,
        world_seed: i64,
        center_x: i64,
        center_z: i64,
    ) -> Option<SlimeHeatmapDto> {
        crate::features::slime::generate_slime_heatmap(world_seed, center_x, center_z)
    }
}
