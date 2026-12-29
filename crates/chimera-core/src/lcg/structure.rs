//! Structure-placement seed derivation.

use super::constants::{
    MASK, REGION_MIX_X, REGION_MIX_Z, SALT_MONUMENT, SALT_PILLAGER_OUTPOST, SALT_SWAMP_HUT,
};
use super::core::JavaRng;

#[inline(always)]
#[must_use]
pub fn get_structure_seed(world_seed: i64, region_x: i64, region_z: i64, salt: u64) -> u64 {
    let ws = world_seed as u64;
    let rx = region_x as u64;
    let rz = region_z as u64;
    ws.wrapping_add(rx.wrapping_mul(REGION_MIX_X))
        .wrapping_add(rz.wrapping_mul(REGION_MIX_Z))
        .wrapping_add(salt)
        & MASK
}

#[must_use]
pub fn get_chunk_offsets(
    world_seed: i64,
    region_x: i64,
    region_z: i64,
    salt: u64,
    chunk_range: u32,
) -> (u32, u32) {
    let seed = get_structure_seed(world_seed, region_x, region_z, salt);
    let mut rng = JavaRng::from_seed(seed as i64);
    (
        rng.next_int_bounded(chunk_range),
        rng.next_int_bounded(chunk_range),
    )
}

#[must_use]
pub fn get_structure_block_pos(
    world_seed: i64,
    region_x: i64,
    region_z: i64,
    salt: u64,
    region_size_chunks: i64,
    chunk_range: u32,
) -> (i64, i64) {
    let (ox, oz) = get_chunk_offsets(world_seed, region_x, region_z, salt, chunk_range);
    (
        (region_x * region_size_chunks + ox as i64) * 16,
        (region_z * region_size_chunks + oz as i64) * 16,
    )
}

#[must_use]
pub fn witch_hut_pos(world_seed: i64, region_x: i64, region_z: i64) -> (i64, i64) {
    let (bx, bz) = get_structure_block_pos(world_seed, region_x, region_z, SALT_SWAMP_HUT, 32, 24);
    (bx + 2, bz + 2)
}

#[must_use]
pub fn ocean_monument_pos(world_seed: i64, region_x: i64, region_z: i64) -> (i64, i64) {
    get_structure_block_pos(world_seed, region_x, region_z, SALT_MONUMENT, 32, 27)
}

#[must_use]
pub fn pillager_outpost_pos(world_seed: i64, region_x: i64, region_z: i64) -> (i64, i64) {
    get_structure_block_pos(
        world_seed,
        region_x,
        region_z,
        SALT_PILLAGER_OUTPOST,
        32,
        24,
    )
}

/// 驗證哨站周邊是否存在排斥村莊
#[must_use]
pub fn is_outpost_generation_valid(seed: u64, outpost_chunk_x: i32, outpost_chunk_z: i32) -> bool {
    // 檢查相鄰區塊網格內是否存在天然村莊
    // 若最小歐式距離 <= 10 chunks，判定為生成失效（Ghost Outpost）
    let spacing = 34;
    let separation = 8;
    let chunk_range = spacing - separation;

    let center_rx = outpost_chunk_x.div_euclid(spacing);
    let center_rz = outpost_chunk_z.div_euclid(spacing);

    for drx in -1..=1 {
        for drz in -1..=1 {
            let rx = center_rx + drx;
            let rz = center_rz + drz;
            let (ox, oz) = get_chunk_offsets(
                seed as i64,
                rx as i64,
                rz as i64,
                crate::lcg::constants::SALT_VILLAGE,
                chunk_range as u32,
            );
            let village_cx = rx * spacing + ox as i32;
            let village_cz = rz * spacing + oz as i32;

            let dx = outpost_chunk_x - village_cx;
            let dz = outpost_chunk_z - village_cz;
            let dist_sq = dx * dx + dz * dz;
            if dist_sq <= 100 {
                // 10 chunks squared
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lcg::constants::MASK;
    #[test]
    fn structure_seed_known_values() {
        let s = get_structure_seed(0, -1, -1, SALT_SWAMP_HUT);
        assert!(s <= MASK);
        let s2 = get_structure_seed(0, 0, 0, SALT_SWAMP_HUT);
        assert_ne!(s, s2);
    }
    #[test]
    fn structure_seed_deterministic() {
        assert_eq!(
            get_structure_seed(12345, 7, -3, SALT_SWAMP_HUT),
            get_structure_seed(12345, 7, -3, SALT_SWAMP_HUT)
        );
    }
    #[test]
    fn structure_seed_changes_with_region() {
        let b = get_structure_seed(0, 0, 0, SALT_SWAMP_HUT);
        let dx = get_structure_seed(0, 1, 0, SALT_SWAMP_HUT);
        let dz = get_structure_seed(0, 0, 1, SALT_SWAMP_HUT);
        assert_ne!(b, dx);
        assert_ne!(b, dz);
        assert_ne!(dx, dz);
    }
    #[test]
    fn chunk_offsets_within_range() {
        for rx in -5i64..=5 {
            for rz in -5i64..=5 {
                let (ox, oz) = get_chunk_offsets(999, rx, rz, SALT_SWAMP_HUT, 24);
                assert!(ox < 24);
                assert!(oz < 24);
            }
        }
    }
    #[test]
    fn witch_hut_pos_within_region() {
        let (bx, bz) = witch_hut_pos(0, 0, 0);
        assert!(bx >= 2 && bx < 32 * 16 + 2);
        assert!(bz >= 2 && bz < 32 * 16 + 2);
    }
}
