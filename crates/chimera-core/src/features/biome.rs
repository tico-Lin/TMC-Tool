//! # Biome Evaluation
//!
//! C-FFI wrapper around `cubiomes` as the single source of truth (SSOT) for
//! biome generation, surface height approximation, world spawn, and structure
//! viability checks across all supported Minecraft Java Edition versions.

#[cfg(not(feature = "cubiomes-native"))]
compile_error!("chimera-core requires the `cubiomes-native` feature as the single source of truth for biome and structure generation.");

use std::os::raw::c_int;

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BiomeID {
    Ocean = 0,
    Plains = 1,
    Desert = 2,
    Mountains = 3,
    Forest = 4,
    Taiga = 5,
    Swamp = 6,
    River = 7,
    NetherWastes = 8,
    TheEnd = 9,
    FrozenOcean = 10,
    FrozenRiver = 11,
    SnowyTundra = 12,
    MushroomFields = 14,
    Beach = 16,
    Jungle = 21,
    SparseJungle = 23,
    DeepOcean = 24,
    StoneShore = 25,
    SnowyBeach = 26,
    BirchForest = 27,
    DarkForest = 29,
    SnowyTaiga = 30,
    OldGrowthPineTaiga = 32,
    WoodedMountains = 34,
    Savanna = 35,
    SavannaPlateau = 36,
    Badlands = 37,
    WoodedBadlands = 38,
    BadlandsPlateau = 39,
    WarmOcean = 44,
    LukewarmOcean = 45,
    ColdOcean = 46,
    DeepLukewarmOcean = 48,
    DeepColdOcean = 49,
    DeepFrozenOcean = 50,
    SunflowerPlains = 129,
    FlowerForest = 132,
    IceSpikes = 140,
    OldGrowthBirchForest = 155,
    OldGrowthSpruceTaiga = 160,
    WindsweptSavanna = 163,
    ErodedBadlands = 165,
    BambooJungle = 168,
    SoulSandValley = 170,
    CrimsonForest = 171,
    WarpedForest = 172,
    BasaltDeltas = 173,
    DripstoneCaves = 174,
    LushCaves = 175,
    Meadow = 177,
    Grove = 178,
    SnowySlopes = 179,
    JaggedPeaks = 180,
    FrozenPeaks = 181,
    StonyPeaks = 182,
    DeepDark = 183,
    MangroveSwamp = 184,
    CherryGrove = 185,
    PaleGarden = 186,
    Unknown = 255,
}

impl BiomeID {
    /// Determines whether this biome is a valid spawn biome in Minecraft Java Edition.
    /// Vanilla spawn search checks for biomes that naturally generate grass blocks.
    #[must_use]
    pub fn is_valid_spawn(self) -> bool {
        matches!(
            self,
            Self::Plains
                | Self::Forest
                | Self::Taiga
                | Self::BirchForest
                | Self::DarkForest
                | Self::Jungle
                | Self::SparseJungle
                | Self::SunflowerPlains
                | Self::FlowerForest
                | Self::Meadow
                | Self::CherryGrove
                | Self::OldGrowthPineTaiga
                | Self::OldGrowthBirchForest
                | Self::OldGrowthSpruceTaiga
                | Self::Savanna
        )
    }
}

impl From<c_int> for BiomeID {
    fn from(val: c_int) -> Self {
        match val {
            0 => Self::Ocean,
            1 => Self::Plains,
            2 => Self::Desert,
            3 => Self::Mountains,
            4 => Self::Forest,
            5 => Self::Taiga,
            6 => Self::Swamp,
            7 => Self::River,
            8 => Self::NetherWastes,
            9 => Self::TheEnd,
            10 => Self::FrozenOcean,
            11 => Self::FrozenRiver,
            12 => Self::SnowyTundra,
            14 => Self::MushroomFields,
            16 => Self::Beach,
            21 => Self::Jungle,
            23 => Self::SparseJungle,
            24 => Self::DeepOcean,
            25 => Self::StoneShore,
            26 => Self::SnowyBeach,
            27 => Self::BirchForest,
            29 => Self::DarkForest,
            30 => Self::SnowyTaiga,
            32 => Self::OldGrowthPineTaiga,
            34 => Self::WoodedMountains,
            35 => Self::Savanna,
            36 => Self::SavannaPlateau,
            37 => Self::Badlands,
            38 => Self::WoodedBadlands,
            39 => Self::BadlandsPlateau,
            44 => Self::WarmOcean,
            45 => Self::LukewarmOcean,
            46 => Self::ColdOcean,
            48 => Self::DeepLukewarmOcean,
            49 => Self::DeepColdOcean,
            50 => Self::DeepFrozenOcean,
            129 => Self::SunflowerPlains,
            132 => Self::FlowerForest,
            140 => Self::IceSpikes,
            155 => Self::OldGrowthBirchForest,
            160 => Self::OldGrowthSpruceTaiga,
            163 => Self::WindsweptSavanna,
            165 => Self::ErodedBadlands,
            168 => Self::BambooJungle,
            170 => Self::SoulSandValley,
            171 => Self::CrimsonForest,
            172 => Self::WarpedForest,
            173 => Self::BasaltDeltas,
            174 => Self::DripstoneCaves,
            175 => Self::LushCaves,
            177 => Self::Meadow,
            178 => Self::Grove,
            179 => Self::SnowySlopes,
            180 => Self::JaggedPeaks,
            181 => Self::FrozenPeaks,
            182 => Self::StonyPeaks,
            183 => Self::DeepDark,
            184 => Self::MangroveSwamp,
            185 => Self::CherryGrove,
            186 => Self::PaleGarden,
            _ => Self::Unknown,
        }
    }
}

/// Biome generator backed strictly by `cubiomes`.
pub struct BiomeGenerator {
    pub seed: u64,
    pub dimension: Dimension,
    pub version: crate::features::version::GameVersion,
    native: native::NativeCubiomesGenerator,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dimension {
    Overworld,
    Nether,
    End,
}

impl BiomeGenerator {
    #[must_use]
    pub fn new(seed: u64, dimension: Dimension) -> Self {
        Self::new_with_version(
            seed,
            dimension,
            crate::features::version::GameVersion::default(),
        )
    }

    #[must_use]
    pub fn new_with_version(
        seed: u64,
        dimension: Dimension,
        version: crate::features::version::GameVersion,
    ) -> Self {
        Self {
            seed,
            dimension,
            version,
            native: native::NativeCubiomesGenerator::new(
                seed,
                dimension,
                version.to_cubiomes_version(),
            ),
        }
    }

    /// Re-seeds the biome generator for another seed without reallocating underlying tables.
    pub fn set_seed(&mut self, seed: u64) {
        self.seed = seed;
        self.native.set_seed(seed, self.dimension);
    }

    /// Retrieves the biome at the given block coordinates via `cubiomes`.
    #[must_use]
    pub fn get_biome_at(&self, x: i32, y: i32, z: i32) -> BiomeID {
        self.native.get_biome_at(x, y, z)
    }

    /// Evaluates the approximate terrain surface height at `(x, z)` via `cubiomes::mapApproxHeight`.
    #[must_use]
    pub fn get_surface_height(&self, x: i32, z: i32) -> i32 {
        self.native.get_surface_height(x, z)
    }

    /// Retrieves the world spawn coordinates `(x, z)` via `cubiomes::getSpawn`.
    /// Returns `None` for non-Overworld dimensions.
    #[must_use]
    pub fn get_world_spawn(&self) -> Option<(i32, i32)> {
        if self.dimension != Dimension::Overworld {
            return None;
        }
        self.native.get_world_spawn()
    }

    /// Estimates the world spawn coordinates `(x, z)` via `cubiomes::estimateSpawn`.
    /// Returns `None` for non-Overworld dimensions.
    #[must_use]
    pub fn estimate_world_spawn(&self) -> Option<(i32, i32)> {
        if self.dimension != Dimension::Overworld {
            return None;
        }
        self.native.estimate_world_spawn()
    }

    /// Samples average approximate surface height over a circular region centered at `(center_x, center_z)`.
    #[must_use]
    pub fn sample_area_avg_height(
        &self,
        center_x: i32,
        center_z: i32,
        radius: i32,
        step: i32,
    ) -> f64 {
        let step = step.max(4);
        let radius = radius.max(0);
        let r_sq = (radius as i64) * (radius as i64);
        let mut sum = 0i64;
        let mut count = 0u64;

        let mut dx = -radius;
        while dx <= radius {
            let mut dz = -radius;
            while dz <= radius {
                if (dx as i64) * (dx as i64) + (dz as i64) * (dz as i64) <= r_sq {
                    sum += self.get_surface_height(center_x + dx, center_z + dz) as i64;
                    count += 1;
                }
                dz += step;
            }
            dx += step;
        }

        if count == 0 {
            self.get_surface_height(center_x, center_z) as f64
        } else {
            sum as f64 / count as f64
        }
    }

    /// Samples circular coverage fractions `(soul_sand_valley_ratio, warped_forest_ratio)`
    /// in `[0.0, 1.0]` around `(center_x, center_z)` at `y = 64` for a Nether generator.
    /// Returns `(0.0, 0.0)` for non-Nether dimensions.
    #[must_use]
    pub fn sample_nether_ssv_coverage(
        &self,
        center_x: i32,
        center_z: i32,
        radius: i32,
        step: i32,
    ) -> (f64, f64) {
        if self.dimension != Dimension::Nether {
            return (0.0, 0.0);
        }
        let step = step.max(4);
        let radius = radius.max(0);
        let r_sq = (radius as i64) * (radius as i64);
        let mut total = 0u64;
        let mut ssv_hits = 0u64;
        let mut warped_hits = 0u64;

        let mut dx = -radius;
        while dx <= radius {
            let mut dz = -radius;
            while dz <= radius {
                if (dx as i64) * (dx as i64) + (dz as i64) * (dz as i64) <= r_sq {
                    match self.get_biome_at(center_x + dx, 64, center_z + dz) {
                        BiomeID::SoulSandValley => ssv_hits += 1,
                        BiomeID::WarpedForest => warped_hits += 1,
                        _ => {}
                    }
                    total += 1;
                }
                dz += step;
            }
            dx += step;
        }

        if total == 0 {
            match self.get_biome_at(center_x, 64, center_z) {
                BiomeID::SoulSandValley => (1.0, 0.0),
                BiomeID::WarpedForest => (0.0, 1.0),
                _ => (0.0, 0.0),
            }
        } else {
            (
                ssv_hits as f64 / total as f64,
                warped_hits as f64 / total as f64,
            )
        }
    }

    /// Finds viable Nether Fortresses within `[min_x..=max_x, min_z..=max_z]` via `cubiomes`.
    /// Returns an empty vector if this generator is not initialized for `Dimension::Nether`.
    #[must_use]
    pub fn find_nether_fortresses_in_bounds(
        &self,
        min_x: i32,
        max_x: i32,
        min_z: i32,
        max_z: i32,
    ) -> Vec<(i32, i32)> {
        if self.dimension != Dimension::Nether {
            return Vec::new();
        }
        self.native.find_structures_in_bounds(
            self.version.to_cubiomes_version(),
            self.seed,
            min_x,
            max_x,
            min_z,
            max_z,
            &[18], // Fortress
        )
    }

    /// Verifies if a given structure at a specific coordinate is viable in `cubiomes`.
    #[must_use]
    pub fn is_valid_structure_biome(
        &self,
        x: i32,
        z: i32,
        structure: super::structures::StructureKind,
    ) -> bool {
        let struct_type = match structure {
            super::structures::StructureKind::WitchHut => 3, // Swamp_Hut
            super::structures::StructureKind::OceanMonument => 8, // Monument
            super::structures::StructureKind::PillagerOutpost => 10, // Outpost
            super::structures::StructureKind::Mansion => 9,  // Mansion
            super::structures::StructureKind::DesertTemple => 1, // Desert_Pyramid
            super::structures::StructureKind::JungleTemple => 2, // Jungle_Temple
            super::structures::StructureKind::AncientCity => 13, // Ancient_City
            super::structures::StructureKind::NetherFortress => 18, // Fortress
            _ => return true,
        };
        self.native.is_viable_structure_pos(struct_type, x, z)
    }

    #[must_use]
    pub(crate) fn native_ptr(&self) -> *const native::Generator {
        self.native.as_ptr()
    }
}

pub mod native {
    use super::{BiomeID, Dimension};

    /// Opaque handle to `CubiomesContext` in `c/cubiomes/cubiomes_bridge.c`.
    #[repr(C)]
    pub struct Generator {
        _private: [u8; 0],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct BridgeStructurePos {
        struct_type: i32,
        x: i32,
        y: i32,
        z: i32,
    }

    extern "C" {
        fn cubiomes_create_generator(mc_version: i32, dim: i32, seed: u64) -> *mut Generator;
        fn cubiomes_set_seed(g: *mut Generator, dim: i32, seed: u64);
        fn cubiomes_get_biome_at(g: *const Generator, scale: i32, x: i32, y: i32, z: i32) -> i32;
        fn cubiomes_is_viable_structure_pos(
            struct_type: i32,
            g: *mut Generator,
            block_x: i32,
            block_z: i32,
        ) -> i32;
        fn cubiomes_get_world_spawn(g: *const Generator, out_x: *mut i32, out_z: *mut i32) -> i32;
        fn cubiomes_estimate_spawn(g: *const Generator, out_x: *mut i32, out_z: *mut i32) -> i32;
        fn cubiomes_get_approx_height(g: *const Generator, block_x: i32, block_z: i32) -> i32;
        fn cubiomes_find_structures_in_bounds(
            g: *mut Generator,
            mc_version: i32,
            seed: u64,
            min_x: i32,
            max_x: i32,
            min_z: i32,
            max_z: i32,
            struct_types: *const i32,
            num_types: i32,
            out: *mut BridgeStructurePos,
            max_out: i32,
        ) -> i32;
        fn cubiomes_destroy_generator(g: *mut Generator);
    }

    pub struct NativeCubiomesGenerator {
        generator_ptr: *mut Generator,
    }

    unsafe impl Send for NativeCubiomesGenerator {}
    unsafe impl Sync for NativeCubiomesGenerator {}

    impl NativeCubiomesGenerator {
        pub fn new(seed: u64, dim: Dimension, version_int: i32) -> Self {
            let dim_int = match dim {
                Dimension::Overworld => 0,
                Dimension::Nether => -1,
                Dimension::End => 1,
            };
            unsafe {
                let ptr = cubiomes_create_generator(version_int, dim_int, seed);
                assert!(!ptr.is_null(), "Failed to allocate CubiomesContext");
                Self { generator_ptr: ptr }
            }
        }

        pub fn set_seed(&mut self, seed: u64, dim: Dimension) {
            let dim_int = match dim {
                Dimension::Overworld => 0,
                Dimension::Nether => -1,
                Dimension::End => 1,
            };
            unsafe {
                cubiomes_set_seed(self.generator_ptr, dim_int, seed);
            }
        }

        pub fn get_biome_at(&self, block_x: i32, block_y: i32, block_z: i32) -> BiomeID {
            unsafe {
                let id = cubiomes_get_biome_at(self.generator_ptr, 1, block_x, block_y, block_z);
                BiomeID::from(id)
            }
        }

        pub fn is_viable_structure_pos(
            &self,
            struct_type: i32,
            block_x: i32,
            block_z: i32,
        ) -> bool {
            unsafe {
                cubiomes_is_viable_structure_pos(struct_type, self.generator_ptr, block_x, block_z)
                    != 0
            }
        }

        pub fn get_world_spawn(&self) -> Option<(i32, i32)> {
            let mut sx = 0i32;
            let mut sz = 0i32;
            let ret = unsafe { cubiomes_get_world_spawn(self.generator_ptr, &mut sx, &mut sz) };
            if ret == 0 {
                Some((sx, sz))
            } else {
                None
            }
        }

        pub fn estimate_world_spawn(&self) -> Option<(i32, i32)> {
            let mut sx = 0i32;
            let mut sz = 0i32;
            let ret = unsafe { cubiomes_estimate_spawn(self.generator_ptr, &mut sx, &mut sz) };
            if ret == 0 {
                Some((sx, sz))
            } else {
                None
            }
        }

        pub fn get_surface_height(&self, x: i32, z: i32) -> i32 {
            unsafe { cubiomes_get_approx_height(self.generator_ptr, x, z) }
        }

        pub fn find_structures_in_bounds(
            &self,
            mc_version: i32,
            seed: u64,
            min_x: i32,
            max_x: i32,
            min_z: i32,
            max_z: i32,
            struct_types: &[i32],
        ) -> Vec<(i32, i32)> {
            if struct_types.is_empty() {
                return Vec::new();
            }
            const MAX_RESULTS: usize = 256;
            let mut buf = [BridgeStructurePos {
                struct_type: 0,
                x: 0,
                y: 0,
                z: 0,
            }; MAX_RESULTS];
            let count = unsafe {
                cubiomes_find_structures_in_bounds(
                    self.generator_ptr,
                    mc_version,
                    seed,
                    min_x,
                    max_x,
                    min_z,
                    max_z,
                    struct_types.as_ptr(),
                    struct_types.len() as i32,
                    buf.as_mut_ptr(),
                    MAX_RESULTS as i32,
                )
            };
            let valid_n = (count.max(0) as usize).min(MAX_RESULTS);
            buf[..valid_n].iter().map(|p| (p.x, p.z)).collect()
        }

        pub(crate) fn as_ptr(&self) -> *const Generator {
            self.generator_ptr
        }
    }

    impl Drop for NativeCubiomesGenerator {
        fn drop(&mut self) {
            unsafe {
                if !self.generator_ptr.is_null() {
                    cubiomes_destroy_generator(self.generator_ptr);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_biome_generator_overworld_and_nether() {
        let gen_ow = BiomeGenerator::new(1234567, Dimension::Overworld);
        let b_ow = gen_ow.get_biome_at(0, 64, 0);
        assert_ne!(b_ow, BiomeID::Unknown);

        let height = gen_ow.get_surface_height(0, 0);
        assert!(
            (-64..=320).contains(&height),
            "1.21 world height must be within [-64, 320], got {}",
            height
        );

        let gen_nether = BiomeGenerator::new(1234567, Dimension::Nether);
        let b_nether = gen_nether.get_biome_at(0, 64, 0);
        assert!(matches!(
            b_nether,
            BiomeID::NetherWastes
                | BiomeID::SoulSandValley
                | BiomeID::BasaltDeltas
                | BiomeID::CrimsonForest
                | BiomeID::WarpedForest
        ));
    }

    #[test]
    fn test_biome_id_matches_cubiomes_header() {
        assert_eq!(BiomeID::from(177), BiomeID::Meadow);
        assert_eq!(BiomeID::from(185), BiomeID::CherryGrove);
        assert_eq!(BiomeID::from(186), BiomeID::PaleGarden);
        assert_eq!(BiomeID::from(184), BiomeID::MangroveSwamp);
        assert_eq!(BiomeID::from(183), BiomeID::DeepDark);
        assert_eq!(BiomeID::from(163), BiomeID::WindsweptSavanna);
        assert_eq!(BiomeID::from(165), BiomeID::ErodedBadlands);
    }

    #[test]
    fn test_structure_biome_validation() {
        let gen = BiomeGenerator::new(42, Dimension::Overworld);
        // Witch hut requires swamp
        let b = gen.get_biome_at(100, 64, 100);
        let is_swamp = b == BiomeID::Swamp;
        assert_eq!(
            gen.is_valid_structure_biome(
                100,
                100,
                crate::features::structures::StructureKind::WitchHut
            ),
            is_swamp
        );
    }
}
