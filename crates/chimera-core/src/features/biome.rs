//! # Biome Evaluation
//! C-FFI wrapper around `cubiomes` for 64-bit multi-noise biome generation.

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
    BirchForest = 27,
    DarkForest = 29,
    SnowyTaiga = 30,
    OldGrowthPineTaiga = 32,
    Savanna = 35,
    Badlands = 37,
    SunflowerPlains = 129,
    FlowerForest = 132,
    SoulSandValley = 170,
    CrimsonForest = 171,
    WarpedForest = 172,
    BasaltDeltas = 173,
    Meadow = 186,
    CherryGrove = 191,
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
            27 => Self::BirchForest,
            29 => Self::DarkForest,
            30 => Self::SnowyTaiga,
            32 => Self::OldGrowthPineTaiga,
            35 => Self::Savanna,
            37 => Self::Badlands,
            129 => Self::SunflowerPlains,
            132 => Self::FlowerForest,
            170 => Self::SoulSandValley,
            171 => Self::CrimsonForest,
            172 => Self::WarpedForest,
            173 => Self::BasaltDeltas,
            186 => Self::Meadow,
            191 => Self::CherryGrove,
            _ => Self::Unknown,
        }
    }
}

/// 2D Perlin Noise generator for multi-noise climate sampling.
#[derive(Clone, Debug)]
pub struct Perlin2D {
    perm: [u8; 512],
}

impl Perlin2D {
    #[must_use]
    pub fn new(seed: u64) -> Self {
        let mut p = [0u8; 256];
        for i in 0..256 {
            p[i] = i as u8;
        }
        // Shuffle using SplitMix64
        let mut s = seed;
        for i in (1..256).rev() {
            s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = s;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            let j = ((z ^ (z >> 31)) % ((i + 1) as u64)) as usize;
            p.swap(i, j);
        }
        let mut perm = [0u8; 512];
        for i in 0..512 {
            perm[i] = p[i & 255];
        }
        Self { perm }
    }

    #[inline(always)]
    fn grad(hash: u8, x: f64, z: f64) -> f64 {
        match hash & 7 {
            0 => x + z,
            1 => -x + z,
            2 => x - z,
            3 => -x - z,
            4 => x,
            5 => -x,
            6 => z,
            7 => -z,
            _ => 0.0,
        }
    }

    #[inline(always)]
    fn fade(t: f64) -> f64 {
        t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
    }

    #[must_use]
    pub fn sample(&self, x: f64, z: f64) -> f64 {
        let xi = x.floor() as i64;
        let zi = z.floor() as i64;
        let fx = x - x.floor();
        let fz = z - z.floor();

        let u = Self::fade(fx);
        let v = Self::fade(fz);

        let a = (self.perm[(xi & 255) as usize] as usize) + (zi & 255) as usize;
        let b = (self.perm[((xi + 1) & 255) as usize] as usize) + (zi & 255) as usize;

        let aa = self.perm[a & 511];
        let ab = self.perm[(a + 1) & 511];
        let ba = self.perm[b & 511];
        let bb = self.perm[(b + 1) & 511];

        let g00 = Self::grad(aa, fx, fz);
        let g10 = Self::grad(ba, fx - 1.0, fz);
        let g01 = Self::grad(ab, fx, fz - 1.0);
        let g11 = Self::grad(bb, fx - 1.0, fz - 1.0);

        let x1 = g00 + u * (g10 - g00);
        let x2 = g01 + u * (g11 - g01);

        x1 + v * (x2 - x1)
    }
}

/// Octave noise combining multiple frequencies and amplitudes.
#[derive(Clone, Debug)]
pub struct OctaveNoise {
    octaves: Vec<(Perlin2D, f64, f64)>, // (perlin, amplitude, freq)
    norm: f64,
}

impl OctaveNoise {
    #[must_use]
    pub fn new(seed: u64, octaves_count: usize, base_scale: f64) -> Self {
        let mut octaves = Vec::with_capacity(octaves_count);
        let mut amp = 1.0;
        let mut total_amp = 0.0;
        for i in 0..octaves_count {
            let p =
                Perlin2D::new(seed.wrapping_add((i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)));
            let freq = (1 << i) as f64 / base_scale;
            octaves.push((p, amp, freq));
            total_amp += amp;
            amp *= 0.5;
        }
        Self {
            octaves,
            norm: if total_amp > 0.0 {
                1.0 / total_amp
            } else {
                1.0
            },
        }
    }

    #[inline(always)]
    #[must_use]
    pub fn sample(&self, x: f64, z: f64) -> f64 {
        let sum: f64 = self
            .octaves
            .iter()
            .map(|(p, amp, freq)| *amp * p.sample(x * *freq, z * *freq))
            .sum();
        sum * self.norm
    }
}

/// Abstract generator for Biome generation.
pub struct BiomeGenerator {
    pub seed: u64,
    pub dimension: Dimension,
    pub version: crate::features::version::GameVersion,
    continentalness_noise: OctaveNoise,
    temperature_noise: OctaveNoise,
    humidity_noise: OctaveNoise,
    erosion_noise: OctaveNoise,
    #[cfg(feature = "cubiomes-native")]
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
        let continentalness_noise = OctaveNoise::new(seed ^ 0x9E37_79B9_7F4A_7C15, 4, 2048.0);
        let temperature_noise = OctaveNoise::new(seed ^ 0x6A09_E667_F3BC_C908, 3, 1024.0);
        let humidity_noise = OctaveNoise::new(seed ^ 0xBB67_AE85_84CA_A73B, 3, 1024.0);
        let erosion_noise = OctaveNoise::new(seed ^ 0x3C6E_F372_FE94_F82B, 2, 512.0);

        Self {
            seed,
            dimension,
            version,
            continentalness_noise,
            temperature_noise,
            humidity_noise,
            erosion_noise,
            #[cfg(feature = "cubiomes-native")]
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
        #[cfg(feature = "cubiomes-native")]
        {
            self.native.set_seed(seed, self.dimension);
        }
        #[cfg(not(feature = "cubiomes-native"))]
        {
            self.continentalness_noise = OctaveNoise::new(seed ^ 0x9E37_79B9_7F4A_7C15, 4, 2048.0);
            self.temperature_noise = OctaveNoise::new(seed ^ 0x6A09_E667_F3BC_C908, 3, 1024.0);
            self.humidity_noise = OctaveNoise::new(seed ^ 0xBB67_AE85_84CA_A73B, 3, 1024.0);
            self.erosion_noise = OctaveNoise::new(seed ^ 0x3C6E_F372_FE94_F82B, 2, 512.0);
        }
    }

    /// Retrieves the biome at the given block coordinates using multi-noise climate simulation.
    #[must_use]
    pub fn get_biome_at(&self, x: i32, y: i32, z: i32) -> BiomeID {
        #[cfg(feature = "cubiomes-native")]
        {
            self.native.get_biome_at(x, y, z)
        }
        #[cfg(not(feature = "cubiomes-native"))]
        {
            let _ = y;
            let fx = x as f64;
            let fz = z as f64;

            match self.dimension {
                Dimension::Overworld => {
                    let c = self.continentalness_noise.sample(fx, fz);
                    let t = self.temperature_noise.sample(fx, fz);
                    let h = self.humidity_noise.sample(fx, fz);

                    if c < -0.30 {
                        if t < -0.35 {
                            BiomeID::FrozenOcean
                        } else if c < -0.50 {
                            BiomeID::DeepOcean
                        } else {
                            BiomeID::Ocean
                        }
                    } else if c < -0.15 {
                        if t < -0.35 {
                            BiomeID::SnowyTundra
                        } else {
                            BiomeID::Beach
                        }
                    } else {
                        // Inland biomes
                        if h > 0.30 && t >= -0.25 && t <= 0.25 && c <= 0.15 {
                            BiomeID::Swamp
                        } else if t > 0.35 && h < -0.20 {
                            BiomeID::Desert
                        } else if t > 0.30 && h < 0.10 {
                            BiomeID::Savanna
                        } else if t > 0.25 && h > 0.30 {
                            BiomeID::Jungle
                        } else if t < -0.35 {
                            if t < -0.55 {
                                BiomeID::SnowyTaiga
                            } else {
                                BiomeID::Taiga
                            }
                        } else if t >= 0.0 && h >= 0.10 {
                            if h > 0.40 {
                                BiomeID::DarkForest
                            } else if t < 0.15 {
                                BiomeID::BirchForest
                            } else {
                                BiomeID::Forest
                            }
                        } else if c > 0.40 {
                            BiomeID::Meadow
                        } else {
                            BiomeID::Plains
                        }
                    }
                }
                Dimension::Nether => {
                    let t = self.temperature_noise.sample(fx * 2.0, fz * 2.0);
                    let h = self.humidity_noise.sample(fx * 2.0, fz * 2.0);

                    // Find closest Nether biome center
                    let nether_biomes = [
                        (BiomeID::NetherWastes, 0.0, 0.0),
                        (BiomeID::SoulSandValley, 0.0, -0.5),
                        (BiomeID::CrimsonForest, 0.4, 0.0),
                        (BiomeID::WarpedForest, 0.0, 0.5),
                        (BiomeID::BasaltDeltas, -0.5, 0.0),
                    ];

                    let mut best_biome = BiomeID::NetherWastes;
                    let mut min_dist_sq = f64::MAX;

                    for (biome, bt, bh) in nether_biomes {
                        let dt = t - bt;
                        let dh = h - bh;
                        let dist_sq = dt * dt + dh * dh;
                        if dist_sq < min_dist_sq {
                            min_dist_sq = dist_sq;
                            best_biome = biome;
                        }
                    }
                    best_biome
                }
                Dimension::End => BiomeID::TheEnd,
            }
        }
    }

    /// Evaluates the estimated terrain surface height at `(x, z)`.
    #[must_use]
    pub fn get_surface_height(&self, x: i32, z: i32) -> i32 {
        #[cfg(feature = "cubiomes-native")]
        {
            self.native.get_surface_height(x, z)
        }
        #[cfg(not(feature = "cubiomes-native"))]
        {
            let fx = x as f64;
            let fz = z as f64;
            let c = self.continentalness_noise.sample(fx, fz);
            let e = self.erosion_noise.sample(fx, fz);
            let height = 64.0 + c * 24.0 - e * 12.0;
            (height.round() as i32).clamp(58, 128)
        }
    }

    /// Verifies if a given structure at a specific coordinate is in a valid biome.
    #[must_use]
    pub fn is_valid_structure_biome(
        &self,
        x: i32,
        z: i32,
        structure: super::structures::StructureKind,
    ) -> bool {
        #[cfg(feature = "cubiomes-native")]
        {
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
        #[cfg(not(feature = "cubiomes-native"))]
        {
            let y = self.get_surface_height(x, z);
            let biome = self.get_biome_at(x, y, z);
            match structure {
                super::structures::StructureKind::WitchHut => biome == BiomeID::Swamp,
                super::structures::StructureKind::OceanMonument => {
                    matches!(
                        biome,
                        BiomeID::Ocean | BiomeID::DeepOcean | BiomeID::FrozenOcean
                    )
                }
                super::structures::StructureKind::PillagerOutpost => {
                    matches!(
                        biome,
                        BiomeID::Plains
                            | BiomeID::Desert
                            | BiomeID::Savanna
                            | BiomeID::Taiga
                            | BiomeID::Meadow
                            | BiomeID::SnowyTaiga
                    )
                }
                super::structures::StructureKind::Mansion => biome == BiomeID::DarkForest,
                super::structures::StructureKind::DesertTemple => biome == BiomeID::Desert,
                super::structures::StructureKind::JungleTemple => {
                    matches!(biome, BiomeID::Jungle | BiomeID::SparseJungle)
                }
                super::structures::StructureKind::Igloo => {
                    matches!(biome, BiomeID::SnowyTundra | BiomeID::SnowyTaiga)
                }
                super::structures::StructureKind::NetherFortress => {
                    matches!(
                        biome,
                        BiomeID::NetherWastes
                            | BiomeID::SoulSandValley
                            | BiomeID::BasaltDeltas
                            | BiomeID::CrimsonForest
                            | BiomeID::WarpedForest
                    )
                }
                _ => true,
            }
        }
    }
}

#[cfg(feature = "cubiomes-native")]
pub mod native {
    use super::{BiomeID, Dimension};

    // Abstracted C FFI bindings
    #[repr(C)]
    pub struct Generator {
        _private: [u8; 0],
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
        fn cubiomes_get_approx_height(g: *const Generator, block_x: i32, block_z: i32) -> i32;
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
                Self { generator_ptr: ptr }
            }
        }

        pub fn set_seed(&self, seed: u64, dim: Dimension) {
            let dim_int = match dim {
                Dimension::Overworld => 0,
                Dimension::Nether => -1,
                Dimension::End => 1,
            };
            unsafe {
                cubiomes_set_seed(self.generator_ptr, dim_int, seed);
            }
        }

        pub fn get_biome_at(&self, block_x: i32, _block_y: i32, block_z: i32) -> BiomeID {
            unsafe {
                let id = cubiomes_get_biome_at(self.generator_ptr, 1, block_x, 64, block_z);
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

        pub fn get_surface_height(&self, x: i32, z: i32) -> i32 {
            unsafe { cubiomes_get_approx_height(self.generator_ptr, x, z) }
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
    fn test_perlin_noise_bounds_and_determinism() {
        let p = Perlin2D::new(12345);
        let val1 = p.sample(10.5, 20.3);
        let val2 = p.sample(10.5, 20.3);
        assert_eq!(val1, val2);
        assert!(val1 >= -1.0 && val1 <= 1.0);
    }

    #[test]
    fn test_octave_noise_bounds() {
        let oct = OctaveNoise::new(999, 3, 512.0);
        for x in (0..1000).step_by(200) {
            for z in (0..1000).step_by(200) {
                let v = oct.sample(x as f64, z as f64);
                assert!(v >= -1.5 && v <= 1.5, "Octave noise {} out of bounds", v);
            }
        }
    }

    #[test]
    fn test_biome_generator_overworld_and_nether() {
        let gen_ow = BiomeGenerator::new(1234567, Dimension::Overworld);
        let b_ow = gen_ow.get_biome_at(0, 64, 0);
        assert_ne!(b_ow, BiomeID::Unknown);

        let height = gen_ow.get_surface_height(0, 0);
        assert!(
            height >= -64 && height <= 320,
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
