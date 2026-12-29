use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum GameVersion {
    #[serde(rename = "1.12.2")]
    V1_12_2,
    #[serde(rename = "1.16.5")]
    V1_16_5,
    #[serde(rename = "1.18.2")]
    V1_18_2,
    #[serde(rename = "1.20.4")]
    V1_20_4,
    #[default]
    #[serde(rename = "1.21")]
    V1_21,
}

impl GameVersion {
    pub fn is_64bit_biome(&self) -> bool {
        matches!(self, Self::V1_18_2 | Self::V1_20_4 | Self::V1_21)
    }

    /// Whether this game version supports deep world (-64 to 320)
    pub fn supports_deep_world(&self) -> bool {
        matches!(self, Self::V1_18_2 | Self::V1_20_4 | Self::V1_21)
    }

    /// The lowest world coordinate for this version (Bedrock bottom)
    pub fn min_y(&self) -> i32 {
        if self.supports_deep_world() {
            -64
        } else {
            0
        }
    }

    /// The highest building height for this version
    pub fn max_y(&self) -> i32 {
        if self.supports_deep_world() {
            320
        } else {
            256
        }
    }

    /// Overworld standard sea level (Y=64 in 1.12-1.17, Y=63/64 in 1.18+)
    pub fn sea_level(&self) -> i32 {
        64
    }

    /// Minimum bedrock floor level (for maximum spawning efficiency calculation)
    pub fn bedrock_y(&self) -> i32 {
        if self.supports_deep_world() {
            -64
        } else {
            0
        }
    }

    pub fn get_structure_spacing(
        &self,
        structure: crate::features::structures::StructureKind,
    ) -> Option<(u32, u32)> {
        crate::features::structures::get_structure_config(structure, *self)
            .map(|c| (c.spacing, c.separation))
    }

    pub fn get_structure_salt(
        &self,
        structure: crate::features::structures::StructureKind,
    ) -> Option<u64> {
        crate::features::structures::get_structure_config(structure, *self).map(|c| c.salt)
    }

    pub fn to_cubiomes_version(&self) -> i32 {
        match self {
            Self::V1_12_2 => 15, // MC_1_12_2
            Self::V1_16_5 => 20, // MC_1_16_5
            Self::V1_18_2 => 22, // MC_1_18_2
            Self::V1_20_4 => 25, // MC_1_20_6
            Self::V1_21 => 28,   // MC_1_21
        }
    }
}
