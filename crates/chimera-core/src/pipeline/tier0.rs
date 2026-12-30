use crate::features::geometry::{minimum_enclosing_circle, Point, AFK_RADIUS};
use crate::features::structures::{get_structure_config, StructureKind};
use crate::lcg::constants::{A, C, MASK, REGION_MIX_X, REGION_MIX_Z};

pub type StructureType = StructureKind;

#[inline(always)]
#[must_use]
pub fn structure_pos_from_seed48(
    struct_seed48: u64,
    region_x: i64,
    region_z: i64,
    structure: StructureKind,
    version: crate::features::version::GameVersion,
) -> Option<(i64, i64)> {
    let cfg = get_structure_config(structure, version)?;
    let chunk_range = cfg.chunk_range();
    let (ox, oz) = chunk_offsets_from_seed48(struct_seed48, chunk_range);
    let rs = cfg.spacing as i64;
    let off = cfg.block_offset;
    Some((
        (region_x * rs + ox as i64) * 16 + off,
        (region_z * rs + oz as i64) * 16 + off,
    ))
}

#[inline(always)]
fn chunk_offsets_from_seed48(seed48: u64, chunk_range: u32) -> (u32, u32) {
    let initial_state = (seed48 ^ crate::lcg::constants::SEED_XOR) & MASK;
    let (state1, ox) = next_int_bounded_step(initial_state, chunk_range);
    let (_state2, oz) = next_int_bounded_step(state1, chunk_range);
    (ox, oz)
}

#[inline(always)]
fn next_int_bounded_step(state: u64, bound: u32) -> (u64, u32) {
    let mut s = state;
    if bound.is_power_of_two() {
        s = s.wrapping_mul(A).wrapping_add(C) & MASK;
        let bits = s >> (48 - 31);
        return (s, ((bound as u64 * bits) >> 31) as u32);
    }
    loop {
        s = s.wrapping_mul(A).wrapping_add(C) & MASK;
        let bits = (s >> (48 - 31)) as i32;
        let val = bits % (bound as i32);
        if bits.wrapping_sub(val).wrapping_add(bound as i32 - 1) >= 0 {
            return (s, val as u32);
        }
    }
}

use crate::features::bounds::CoordinateBounds;

#[derive(Debug, Clone, Copy)]
pub struct QuadSearchConfig {
    pub structure: StructureType,
    pub regions: [(i64, i64); 4],
    pub max_afk_radius: f64,
    pub bounds: Option<CoordinateBounds>,
    pub version: crate::features::version::GameVersion,
}

impl QuadSearchConfig {
    #[must_use]
    pub const fn quad_witch_hut_origin() -> Self {
        Self {
            structure: StructureType::WitchHut,
            regions: [(-1, -1), (0, -1), (-1, 0), (0, 0)],
            max_afk_radius: AFK_RADIUS,
            bounds: None,
            version: crate::features::version::GameVersion::V1_21,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tier0Candidate {
    pub seed48: u64,
    pub positions: [(i64, i64); 4],
    pub mec_radius: f64,
    pub center: (i64, i64),
}

#[inline(always)]
#[must_use]
pub fn tier0_check_seed(seed48: u64, config: &QuadSearchConfig) -> Option<Tier0Candidate> {
    if let Some(bounds) = config.bounds {
        let cfg = get_structure_config(config.structure, config.version)?;
        let reg_size = (cfg.spacing as i64) * 16;
        let min_rx = (bounds.min_x / reg_size).max(-20);
        let max_rx = (bounds.max_x / reg_size).min(20);
        let min_rz = (bounds.min_z / reg_size).max(-20);
        let max_rz = (bounds.max_z / reg_size).min(20);

        for jx in min_rx..=max_rx {
            for jz in min_rz..=max_rz {
                if let Some(cand) = tier0_check_junction(seed48, jx, jz, config) {
                    return Some(cand);
                }
            }
        }
        None
    } else {
        tier0_check_regions(seed48, &config.regions, config)
    }
}

#[inline(always)]
#[must_use]
pub fn tier0_check_junction(
    seed48: u64,
    jx: i64,
    jz: i64,
    config: &QuadSearchConfig,
) -> Option<Tier0Candidate> {
    let regions = [(-1 + jx, -1 + jz), (jx, -1 + jz), (-1 + jx, jz), (jx, jz)];
    tier0_check_regions(seed48, &regions, config)
}

#[inline(always)]
#[must_use]
pub fn tier0_check_regions(
    seed48: u64,
    regions: &[(i64, i64); 4],
    config: &QuadSearchConfig,
) -> Option<Tier0Candidate> {
    let cfg = get_structure_config(config.structure, config.version)?;
    let salt = cfg.salt;
    let chunk_range = cfg.chunk_range();
    let rs = cfg.spacing as i64;
    let off = cfg.block_offset;

    let mut positions = [(0i64, 0i64); 4];
    let max_dist = config.max_afk_radius * 2.0;
    let max_dist_sq = (max_dist * max_dist) as i64;

    // Unroll and early exit
    for i in 0..4 {
        let (rx, rz) = regions[i];
        let struct_seed = seed48
            .wrapping_add((rx as u64).wrapping_mul(REGION_MIX_X))
            .wrapping_add((rz as u64).wrapping_mul(REGION_MIX_Z))
            .wrapping_add(salt)
            & MASK;
        let (ox, oz) = chunk_offsets_from_seed48(struct_seed, chunk_range);
        let px = (rx * rs + ox as i64) * 16 + off;
        let pz = (rz * rs + oz as i64) * 16 + off;

        if let Some(bounds) = config.bounds {
            if !bounds.contains(px, pz) {
                return None;
            }
        }

        // Fast early pruning: check against the first point (i=0)
        if i > 0 {
            let dx = px - positions[0].0;
            let dz = pz - positions[0].1;
            if dx * dx + dz * dz > max_dist_sq {
                return None;
            }
        }

        positions[i] = (px, pz);
    }

    let pts: [Point; 4] = [
        Point::new(positions[0].0 as f64, positions[0].1 as f64),
        Point::new(positions[1].0 as f64, positions[1].1 as f64),
        Point::new(positions[2].0 as f64, positions[2].1 as f64),
        Point::new(positions[3].0 as f64, positions[3].1 as f64),
    ];
    let circle = minimum_enclosing_circle(&pts)?;
    if circle.radius <= config.max_afk_radius {
        Some(Tier0Candidate {
            seed48,
            positions,
            mec_radius: circle.radius,
            center: (
                circle.center.x.round() as i64,
                circle.center.z.round() as i64,
            ),
        })
    } else {
        None
    }
}

#[must_use]
pub fn scan_range_tier0(
    start_seed: u64,
    end_seed: u64,
    config: &QuadSearchConfig,
) -> Vec<Tier0Candidate> {
    let mut candidates = Vec::new();
    for seed in start_seed..end_seed {
        if let Some(c) = tier0_check_seed(seed & MASK, config) {
            candidates.push(c);
        }
    }
    candidates
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lcg::constants::SALT_SWAMP_HUT;
    use crate::lcg::structure::get_chunk_offsets;

    #[test]
    fn chunk_offsets_from_seed48_matches_get_chunk_offsets() {
        for seed in [0i64, 1, -1, 12345] {
            for (rx, rz) in [(-1i64, -1i64), (0, 0), (5, -3)] {
                let ss = crate::lcg::structure::get_structure_seed(seed, rx, rz, SALT_SWAMP_HUT);
                let (ox1, oz1) = chunk_offsets_from_seed48(ss, 24);
                let (ox2, oz2) = get_chunk_offsets(seed, rx, rz, SALT_SWAMP_HUT, 24);
                assert_eq!((ox1, oz1), (ox2, oz2));
            }
        }
    }
}
