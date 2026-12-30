//! # Modular Scoring Engine
//!
//! Each feature evaluator is a `ScoringModule` with:
//! - A `weight: f64` controlling importance
//! - A `base_exponent: f64` controlling how steeply count-based scores scale
//! - Internal parameters specific to each module type

use serde::{Deserialize, Serialize};

fn default_base_exponent() -> f64 {
    2.0
}
fn default_afk_radius() -> f64 {
    128.0
}
fn default_min_count() -> u32 {
    1
}
fn default_y_weight() -> f64 {
    1.0
}
fn default_activation_range() -> f64 {
    16.0
}
fn default_min_crossroads() -> u32 {
    3
}
fn default_scan_radius() -> u32 {
    128
}
fn default_window_size() -> u32 {
    16
}
fn default_minimize() -> bool {
    true
}

/// Individual scoring module — one per feature.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", content = "params")]
pub enum ScoringModule {
    /// Pillager Outpost: 1-4 connected, exponential scoring.
    /// Score = weight * base^(count - 1) + optional Y-level bonus.
    PillagerOutpost {
        weight: f64,
        #[serde(default = "default_base_exponent")]
        base_exponent: f64, // e.g. 3.0 → 1x, 3x, 9x, 27x
        #[serde(default = "default_afk_radius")]
        max_afk_radius: f64,
        #[serde(default = "default_min_count")]
        min_count: u32,
        #[serde(default)]
        prefer_low_y: bool,
        #[serde(default = "default_y_weight")]
        y_weight: f64,
    },

    /// Witch Hut: 1-4 connected, exponential scoring.
    /// Also considers world-wide total count and Y-level optimization.
    WitchHut {
        weight: f64,
        #[serde(default = "default_base_exponent")]
        base_exponent: f64,
        #[serde(default = "default_afk_radius")]
        max_afk_radius: f64,
        #[serde(default = "default_min_count")]
        min_count: u32,
        /// If true, prioritize lower Y for the witch hut cluster
        #[serde(default)]
        prefer_low_y: bool,
        #[serde(default = "default_y_weight")]
        y_weight: f64,
    },

    /// Multi-spawner overlap (**deprecated / disabled in production scoring**).
    ///
    /// Legacy dungeon LCG placement does not match MC 1.18–1.21 (`Xoroshiro128++` + cave checks).
    /// Kept solely for JSON schema backward compatibility.
    MultiSpawner {
        weight: f64,
        #[serde(default = "default_base_exponent")]
        base_exponent: f64,
        /// Max activation range in blocks (default: 16)
        #[serde(default = "default_activation_range")]
        activation_range: f64,
        /// Filter specific mob types (empty = any)
        #[serde(default)]
        mob_filter: Vec<String>,
        /// Minimum number of spawners to consider
        #[serde(default = "default_min_count")]
        min_count: u32,
    },

    /// Nether Fortress crossroads within player mob-farm range.
    /// Biome bonus multiplied.
    FortressCrossroads {
        weight: f64,
        #[serde(default = "default_base_exponent")]
        base_exponent: f64,
        #[serde(default = "default_min_crossroads")]
        min_crossroads: u32,
        /// Biome multiplier config
        #[serde(default)]
        biome_bonus: super::structures::NetherBiomeBonus,
        /// If Some, only accept fortresses fully in this biome
        #[serde(default)]
        required_biome: Option<String>,
    },

    /// Multi blaze spawner within a fortress.
    BlazeSpawner {
        weight: f64,
        #[serde(default = "default_base_exponent")]
        base_exponent: f64,
        #[serde(default = "default_min_count")]
        min_count: u32,
    },

    /// Slime chunk productivity: max chunks in player range.
    SlimeProductivity {
        weight: f64,
        #[serde(default = "default_base_exponent")]
        base_exponent: f64,
        /// Scan radius in chunks around 0,0
        #[serde(default = "default_scan_radius")]
        scan_radius: u32,
        /// Window size (how many chunks player can drive at once)
        #[serde(default = "default_window_size")]
        window_size: u32,
    },

    /// Distance from world spawn penalty.
    DistancePenalty { weight: f64 },

    /// 12-eye stronghold portal bonus (**deprecated / disabled in production scoring**).
    ///
    /// Portal eye pre-activation does not simulate stronghold jigsaw/piece layout in MC 1.18–1.21.
    /// Kept solely for JSON schema backward compatibility.
    TwelveEyePortal { weight: f64 },
}

impl ScoringModule {
    /// Get the weight of this module.
    #[must_use]
    pub fn weight(&self) -> f64 {
        match self {
            Self::PillagerOutpost { weight, .. }
            | Self::WitchHut { weight, .. }
            | Self::MultiSpawner { weight, .. }
            | Self::FortressCrossroads { weight, .. }
            | Self::BlazeSpawner { weight, .. }
            | Self::SlimeProductivity { weight, .. }
            | Self::DistancePenalty { weight, .. }
            | Self::TwelveEyePortal { weight, .. } => *weight,
        }
    }

    /// Compute the exponential score for a count-based module.
    #[inline(always)]
    #[must_use]
    pub fn exponential_score(base: f64, count: u32) -> f64 {
        if count == 0 {
            0.0
        } else {
            base.powi(count as i32 - 1)
        }
    }
}

/// Aggregated evaluation result for a single seed.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SeedEvaluation {
    pub module_scores: Vec<ModuleResult>,
    pub total_score: f64,
}

/// Result of evaluating one module on one seed.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleResult {
    pub module_type: String,
    pub raw_value: f64,
    pub weighted_score: f64,
    pub details: String,
}

/// The user's complete search goal profile — a list of scoring modules.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SearchGoalProfile {
    pub modules: Vec<ScoringModule>,
}

impl SearchGoalProfile {
    /// Create a speedrun preset.
    #[must_use]
    pub fn speedrun_preset() -> Self {
        Self {
            modules: vec![
                ScoringModule::DistancePenalty { weight: 2.0 },
                ScoringModule::FortressCrossroads {
                    weight: 30.0,
                    base_exponent: 1.5,
                    min_crossroads: 3,
                    biome_bonus: Default::default(),
                    required_biome: None,
                }, // 6 CR -> 30 * (1.5^5) = 227
                ScoringModule::BlazeSpawner {
                    weight: 50.0,
                    base_exponent: 2.0,
                    min_count: 2,
                }, // 3 spawners -> 50 * 2^2 = 200
            ],
        }
    }

    pub fn redstone_preset() -> Self {
        Self {
            modules: vec![
                ScoringModule::WitchHut {
                    weight: 15.0,
                    base_exponent: 2.0,
                    max_afk_radius: 128.0,
                    min_count: 1,
                    prefer_low_y: true,
                    y_weight: 1.5,
                }, // 4 -> 15 * 2^3 = 120
                ScoringModule::SlimeProductivity {
                    weight: 15.0,
                    base_exponent: 1.1,
                    scan_radius: 128,
                    window_size: 16,
                }, // ~20 chunks -> 15 * 1.1^19 = 91
                ScoringModule::PillagerOutpost {
                    weight: 20.0,
                    base_exponent: 2.0,
                    max_afk_radius: 128.0,
                    min_count: 1,
                    prefer_low_y: false,
                    y_weight: 1.0,
                }, // 4 -> 20 * 2^3 = 160
                ScoringModule::FortressCrossroads {
                    weight: 15.0,
                    base_exponent: 1.5,
                    min_crossroads: 4,
                    biome_bonus: super::structures::NetherBiomeBonus {
                        soul_sand_valley: 1.5,
                        warped_forest: 3.0,
                        ..Default::default()
                    },
                    required_biome: Some("soul_sand_valley".into()),
                }, // 5 -> 15 * 1.5^4 = 75 * 1.5 SSV = 112
                ScoringModule::DistancePenalty { weight: 0.5 },
            ],
        }
    }

    /// Create a slime factory specialist preset.
    #[must_use]
    pub fn slime_preset() -> Self {
        Self {
            modules: vec![
                ScoringModule::SlimeProductivity {
                    weight: 25.0,
                    base_exponent: 1.15,
                    scan_radius: 128,
                    window_size: 16,
                },
                ScoringModule::DistancePenalty { weight: 0.8 },
                ScoringModule::WitchHut {
                    weight: 10.0,
                    base_exponent: 2.0,
                    max_afk_radius: 128.0,
                    min_count: 1,
                    prefer_low_y: false,
                    y_weight: 1.0,
                },
            ],
        }
    }

    /// Create a nether fortress specialist preset.
    #[must_use]
    pub fn fortress_preset() -> Self {
        Self {
            modules: vec![
                ScoringModule::FortressCrossroads {
                    weight: 35.0,
                    base_exponent: 1.8,
                    min_crossroads: 4,
                    biome_bonus: super::structures::NetherBiomeBonus {
                        soul_sand_valley: 2.0,
                        warped_forest: 2.5,
                        ..Default::default()
                    },
                    required_biome: None,
                },
                ScoringModule::BlazeSpawner {
                    weight: 40.0,
                    base_exponent: 2.0,
                    min_count: 2,
                },
            ],
        }
    }

    /// Evaluate aggregate score given partial results.
    pub fn aggregate(&self, module_results: Vec<ModuleResult>) -> SeedEvaluation {
        let total: f64 = module_results.iter().map(|r| r.weighted_score).sum();
        SeedEvaluation {
            module_scores: module_results,
            total_score: total,
        }
    }
}

/// Scored seed with full evaluation details.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoredSeed {
    pub seed: i64,
    pub evaluation: SeedEvaluation,
}

impl ScoredSeed {
    #[must_use]
    pub fn score(&self) -> f64 {
        self.evaluation.total_score
    }
}

impl PartialEq for ScoredSeed {
    fn eq(&self, other: &Self) -> bool {
        self.seed == other.seed
    }
}

impl Eq for ScoredSeed {}

impl PartialOrd for ScoredSeed {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ScoredSeed {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.evaluation
            .total_score
            .partial_cmp(&other.evaluation.total_score)
            .unwrap_or(std::cmp::Ordering::Equal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exponential_score_zero_count() {
        assert_eq!(ScoringModule::exponential_score(3.0, 0), 0.0);
    }

    #[test]
    fn exponential_score_one_count() {
        assert_eq!(ScoringModule::exponential_score(3.0, 1), 1.0);
    }

    #[test]
    fn exponential_score_four_count() {
        let score = ScoringModule::exponential_score(3.0, 4);
        assert!((score - 27.0).abs() < 1e-10);
    }

    #[test]
    fn speedrun_preset_has_modules() {
        let p = SearchGoalProfile::speedrun_preset();
        assert!(!p.modules.is_empty());
    }

    #[test]
    fn redstone_preset_has_modules() {
        let p = SearchGoalProfile::redstone_preset();
        assert!(p.modules.len() >= 4);
    }

    #[test]
    fn aggregate_sums_correctly() {
        let profile = SearchGoalProfile::default();
        let results = vec![
            ModuleResult {
                module_type: "test".into(),
                raw_value: 10.0,
                weighted_score: 5.0,
                details: String::new(),
            },
            ModuleResult {
                module_type: "test2".into(),
                raw_value: 20.0,
                weighted_score: 15.0,
                details: String::new(),
            },
        ];
        let eval = profile.aggregate(results);
        assert!((eval.total_score - 20.0).abs() < 1e-10);
    }

    #[test]
    fn test_json_deserialization_defaults() {
        let json_str = r#"{"type":"PillagerOutpost","params":{"weight":12.5}}"#;
        let module: ScoringModule =
            serde_json::from_str(json_str).expect("Failed to deserialize with defaults");
        if let ScoringModule::PillagerOutpost {
            weight,
            base_exponent,
            max_afk_radius,
            min_count,
            prefer_low_y,
            y_weight,
        } = module
        {
            assert_eq!(weight, 12.5);
            assert_eq!(base_exponent, 2.0);
            assert_eq!(max_afk_radius, 128.0);
            assert_eq!(min_count, 1);
            assert_eq!(prefer_low_y, false);
            assert_eq!(y_weight, 1.0);
        } else {
            panic!("Expected PillagerOutpost variant");
        }
    }
}
