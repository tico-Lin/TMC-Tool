//! Multi-Tier Compound Pipeline Integration
//!
//! High-performance TMC modular pipeline that evaluates Minecraft seeds
//! based on user-configured scoring modules and structural generation rules.

use crate::features::geometry::AFK_RADIUS;
use crate::features::pieces::HeuristicFortressApproximator;
use crate::features::scoring::{ModuleResult, ScoringModule, SearchGoalProfile};
use crate::features::slime::{slime_density_map, SlimeGrid};
use crate::features::spawn::{estimate_world_spawn_fast, spawn_distance};
use crate::features::structures::StructureKind;
use crate::ipc::{ModuleScoreDto, SeedInfoDto, SlimeHeatmapDto, StructureDto};
use crate::pipeline::tier0::{tier0_check_seed, QuadSearchConfig, StructureType};

/// Search profiles supported by Chimera.
#[derive(Clone, Debug)]
pub enum SearchProfile {
    AicAutonomous,
    QuadWitchHut,
    QuadMonument,
    QuadPillagerOutpost,
    SoulSandFortress { min_crossroads: u32 },
    SlimeSpecialist,
    Modular,
}

/// Checks if an outpost candidate chunk has a village within 10 chunks.
#[inline(always)]
#[must_use]
pub fn has_village_nearby(seed48: u64, cx: i32, cz: i32) -> bool {
    !crate::lcg::structure::is_outpost_generation_valid(seed48, cx, cz)
}

/// Expands a 48-bit structure seed across all 65,536 upper-16-bit values,
/// reusing a single `BiomeGenerator` via `set_seed()` on the caller thread
/// (no 65,536x allocations and no nested Rayon oversubscription).
#[must_use]
pub fn expand_48bit_to_64bit_biomes(
    seed48: u64,
    positions: &[(i64, i64)],
    kind: StructureKind,
    version: crate::features::version::GameVersion,
    min_valid_count: usize,
    max_results: Option<usize>,
) -> Vec<i64> {
    let total = positions.len();
    if total < min_valid_count || max_results == Some(0) {
        return Vec::new();
    }

    let mut bg = crate::features::biome::BiomeGenerator::new_with_version(
        seed48,
        crate::features::biome::Dimension::Overworld,
        version,
    );
    let mut valid_seeds = Vec::new();

    for upper in 0..65536u64 {
        let seed64 = ((upper as i64) << 48) | (seed48 as i64);
        bg.set_seed(seed64 as u64);

        let mut valid = 0usize;
        for (idx, &(x, z)) in positions.iter().enumerate() {
            if bg.is_valid_structure_biome(x as i32, z as i32, kind) {
                valid += 1;
            }
            if valid + (total - idx - 1) < min_valid_count {
                break;
            }
        }

        if valid >= min_valid_count {
            valid_seeds.push(seed64);
            if let Some(limit) = max_results {
                if valid_seeds.len() >= limit {
                    break;
                }
            }
        }
    }

    valid_seeds
}

/// Parallel coarse-chunked variant of [`expand_48bit_to_64bit_biomes`] for standalone
/// single-seed expansion. Allocates at most 1 `BiomeGenerator` per Rayon worker thread
/// via `map_init` and returns verified 64-bit seeds in deterministic ascending order.
#[must_use]
pub fn expand_48bit_to_64bit_biomes_parallel(
    seed48: u64,
    positions: &[(i64, i64)],
    kind: StructureKind,
    version: crate::features::version::GameVersion,
    min_valid_count: usize,
) -> Vec<i64> {
    use rayon::prelude::*;

    let total = positions.len();
    if total < min_valid_count {
        return Vec::new();
    }

    const CHUNK: u64 = 4096;
    const NUM_CHUNKS: u64 = 65536 / CHUNK;

    let mut valid_seeds: Vec<i64> = (0..NUM_CHUNKS)
        .into_par_iter()
        .map_init(
            || {
                crate::features::biome::BiomeGenerator::new_with_version(
                    seed48,
                    crate::features::biome::Dimension::Overworld,
                    version,
                )
            },
            |bg, chunk_idx| {
                let start = chunk_idx * CHUNK;
                let end = start + CHUNK;
                let mut local = Vec::new();
                for upper in start..end {
                    let seed64 = ((upper as i64) << 48) | (seed48 as i64);
                    bg.set_seed(seed64 as u64);

                    let mut valid = 0usize;
                    for (idx, &(x, z)) in positions.iter().enumerate() {
                        if bg.is_valid_structure_biome(x as i32, z as i32, kind) {
                            valid += 1;
                        }
                        if valid + (total - idx - 1) < min_valid_count {
                            break;
                        }
                    }

                    if valid >= min_valid_count {
                        local.push(seed64);
                    }
                }
                local
            },
        )
        .flatten()
        .collect();

    valid_seeds.sort_unstable_by_key(|&s| s as u64);
    valid_seeds
}

pub struct CompoundPipeline {
    pub profile: SearchProfile,
    pub config: QuadSearchConfig,
    pub goals: SearchGoalProfile,
    pub version: crate::features::version::GameVersion,
}

impl CompoundPipeline {
    pub fn new(
        profile: SearchProfile,
        bounds: Option<crate::features::bounds::CoordinateBounds>,
        goals: SearchGoalProfile,
        version: crate::features::version::GameVersion,
    ) -> Self {
        let config = match profile {
            SearchProfile::QuadWitchHut => QuadSearchConfig {
                structure: StructureType::WitchHut,
                regions: [(-1, -1), (0, -1), (-1, 0), (0, 0)],
                max_afk_radius: AFK_RADIUS,
                bounds,
                version,
            },
            SearchProfile::QuadMonument => QuadSearchConfig {
                structure: StructureType::OceanMonument,
                regions: [(0, 0), (0, -1), (-1, 0), (-1, -1)],
                max_afk_radius: 128.0,
                bounds,
                version,
            },
            SearchProfile::QuadPillagerOutpost => QuadSearchConfig {
                structure: StructureType::PillagerOutpost,
                regions: [(0, 0), (0, -1), (-1, 0), (-1, -1)],
                max_afk_radius: 128.0,
                bounds,
                version,
            },
            SearchProfile::AicAutonomous => QuadSearchConfig {
                structure: StructureType::WitchHut,
                regions: [(-1, -1), (0, -1), (-1, 0), (0, 0)],
                max_afk_radius: AFK_RADIUS,
                bounds,
                version,
            },
            SearchProfile::Modular => {
                let mut cluster_cfg = None;
                for module in &goals.modules {
                    match module {
                        ScoringModule::WitchHut {
                            max_afk_radius,
                            min_count,
                            ..
                        } if *min_count >= 3 => {
                            cluster_cfg = Some((
                                StructureType::WitchHut,
                                [(-1, -1), (0, -1), (-1, 0), (0, 0)],
                                *max_afk_radius,
                            ));
                            break;
                        }
                        ScoringModule::PillagerOutpost {
                            max_afk_radius,
                            min_count,
                            ..
                        } if *min_count >= 3 => {
                            cluster_cfg = Some((
                                StructureType::PillagerOutpost,
                                [(0, 0), (0, -1), (-1, 0), (-1, -1)],
                                *max_afk_radius,
                            ));
                            break;
                        }
                        _ => {}
                    }
                }
                if let Some((structure, regions, max_afk_radius)) = cluster_cfg {
                    QuadSearchConfig {
                        structure,
                        regions,
                        max_afk_radius,
                        bounds,
                        version,
                    }
                } else {
                    QuadSearchConfig {
                        structure: StructureType::WitchHut,
                        regions: [(0, 0), (0, 0), (0, 0), (0, 0)],
                        max_afk_radius: 9999.0,
                        bounds,
                        version,
                    }
                }
            }
            SearchProfile::SoulSandFortress { .. } | SearchProfile::SlimeSpecialist => {
                QuadSearchConfig {
                    structure: StructureType::WitchHut,
                    regions: [(0, 0), (0, 0), (0, 0), (0, 0)],
                    max_afk_radius: 9999.0,
                    bounds,
                    version,
                }
            }
        };
        Self {
            profile,
            config,
            goals,
            version,
        }
    }

    /// Returns the list of active (non-disabled) scoring module names for telemetry reporting.
    #[must_use]
    pub fn active_module_names(&self) -> Vec<String> {
        match &self.profile {
            SearchProfile::AicAutonomous => vec![
                "WitchHutCluster".into(),
                "OceanMonumentCluster".into(),
                "PillagerOutpostRaid".into(),
                "FortressCrossroads".into(),
                "BlazeSpawner".into(),
                "SlimeProductivity".into(),
            ],
            SearchProfile::QuadWitchHut => vec!["WitchHut".into()],
            SearchProfile::QuadMonument => vec!["OceanMonument".into()],
            SearchProfile::QuadPillagerOutpost => vec!["PillagerOutpost".into()],
            SearchProfile::SoulSandFortress { .. } => vec!["FortressCrossroads".into()],
            SearchProfile::SlimeSpecialist => vec!["SlimeProductivity".into()],
            SearchProfile::Modular => self
                .goals
                .modules
                .iter()
                .filter_map(|m| match m {
                    ScoringModule::PillagerOutpost { .. } => Some("PillagerOutpost".into()),
                    ScoringModule::WitchHut { .. } => Some("WitchHut".into()),
                    ScoringModule::FortressCrossroads { .. } => Some("FortressCrossroads".into()),
                    ScoringModule::BlazeSpawner { .. } => Some("BlazeSpawner".into()),
                    ScoringModule::SlimeProductivity { .. } => Some("SlimeProductivity".into()),
                    ScoringModule::DistancePenalty { .. } => Some("DistancePenalty".into()),
                    ScoringModule::MultiSpawner { .. } | ScoringModule::TwelveEyePortal { .. } => {
                        None
                    }
                })
                .collect(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_quad_cluster_results(
        &self,
        seed48: u64,
        cand: &crate::pipeline::tier0::Tier0Candidate,
        kind: StructureKind,
        kind_prefix: &str,
        label: &str,
        module_type: &str,
        base_score: f64,
        detail_suffix: &str,
        results: &mut Vec<SeedInfoDto>,
    ) {
        let valid_64bit_seeds = expand_48bit_to_64bit_biomes(
            seed48,
            &cand.positions,
            kind,
            self.version,
            cand.positions.len(),
            None,
        );
        if valid_64bit_seeds.is_empty() {
            return;
        }

        let cx = cand.center.0;
        let cz = cand.center.1;
        let score = base_score + (128.0 - cand.mec_radius).max(0.0) * 2.0;
        let mut bg = crate::features::biome::BiomeGenerator::new_with_version(
            valid_64bit_seeds[0] as u64,
            crate::features::biome::Dimension::Overworld,
            self.version,
        );

        for real_seed in valid_64bit_seeds {
            bg.set_seed(real_seed as u64);
            let slime_heatmap = self.generate_slime_heatmap(real_seed, cx, cz);
            let mut sum_y = 0i64;
            let structures: Vec<StructureDto> = cand
                .positions
                .iter()
                .enumerate()
                .map(|(i, (x, z))| {
                    let y = bg.get_surface_height(*x as i32, *z as i32);
                    sum_y += y as i64;
                    let details = if kind == StructureKind::PillagerOutpost {
                        format!("{} {} (village-free)", label, i + 1)
                    } else {
                        format!("{} {} (MEC radius: {:.1}m)", label, i + 1, cand.mec_radius)
                    };
                    StructureDto {
                        kind: format!("{}_{}", kind_prefix, i + 1),
                        x: *x,
                        z: *z,
                        y: Some(y),
                        count: Some(4),
                        details: Some(details),
                    }
                })
                .collect();
            let avg_y = (sum_y as f64 / cand.positions.len() as f64).round() as i64;

            results.push(SeedInfoDto {
                seed: real_seed,
                structures,
                module_scores: vec![ModuleScoreDto {
                    module_type: module_type.into(),
                    raw_value: 4.0,
                    weighted_score: score,
                    details: format!("{} (radius: {:.1}m)", detail_suffix, cand.mec_radius),
                }],
                slime_heatmap,
                score,
                tier_grade: Some("S+".into()),
                afk_sweet_spot: Some((cx, avg_y, cz)),
                nether_coords: Some((cx / 8, cz / 8)),
                synergy_multiplier: Some(1.0),
            });
        }
    }

    /// Evaluates a 48-bit structure seed candidate according to current profile.
    pub fn evaluate_seed48(&self, seed48: u64) -> Vec<SeedInfoDto> {
        let mut results = Vec::new();

        match &self.profile {
            SearchProfile::AicAutonomous => {
                let aic_config = crate::pipeline::aic::AicConfig {
                    version: self.version,
                    scan_radius_regions: 4,
                    max_afk_radius: AFK_RADIUS,
                };
                let engine = crate::pipeline::aic::AicEngine::new(aic_config);

                if self.version.is_64bit_biome() {
                    let cluster = crate::features::structures::find_structure_cluster(
                        seed48,
                        StructureKind::WitchHut,
                        self.version,
                        4,
                        AFK_RADIUS,
                    );
                    if cluster.count >= 3 {
                        let valid_64bit_seeds = expand_48bit_to_64bit_biomes(
                            seed48,
                            &cluster.positions,
                            StructureKind::WitchHut,
                            self.version,
                            3,
                            Some(8),
                        );

                        for real_seed in valid_64bit_seeds {
                            let eval = engine.evaluate_seed(real_seed);
                            if eval.total_score >= 450.0 {
                                results.push(eval.to_seed_info_dto());
                            }
                        }
                        return results;
                    }
                }

                let eval = engine.evaluate_seed(seed48 as i64);
                if eval.total_score >= 450.0 {
                    results.push(eval.to_seed_info_dto());
                }
            }
            SearchProfile::Modular => {
                self.evaluate_modular(seed48, &mut results);
            }
            SearchProfile::QuadWitchHut => {
                if let Some(cand) = tier0_check_seed(seed48, &self.config) {
                    self.emit_quad_cluster_results(
                        seed48,
                        &cand,
                        StructureKind::WitchHut,
                        "witch_hut",
                        "Hut",
                        "WitchHut",
                        450.0,
                        "4-connected witch hut",
                        &mut results,
                    );
                }
            }
            SearchProfile::QuadMonument => {
                if let Some(cand) = tier0_check_seed(seed48, &self.config) {
                    self.emit_quad_cluster_results(
                        seed48,
                        &cand,
                        StructureKind::OceanMonument,
                        "ocean_monument",
                        "Monument",
                        "OceanMonument",
                        420.0,
                        "4-connected ocean monument",
                        &mut results,
                    );
                }
            }
            SearchProfile::QuadPillagerOutpost => {
                if let Some(cand) = tier0_check_seed(seed48, &self.config) {
                    let village_free = cand.positions.iter().all(|&(px, pz)| {
                        !has_village_nearby(seed48, (px >> 4) as i32, (pz >> 4) as i32)
                    });
                    if village_free {
                        self.emit_quad_cluster_results(
                            seed48,
                            &cand,
                            StructureKind::PillagerOutpost,
                            "pillager_outpost",
                            "Outpost",
                            "PillagerOutpost",
                            480.0,
                            "4-connected raid outpost (village-free)",
                            &mut results,
                        );
                    }
                }
            }
            SearchProfile::SoulSandFortress { min_crossroads } => {
                let min_cr = *min_crossroads;
                let nether_gen = crate::features::biome::BiomeGenerator::new_with_version(
                    seed48,
                    crate::features::biome::Dimension::Nether,
                    self.version,
                );
                let real_fortresses =
                    nether_gen.find_nether_fortresses_in_bounds(-1024, 1024, -1024, 1024);
                let mut fortress_gen = HeuristicFortressApproximator::new();
                let mut best: Option<(i32, i32, u32)> = None;
                for (fx, fz) in real_fortresses {
                    let biome = nether_gen.get_biome_at(fx, 64, fz);
                    if biome != crate::features::biome::BiomeID::SoulSandValley {
                        continue;
                    }
                    fortress_gen.evaluate(fx >> 4, fz >> 4, seed48);
                    let cr = fortress_gen.crossroads_count;
                    if cr >= min_cr && best.is_none_or(|(_, _, prev_cr)| cr > prev_cr) {
                        best = Some((fx, fz, cr));
                    }
                }
                if let Some((fx, fz, cr)) = best {
                    let score = cr as f64 * 35.0;
                    results.push(SeedInfoDto {
                        seed: seed48 as i64,
                        structures: vec![StructureDto {
                            kind: "nether_fortress".into(),
                            x: fx as i64,
                            z: fz as i64,
                            y: Some(64),
                            count: Some(cr),
                            details: Some(format!(
                                "Crossroads: {} [Nether Fortress, SoulSandValley]",
                                cr
                            )),
                        }],
                        module_scores: vec![ModuleScoreDto {
                            module_type: "FortressCrossroads".into(),
                            raw_value: cr as f64,
                            weighted_score: score,
                            details: format!(
                                "{} crossroads SSV fortress at ({}, {}) (score={:.1})",
                                cr, fx, fz, score
                            ),
                        }],
                        slime_heatmap: self.generate_slime_heatmap(seed48 as i64, 0, 0),
                        score,
                        tier_grade: Some("A".into()),
                        afk_sweet_spot: Some((fx as i64, 64, fz as i64)),
                        nether_coords: Some((fx as i64, fz as i64)),
                        synergy_multiplier: Some(1.0),
                    });
                }
            }
            SearchProfile::SlimeSpecialist => {
                let grid = SlimeGrid::new(seed48 as i64, -16, -16, 32, 32);
                let dmap = slime_density_map(&grid, 16, 16);
                let peak = dmap.max_score();
                if peak >= 14 {
                    let score = (peak as f64) * 20.0;
                    results.push(SeedInfoDto {
                        seed: seed48 as i64,
                        structures: vec![StructureDto {
                            kind: "slime_cluster".into(),
                            x: 0,
                            z: 0,
                            y: Some(30),
                            count: Some(peak),
                            details: Some(format!("Peak {} slime chunks in 16x16 window", peak)),
                        }],
                        module_scores: vec![ModuleScoreDto {
                            module_type: "SlimeProductivity".into(),
                            raw_value: peak as f64,
                            weighted_score: score,
                            details: format!("peak {} chunks in window", peak),
                        }],
                        slime_heatmap: self.generate_slime_heatmap(seed48 as i64, 0, 0),
                        score,
                        tier_grade: Some("A".into()),
                        afk_sweet_spot: Some((0, 30, 0)),
                        nether_coords: Some((0, 0)),
                        synergy_multiplier: Some(1.0),
                    });
                }
            }
        }

        results
    }

    /// Full inspection of a specific seed across the requested radius using the autonomous AIC Engine.
    pub fn inspect_seed(&self, seed: i64, range_regions: i32) -> SeedInfoDto {
        let aic_config = crate::pipeline::aic::AicConfig {
            version: self.version,
            scan_radius_regions: range_regions.clamp(2, 20),
            max_afk_radius: 128.0,
        };
        let aic_engine = crate::pipeline::aic::AicEngine::new(aic_config);
        let eval = aic_engine.evaluate_seed(seed);
        eval.to_seed_info_dto()
    }

    /// Inspects a specific 64-bit seed using the configured modular `SearchGoalProfile` and `GameVersion`.
    pub fn inspect_seed_modular(&self, seed: i64) -> SeedInfoDto {
        let mut results = Vec::new();
        self.evaluate_modular_seed64(seed as u64, &mut results);
        results.pop().unwrap_or_else(|| SeedInfoDto {
            seed,
            structures: Vec::new(),
            module_scores: Vec::new(),
            slime_heatmap: self.generate_slime_heatmap(seed, 0, 0),
            score: 0.0,
            tier_grade: Some("C".into()),
            afk_sweet_spot: None,
            nether_coords: None,
            synergy_multiplier: Some(1.0),
        })
    }

    /// Fast junction-based multi-structure cluster search.
    /// Finds 4, 3, or 2 connected structures in the given region radius.
    #[inline]
    #[must_use]
    pub fn find_structure_clusters(
        &self,
        seed48: u64,
        kind: StructureKind,
        radius_regions: i32,
        max_radius: f64,
    ) -> crate::features::structures::ClusterResult {
        crate::features::structures::find_structure_cluster(
            seed48,
            kind,
            self.version,
            radius_regions,
            max_radius,
        )
    }

    /// Evaluates modular search profiles in microseconds using junction scan.
    fn evaluate_modular(&self, seed_in: u64, results: &mut Vec<SeedInfoDto>) {
        let is_64bit_input = seed_in > crate::lcg::constants::MASK;
        let seed48 = seed_in & crate::lcg::constants::MASK;

        // If running in a 64-bit biome version (1.18+) and input is a 48-bit base seed from searcher:
        if !is_64bit_input && self.version.is_64bit_biome() {
            let mut candidate_positions = Vec::new();
            let mut candidate_kind = None;
            let mut target_min_count = 2u32;

            for module in &self.goals.modules {
                match module {
                    ScoringModule::WitchHut {
                        max_afk_radius,
                        min_count,
                        ..
                    } => {
                        let cluster = crate::features::structures::find_structure_cluster(
                            seed48,
                            StructureKind::WitchHut,
                            self.version,
                            3,
                            *max_afk_radius,
                        );
                        if cluster.count >= 2 && cluster.count >= *min_count {
                            candidate_positions = cluster.positions;
                            candidate_kind = Some(StructureKind::WitchHut);
                            target_min_count = cluster.count.max(*min_count);
                            break;
                        }
                    }
                    ScoringModule::PillagerOutpost {
                        max_afk_radius,
                        min_count,
                        ..
                    } => {
                        let cluster = crate::features::structures::find_structure_cluster(
                            seed48,
                            StructureKind::PillagerOutpost,
                            self.version,
                            3,
                            *max_afk_radius,
                        );
                        if cluster.count >= 2 && cluster.count >= *min_count {
                            candidate_positions = cluster.positions;
                            candidate_kind = Some(StructureKind::PillagerOutpost);
                            target_min_count = cluster.count.max(*min_count);
                            break;
                        }
                    }
                    _ => {}
                }
            }

            if let Some(kind) = candidate_kind {
                let filtered_positions: Vec<(i64, i64)> = if kind == StructureKind::PillagerOutpost
                {
                    candidate_positions
                        .into_iter()
                        .filter(|&(x, z)| {
                            !has_village_nearby(seed48, (x >> 4) as i32, (z >> 4) as i32)
                        })
                        .collect()
                } else {
                    candidate_positions
                };

                let valid_64bit_seeds = expand_48bit_to_64bit_biomes(
                    seed48,
                    &filtered_positions,
                    kind,
                    self.version,
                    target_min_count as usize,
                    Some(8),
                );

                for real_seed in valid_64bit_seeds {
                    self.evaluate_modular_seed64(real_seed as u64, results);
                }
                return;
            }
        }

        self.evaluate_modular_seed64(seed_in, results);
    }

    /// Evaluates modular search for a specific 64-bit or 48-bit seed.
    pub fn evaluate_modular_seed64(&self, world_seed: u64, results: &mut Vec<SeedInfoDto>) {
        let seed48 = world_seed & crate::lcg::constants::MASK;
        let mut all_structures = Vec::new();
        let mut all_module_results = Vec::new();
        let mut total_score = 0.0f64;
        let mut best_afk_center: Option<(i64, i64, i64)> = None;

        for module in &self.goals.modules {
            match module {
                ScoringModule::WitchHut {
                    weight,
                    base_exponent,
                    max_afk_radius,
                    min_count,
                    prefer_low_y,
                    y_weight,
                } => {
                    let cluster = crate::features::structures::find_structure_cluster(
                        seed48,
                        StructureKind::WitchHut,
                        self.version,
                        3,
                        *max_afk_radius,
                    );
                    if cluster.count >= *min_count {
                        let biome_gen = crate::features::biome::BiomeGenerator::new_with_version(
                            world_seed,
                            crate::features::biome::Dimension::Overworld,
                            self.version,
                        );
                        let valid_positions: Vec<(i64, i64)> = cluster
                            .positions
                            .into_iter()
                            .filter(|(px, pz)| {
                                biome_gen.is_valid_structure_biome(
                                    *px as i32,
                                    *pz as i32,
                                    StructureKind::WitchHut,
                                )
                            })
                            .collect();
                        let valid_count = valid_positions.len() as u32;
                        if valid_count >= *min_count {
                            let points: Vec<crate::features::geometry::Point> = valid_positions
                                .iter()
                                .map(|&(x, z)| {
                                    crate::features::geometry::Point::new(x as f64, z as f64)
                                })
                                .collect();
                            let (mec_radius, center) = if let Some(circle) =
                                crate::features::geometry::minimum_enclosing_circle(&points)
                            {
                                (
                                    circle.radius,
                                    (
                                        circle.center.x.round() as i64,
                                        circle.center.z.round() as i64,
                                    ),
                                )
                            } else {
                                (0.0, (valid_positions[0].0, valid_positions[0].1))
                            };

                            if mec_radius <= *max_afk_radius {
                                let base_raw =
                                    ScoringModule::exponential_score(*base_exponent, valid_count);
                                let base_score = base_raw * weight;
                                let min_y = self.version.min_y();
                                let sea_level = self.version.sea_level();
                                let mut total_y_bonus = 0.0f64;
                                let mut hut_ys = Vec::new();

                                for (i, (px, pz)) in valid_positions.iter().enumerate() {
                                    let real_y = biome_gen
                                        .get_surface_height(*px as i32, *pz as i32)
                                        .clamp(min_y, self.version.max_y());
                                    hut_ys.push(real_y);

                                    if *prefer_low_y {
                                        let dy = (sea_level - real_y).max(0) as f64;
                                        let hut_bonus = *y_weight * dy;
                                        total_y_bonus += hut_bonus;
                                    }

                                    all_structures.push(StructureDto {
                                        kind: format!("witch_hut_{}", i + 1),
                                        x: *px,
                                        z: *pz,
                                        y: Some(real_y),
                                        count: Some(valid_count),
                                        details: Some(format!(
                                            "Hut {} (Y={}, AFK甜點: {}, {}, 半徑: {:.1}m)",
                                            i + 1,
                                            real_y,
                                            center.0,
                                            center.1,
                                            mec_radius
                                        )),
                                    });
                                }

                                let final_score = base_score + total_y_bonus;
                                total_score += final_score;
                                if best_afk_center.is_none() {
                                    let avg_y = if !hut_ys.is_empty() {
                                        hut_ys.iter().sum::<i32>() / hut_ys.len() as i32
                                    } else {
                                        64
                                    };
                                    best_afk_center = Some((center.0, avg_y as i64, center.1));
                                }

                                let height_info = if *prefer_low_y {
                                    let avg_y = if !hut_ys.is_empty() {
                                        hut_ys.iter().sum::<i32>() as f64 / hut_ys.len() as f64
                                    } else {
                                        64.0
                                    };
                                    format!(", 平均Y={:.1}, Y軸加成=+{:.1}", avg_y, total_y_bonus)
                                } else {
                                    String::new()
                                };

                                all_module_results.push(ModuleResult {
                                    module_type: "WitchHut".into(),
                                    raw_value: valid_count as f64,
                                    weighted_score: final_score,
                                    details: format!("{}-connected huts (AFK甜點: {}, {}, 半徑: {:.1}m, 基礎={:.1}{}, 總得分={:.1})",
                                        valid_count, center.0, center.1, mec_radius, base_score, height_info, final_score),
                                });
                            }
                        }
                    }
                }
                ScoringModule::PillagerOutpost {
                    weight,
                    base_exponent,
                    max_afk_radius,
                    min_count,
                    prefer_low_y,
                    y_weight,
                } => {
                    let cluster = crate::features::structures::find_structure_cluster(
                        seed48,
                        StructureKind::PillagerOutpost,
                        self.version,
                        3,
                        *max_afk_radius,
                    );
                    if cluster.count >= *min_count {
                        let biome_gen = crate::features::biome::BiomeGenerator::new_with_version(
                            world_seed,
                            crate::features::biome::Dimension::Overworld,
                            self.version,
                        );
                        let valid_positions: Vec<(i64, i64)> = cluster
                            .positions
                            .into_iter()
                            .filter(|(px, pz)| {
                                !has_village_nearby(
                                    world_seed,
                                    (*px >> 4) as i32,
                                    (*pz >> 4) as i32,
                                ) && biome_gen.is_valid_structure_biome(
                                    *px as i32,
                                    *pz as i32,
                                    StructureKind::PillagerOutpost,
                                )
                            })
                            .collect();
                        let valid_count = valid_positions.len() as u32;
                        if valid_count >= *min_count {
                            let points: Vec<crate::features::geometry::Point> = valid_positions
                                .iter()
                                .map(|&(x, z)| {
                                    crate::features::geometry::Point::new(x as f64, z as f64)
                                })
                                .collect();
                            let (mec_radius, center) = if let Some(circle) =
                                crate::features::geometry::minimum_enclosing_circle(&points)
                            {
                                (
                                    circle.radius,
                                    (
                                        circle.center.x.round() as i64,
                                        circle.center.z.round() as i64,
                                    ),
                                )
                            } else {
                                (0.0, (valid_positions[0].0, valid_positions[0].1))
                            };

                            if mec_radius <= *max_afk_radius {
                                let base_raw =
                                    ScoringModule::exponential_score(*base_exponent, valid_count);
                                let base_score = base_raw * weight;
                                let min_y = self.version.min_y();
                                let baseline_y = 72i32;
                                let mut total_y_bonus = 0.0f64;
                                let mut outpost_ys = Vec::new();

                                for (i, (px, pz)) in valid_positions.iter().enumerate() {
                                    let real_y = biome_gen
                                        .get_surface_height(*px as i32, *pz as i32)
                                        .clamp(min_y, self.version.max_y());
                                    outpost_ys.push(real_y);

                                    if *prefer_low_y {
                                        let dy = (baseline_y - real_y).max(0) as f64;
                                        let outpost_bonus = *y_weight * dy;
                                        total_y_bonus += outpost_bonus;
                                    }

                                    all_structures.push(StructureDto {
                                        kind: format!("pillager_outpost_{}", i + 1),
                                        x: *px,
                                        z: *pz,
                                        y: Some(real_y),
                                        count: Some(valid_count),
                                        details: Some(format!(
                                            "Outpost {} (Y={}, AFK甜點: {}, {}, 半徑: {:.1}m)",
                                            i + 1,
                                            real_y,
                                            center.0,
                                            center.1,
                                            mec_radius
                                        )),
                                    });
                                }

                                let final_score = base_score + total_y_bonus;
                                total_score += final_score;
                                if best_afk_center.is_none() {
                                    let avg_y = if !outpost_ys.is_empty() {
                                        outpost_ys.iter().sum::<i32>() / outpost_ys.len() as i32
                                    } else {
                                        72
                                    };
                                    best_afk_center = Some((center.0, avg_y as i64, center.1));
                                }

                                let height_info = if *prefer_low_y {
                                    let avg_y = if !outpost_ys.is_empty() {
                                        outpost_ys.iter().sum::<i32>() as f64
                                            / outpost_ys.len() as f64
                                    } else {
                                        72.0
                                    };
                                    format!(", 平均Y={:.1}, Y軸加成=+{:.1}", avg_y, total_y_bonus)
                                } else {
                                    String::new()
                                };

                                all_module_results.push(ModuleResult {
                                    module_type: "PillagerOutpost".into(),
                                    raw_value: valid_count as f64,
                                    weighted_score: final_score,
                                    details: format!("{}-connected outposts (AFK甜點: {}, {}, 半徑: {:.1}m, 基礎={:.1}{}, 總得分={:.1})",
                                        valid_count, center.0, center.1, mec_radius, base_score, height_info, final_score),
                                });
                            }
                        }
                    }
                }
                ScoringModule::MultiSpawner { .. } => {
                    // Disabled in production scoring: legacy LCG dungeon placement does not match
                    // MC 1.18–1.21 (Xoroshiro128++ decorator RNG and cave checks).
                }
                ScoringModule::FortressCrossroads {
                    weight,
                    base_exponent,
                    min_crossroads,
                    biome_bonus,
                    required_biome,
                } => {
                    let nether_gen = crate::features::biome::BiomeGenerator::new_with_version(
                        world_seed,
                        crate::features::biome::Dimension::Nether,
                        self.version,
                    );
                    let real_fortresses =
                        nether_gen.find_nether_fortresses_in_bounds(-1024, 1024, -1024, 1024);
                    let mut fortress_gen = HeuristicFortressApproximator::new();
                    let mut best: Option<(
                        i32,
                        i32,
                        u32,
                        crate::features::biome::BiomeID,
                        f64,
                        f64,
                    )> = None;

                    for (fx, fz) in real_fortresses {
                        let biome = nether_gen.get_biome_at(fx, 64, fz);
                        if let Some(req) = required_biome.as_deref() {
                            let req_id = match req.trim().to_ascii_lowercase().as_str() {
                                "soul_sand_valley" | "soulsandvalley" => {
                                    Some(crate::features::biome::BiomeID::SoulSandValley)
                                }
                                "warped_forest" | "warpedforest" => {
                                    Some(crate::features::biome::BiomeID::WarpedForest)
                                }
                                "nether_wastes" | "netherwastes" => {
                                    Some(crate::features::biome::BiomeID::NetherWastes)
                                }
                                "crimson_forest" | "crimsonforest" => {
                                    Some(crate::features::biome::BiomeID::CrimsonForest)
                                }
                                "basalt_deltas" | "basaltdeltas" => {
                                    Some(crate::features::biome::BiomeID::BasaltDeltas)
                                }
                                _ => None,
                            };
                            if let Some(expected) = req_id {
                                if biome != expected {
                                    continue;
                                }
                            }
                        }

                        fortress_gen.evaluate(fx >> 4, fz >> 4, seed48);
                        let cr = fortress_gen.crossroads_count;
                        if cr >= *min_crossroads {
                            let mult = biome_bonus.multiplier_for(biome);
                            let raw = ScoringModule::exponential_score(*base_exponent, cr);
                            let weighted = raw * weight * mult;
                            if best.is_none_or(|(_, _, _, _, _, prev_w)| weighted > prev_w) {
                                best = Some((fx, fz, cr, biome, mult, weighted));
                            }
                        }
                    }

                    if let Some((fx, fz, cr, biome, mult, weighted)) = best {
                        total_score += weighted;
                        all_structures.push(StructureDto {
                            kind: "nether_fortress".into(),
                            x: fx as i64,
                            z: fz as i64,
                            y: Some(64),
                            count: Some(cr),
                            details: Some(format!("{} crossroads ({:?})", cr, biome)),
                        });
                        all_module_results.push(ModuleResult {
                            module_type: "FortressCrossroads".into(),
                            raw_value: cr as f64,
                            weighted_score: weighted,
                            details: format!(
                                "{} crossroads at ({}, {}) [{:?}, {:.1}x] (score={:.1})",
                                cr, fx, fz, biome, mult, weighted
                            ),
                        });
                    }
                }
                ScoringModule::BlazeSpawner {
                    weight,
                    base_exponent,
                    min_count,
                } => {
                    let nether_gen = crate::features::biome::BiomeGenerator::new_with_version(
                        world_seed,
                        crate::features::biome::Dimension::Nether,
                        self.version,
                    );
                    let real_fortresses =
                        nether_gen.find_nether_fortresses_in_bounds(-1024, 1024, -1024, 1024);
                    let mut fortress_gen = HeuristicFortressApproximator::new();
                    let mut best: Option<(i32, i32, u32, f64, String)> = None;

                    for (fx, fz) in real_fortresses {
                        fortress_gen.evaluate(fx >> 4, fz >> 4, seed48);
                        let spawners = fortress_gen.blaze_spawners_count;
                        if spawners >= *min_count {
                            let raw = ScoringModule::exponential_score(*base_exponent, spawners);
                            let duals = fortress_gen.find_dual_blaze_spawners(32.0);
                            let dual_bonus = if !duals.is_empty() { 1.5 } else { 1.0 };
                            let weighted = raw * weight * dual_bonus;
                            if best
                                .as_ref()
                                .is_none_or(|(_, _, _, prev_w, _)| weighted > *prev_w)
                            {
                                let dual_text = if let Some((_, _, dist, afk)) = duals.first() {
                                    format!(
                                        " [雙刷怪籠距離={:.1}m, AFK點=({}, {}, {})]",
                                        dist, afk.0, afk.1, afk.2
                                    )
                                } else {
                                    String::new()
                                };
                                best = Some((fx, fz, spawners, weighted, dual_text));
                            }
                        }
                    }

                    if let Some((fx, fz, spawners, weighted, dual_text)) = best {
                        total_score += weighted;
                        all_module_results.push(ModuleResult {
                            module_type: "BlazeSpawner".into(),
                            raw_value: spawners as f64,
                            weighted_score: weighted,
                            details: format!(
                                "{}-blaze spawner fortress at ({}, {}){} (score={:.1})",
                                spawners, fx, fz, dual_text, weighted
                            ),
                        });
                    }
                }
                ScoringModule::SlimeProductivity {
                    weight,
                    base_exponent,
                    scan_radius,
                    window_size,
                } => {
                    let sr = (*scan_radius as usize).clamp(16, 48);
                    let ws = (*window_size as usize).clamp(4, 16);
                    let grid = SlimeGrid::new(
                        world_seed as i64,
                        -(sr as i32 / 2),
                        -(sr as i32 / 2),
                        sr,
                        sr,
                    );
                    let dmap = slime_density_map(&grid, ws, ws);
                    let peak = dmap.max_score();
                    if peak >= 8 {
                        let raw = ScoringModule::exponential_score(*base_exponent, peak);
                        let weighted = raw * weight;
                        total_score += weighted;
                        all_module_results.push(ModuleResult {
                            module_type: "SlimeProductivity".into(),
                            raw_value: peak as f64,
                            weighted_score: weighted,
                            details: format!(
                                "peak {} chunks in {}x{} window (score={:.1})",
                                peak, ws, ws, weighted
                            ),
                        });
                    }
                }
                ScoringModule::TwelveEyePortal { .. } => {
                    // Disabled in production scoring: portal eye estimation does not simulate
                    // stronghold jigsaw/piece layout or portal room RNG in MC 1.18–1.21.
                }
                ScoringModule::DistancePenalty { weight } => {
                    if !all_structures.is_empty() {
                        let avg_x: f64 = all_structures.iter().map(|s| s.x as f64).sum::<f64>()
                            / all_structures.len() as f64;
                        let avg_z: f64 = all_structures.iter().map(|s| s.z as f64).sum::<f64>()
                            / all_structures.len() as f64;
                        let spawn = estimate_world_spawn_fast(world_seed as i64, self.version);
                        let dist =
                            spawn_distance(avg_x.round() as i64, avg_z.round() as i64, spawn);
                        let penalty = dist * weight;
                        total_score -= penalty;
                        all_module_results.push(ModuleResult {
                            module_type: "DistancePenalty".into(),
                            raw_value: dist,
                            weighted_score: -penalty,
                            details: format!(
                                "dist_from_spawn={:.0} blocks (spawn={}, {}), penalty=-{:.1}",
                                dist, spawn.x, spawn.z, penalty
                            ),
                        });
                    }
                }
            }
        }

        if total_score > 0.0 && (!all_structures.is_empty() || !all_module_results.is_empty()) {
            let (focus_x, focus_y, focus_z) = best_afk_center.unwrap_or_else(|| {
                let x = all_structures.first().map(|s| s.x).unwrap_or(0);
                let z = all_structures.first().map(|s| s.z).unwrap_or(0);
                (x, 64, z)
            });
            let slime_heatmap = self.generate_slime_heatmap(world_seed as i64, focus_x, focus_z);

            let tier = if total_score >= 1200.0 {
                "S+"
            } else if total_score >= 800.0 {
                "S"
            } else if total_score >= 500.0 {
                "A"
            } else if total_score >= 250.0 {
                "B"
            } else {
                "C"
            };

            results.push(SeedInfoDto {
                seed: world_seed as i64,
                structures: all_structures,
                module_scores: all_module_results
                    .iter()
                    .map(|r| ModuleScoreDto {
                        module_type: r.module_type.clone(),
                        raw_value: r.raw_value,
                        weighted_score: r.weighted_score,
                        details: r.details.clone(),
                    })
                    .collect(),
                slime_heatmap,
                score: total_score,
                tier_grade: Some(tier.into()),
                afk_sweet_spot: Some((focus_x, focus_y, focus_z)),
                nether_coords: Some((focus_x / 8, focus_z / 8)),
                synergy_multiplier: Some(1.0),
            });
        }
    }

    /// Generates a 32x32 chunk Slime chunk bitmap centered at the given block coordinate.
    #[inline]
    pub fn generate_slime_heatmap(
        &self,
        world_seed: i64,
        center_x: i64,
        center_z: i64,
    ) -> Option<SlimeHeatmapDto> {
        crate::features::slime::generate_slime_heatmap(world_seed, center_x, center_z)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::scoring::{ScoringModule, SearchGoalProfile};
    use crate::features::version::GameVersion;

    #[test]
    fn test_modular_rejects_biome_mismatched_seed() {
        let goals = SearchGoalProfile {
            modules: vec![ScoringModule::WitchHut {
                weight: 100.0,
                base_exponent: 3.0,
                max_afk_radius: 128.0,
                min_count: 2,
                prefer_low_y: true,
                y_weight: 3.0,
            }],
        };
        let pipeline = CompoundPipeline::new(
            SearchProfile::Modular,
            None,
            goals.clone(),
            GameVersion::V1_21,
        );

        // Seed 875063645 as a direct 64-bit seed (upper=0) has 4 hut attempts geometrically, but in Plains biome!
        let mut res875_direct = Vec::new();
        pipeline.evaluate_modular_seed64(875063645, &mut res875_direct);
        assert!(res875_direct.is_empty(), "Direct seed 875063645 (upper=0) must be rejected because its biomes are Plains, not Swamp!");

        // Searching 48-bit base seed 875063645 must automatically expand into verified 64-bit seeds (like upper=340)
        let mut res_expanded = Vec::new();
        pipeline.evaluate_modular(875063645, &mut res_expanded);
        assert!(
            !res_expanded.is_empty(),
            "48-bit search must find valid 64-bit swamp seeds"
        );
        assert!(
            res_expanded.iter().any(|c| c.seed == 95701492956686685),
            "Must find 64-bit seed 95701492956686685"
        );

        // Seed 95701492956686685 is a verified 64-bit seed (upper=340) where all 4 are in Swamps!
        let mut res_real = Vec::new();
        pipeline.evaluate_modular(95701492956686685, &mut res_real);
        assert_eq!(
            res_real.len(),
            1,
            "Verified 64-bit seed must produce 1 candidate"
        );
        let cand = &res_real[0];
        assert_eq!(cand.structures.len(), 4, "Must have 4 witch huts");
        assert_eq!(
            cand.afk_sweet_spot,
            Some((-90, 61, 1462)),
            "AFK sweet spot must be true MEC center (-90, 61, 1462)"
        );
        assert_eq!(
            cand.nether_coords,
            Some((-11, 182)),
            "Nether coordinates must be (-11, 182)"
        );
    }

    #[test]
    fn test_user_profile_modular() {
        let goals = SearchGoalProfile {
            modules: vec![ScoringModule::WitchHut {
                weight: 100.0,
                base_exponent: 1.0,
                max_afk_radius: 128.0,
                min_count: 1,
                prefer_low_y: true,
                y_weight: 2.0,
            }],
        };
        let pipeline =
            CompoundPipeline::new(SearchProfile::Modular, None, goals, GameVersion::V1_21);
        let mut results = Vec::new();
        for s in 0..100 {
            pipeline.evaluate_modular(s, &mut results);
        }
        eprintln!(
            "User profile results count for 100 seeds: {}",
            results.len()
        );
        for r in &results {
            eprintln!("Seed {} score={}", r.seed, r.score);
        }
    }

    #[test]
    fn test_expand_48bit_to_64bit_biomes_and_quad_witch_hut() {
        let cluster = crate::features::structures::find_structure_cluster(
            875063645,
            StructureKind::WitchHut,
            GameVersion::V1_21,
            3,
            AFK_RADIUS,
        );
        assert_eq!(cluster.count, 4);

        let expanded = expand_48bit_to_64bit_biomes(
            875063645,
            &cluster.positions,
            StructureKind::WitchHut,
            GameVersion::V1_21,
            4,
            None,
        );
        assert!(
            expanded.contains(&95701492956686685),
            "expand_48bit_to_64bit_biomes must find verified seed 95701492956686685"
        );
        let expanded_par = expand_48bit_to_64bit_biomes_parallel(
            875063645,
            &cluster.positions,
            StructureKind::WitchHut,
            GameVersion::V1_21,
            4,
        );
        assert_eq!(
            expanded_par, expanded,
            "parallel expansion must match sequential expansion deterministically"
        );

        let pipeline = CompoundPipeline::new(
            SearchProfile::QuadWitchHut,
            Some(crate::features::bounds::CoordinateBounds {
                min_x: -500,
                max_x: 500,
                min_z: 1000,
                max_z: 2000,
            }),
            SearchGoalProfile::default(),
            GameVersion::V1_21,
        );
        let res = pipeline.evaluate_seed48(875063645);
        assert_eq!(res.len(), expanded.len());
        assert!(res.iter().any(|c| c.seed == 95701492956686685));
    }
}
