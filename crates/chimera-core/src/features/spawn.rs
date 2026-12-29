//! # World Spawn Point Calculation and Distance Metrics
//!
//! Reimplementation of Minecraft Java Edition's world spawn point selection.
//!
//! In vanilla Java Edition:
//! 1. The game attempts to locate a suitable spawn point starting near the origin (0, 0).
//! 2. It samples candidate positions outward in a square spiral / radial pattern in steps of 16 blocks (1 chunk),
//!    up to a maximum search radius (typically 512 to 1024 blocks).
//! 3. A candidate position is valid if its biome is a designated spawn biome (Plains, Forest, Taiga, etc.)
//!    and has suitable ground conditions (surface height >= 63, non-water/non-ocean).
//! 4. If no valid spawn biome is found within the search radius, the spawn point falls back to (0, 64, 0).
//! 5. The active "spawn chunks" are centered on the chunk containing the spawn point
//!    (19x19 chunks in 1.12–1.20.4; configurable in 1.20.5+ with default radius 2).

use crate::features::biome::{BiomeGenerator, Dimension};
use crate::features::version::GameVersion;
use serde::{Deserialize, Serialize};

/// Represents a computed or estimated world spawn point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpawnPoint {
    pub x: i64,
    pub y: i32,
    pub z: i64,
    /// Whether this spawn point was determined by full biome verification (true)
    /// or approximated via fast seed heuristics (false).
    pub is_exact: bool,
}

impl Default for SpawnPoint {
    fn default() -> Self {
        Self {
            x: 0,
            y: 64,
            z: 0,
            is_exact: false,
        }
    }
}

impl SpawnPoint {
    /// Creates a new spawn point with default Y = 64.
    #[must_use]
    pub const fn new(x: i64, z: i64, is_exact: bool) -> Self {
        Self {
            x,
            y: 64,
            z,
            is_exact,
        }
    }

    /// Returns the chunk coordinates (chunk_x, chunk_z) for this spawn point.
    #[must_use]
    pub const fn chunk_coords(&self) -> (i32, i32) {
        ((self.x >> 4) as i32, (self.z >> 4) as i32)
    }
}

/// Locates the world spawn point by spiraling outward from (0, 0)
/// in 16-block steps up to `max_radius`, testing candidate positions
/// against the provided `is_spawn_biome` predicate.
#[must_use]
pub fn find_world_spawn<F>(
    _seed: i64,
    _version: GameVersion,
    max_radius: i32,
    mut is_spawn_biome: F,
) -> SpawnPoint
where
    F: FnMut(i32, i32) -> bool,
{
    let step = 16;
    let max_steps = (max_radius / step).max(1);

    // Check origin first
    if is_spawn_biome(0, 0) {
        return SpawnPoint::new(0, 0, true);
    }

    // Spiral search: expanding square rings
    for ring in 1..=max_steps {
        let coord = ring * step;

        // Top edge: (-coord, -coord) to (coord, -coord)
        for x in (-coord..=coord).step_by(step as usize) {
            if is_spawn_biome(x, -coord) {
                return SpawnPoint::new(x as i64, -coord as i64, true);
            }
        }
        // Right edge: (coord, -coord + step) to (coord, coord)
        for z in ((-coord + step)..=coord).step_by(step as usize) {
            if is_spawn_biome(coord, z) {
                return SpawnPoint::new(coord as i64, z as i64, true);
            }
        }
        // Bottom edge: (coord - step, coord) down to (-coord, coord)
        let mut x = coord - step;
        while x >= -coord {
            if is_spawn_biome(x, coord) {
                return SpawnPoint::new(x as i64, coord as i64, true);
            }
            x -= step;
        }
        // Left edge: (-coord, coord - step) down to (-coord, -coord + step)
        let mut z = coord - step;
        while z > -coord {
            if is_spawn_biome(-coord, z) {
                return SpawnPoint::new(-coord as i64, z as i64, true);
            }
            z -= step;
        }
    }

    // Fallback if no valid spawn biome found within radius
    SpawnPoint::new(0, 0, false)
}

/// Computes the world spawn point using a concrete `BiomeGenerator`.
#[must_use]
pub fn find_world_spawn_from_biome_gen(
    seed: i64,
    version: GameVersion,
    biome_gen: &BiomeGenerator,
    max_radius: i32,
) -> SpawnPoint {
    find_world_spawn(seed, version, max_radius, |x, z| {
        let y = biome_gen.get_surface_height(x, z);
        let biome = biome_gen.get_biome_at(x, y, z);
        biome.is_valid_spawn() && y >= 63
    })
}

/// Estimates the world spawn point using `cubiomes::estimateSpawn` and samples its surface height.
#[must_use]
pub fn estimate_world_spawn_cubiomes(biome_gen: &BiomeGenerator) -> SpawnPoint {
    if let Some((sx, sz)) = biome_gen.estimate_world_spawn() {
        let sy = biome_gen.get_surface_height(sx, sz);
        SpawnPoint {
            x: sx as i64,
            y: sy,
            z: sz as i64,
            is_exact: true,
        }
    } else {
        SpawnPoint::default()
    }
}

/// Estimates the world spawn point via `cubiomes::estimateSpawn` for the given seed and version.
#[must_use]
pub fn estimate_world_spawn_fast(seed: i64, version: GameVersion) -> SpawnPoint {
    let gen = BiomeGenerator::new_with_version(seed as u64, Dimension::Overworld, version);
    estimate_world_spawn_cubiomes(&gen)
}

/// Computes Euclidean 2D distance in blocks from `(x, z)` to the world spawn point.
#[inline(always)]
#[must_use]
pub fn spawn_distance(x: i64, z: i64, spawn: SpawnPoint) -> f64 {
    let dx = (x - spawn.x) as f64;
    let dz = (z - spawn.z) as f64;
    (dx * dx + dz * dz).sqrt()
}

/// Determines whether a chunk is inside the world spawn chunks.
///
/// In vanilla Java Edition:
/// - 1.12 to 1.20.4: `chunk_radius` = 9 (19x19 chunks loaded).
/// - 1.20.5+: Configurable via `/gamerule spawnChunkRadius` (default = 2, i.e. 5x5 chunks).
#[inline(always)]
#[must_use]
pub fn is_in_spawn_chunks(
    chunk_x: i32,
    chunk_z: i32,
    spawn: SpawnPoint,
    chunk_radius: i32,
) -> bool {
    let (scx, scz) = spawn.chunk_coords();
    (chunk_x - scx).abs() <= chunk_radius && (chunk_z - scz).abs() <= chunk_radius
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_spawn_found_at_origin() {
        let spawn = find_world_spawn(0, GameVersion::V1_21, 256, |_x, _z| true);
        assert_eq!(spawn.x, 0);
        assert_eq!(spawn.z, 0);
        assert!(spawn.is_exact);
    }

    #[test]
    fn test_spawn_spiral_finds_nearest_match() {
        // Only (32, 0) matches
        let spawn = find_world_spawn(0, GameVersion::V1_21, 256, |x, z| x == 32 && z == 0);
        assert_eq!(spawn.x, 32);
        assert_eq!(spawn.z, 0);
        assert!(spawn.is_exact);
    }

    #[test]
    fn test_spawn_fallback_when_no_biome_matches() {
        let spawn = find_world_spawn(0, GameVersion::V1_21, 64, |_x, _z| false);
        assert_eq!(spawn.x, 0);
        assert_eq!(spawn.z, 0);
        assert!(!spawn.is_exact);
    }

    #[test]
    fn test_spawn_distance() {
        let spawn = SpawnPoint::new(100, 200, true);
        let dist = spawn_distance(100, 200, spawn);
        assert!((dist - 0.0).abs() < 1e-6);

        let dist_345 = spawn_distance(103, 204, spawn);
        assert!((dist_345 - 5.0).abs() < 1e-6);
    }

    #[test]
    fn test_spawn_chunks_boundary() {
        let spawn = SpawnPoint::new(0, 0, true); // chunk (0, 0)
        assert!(is_in_spawn_chunks(0, 0, spawn, 9));
        assert!(is_in_spawn_chunks(9, 9, spawn, 9));
        assert!(is_in_spawn_chunks(-9, -9, spawn, 9));
        assert!(!is_in_spawn_chunks(10, 0, spawn, 9));
        assert!(!is_in_spawn_chunks(0, -10, spawn, 9));
    }

    #[test]
    fn test_estimate_world_spawn_fast_deterministic() {
        let sp1 = estimate_world_spawn_fast(42, GameVersion::V1_21);
        let sp2 = estimate_world_spawn_fast(42, GameVersion::V1_21);
        assert_eq!(sp1, sp2);
        assert!(sp1.is_exact);
        let gen = BiomeGenerator::new_with_version(42u64, Dimension::Overworld, GameVersion::V1_21);
        assert_eq!(
            gen.estimate_world_spawn(),
            Some((sp1.x as i32, sp1.z as i32))
        );
        assert!((-64..=320).contains(&sp1.y));
    }
}
