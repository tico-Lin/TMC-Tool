//! # Slime Chunk Evaluator
use crate::lcg::constants::{A, C, MASK, SEED_XOR};

#[inline(always)]
#[must_use]
pub fn is_slime_chunk(world_seed: i64, chunk_x: i32, chunk_z: i32) -> bool {
    let cx = chunk_x;
    let cz = chunk_z;

    let term1 = cx.wrapping_mul(cx).wrapping_mul(0x4c1906) as i64;
    let term2 = cx.wrapping_mul(0x5ac0db) as i64;
    let term3 = (cz.wrapping_mul(cz) as i64).wrapping_mul(0x4307a7);
    let term4 = cz.wrapping_mul(0x5f24f) as i64;

    let slime_seed = world_seed
        .wrapping_add(term1)
        .wrapping_add(term2)
        .wrapping_add(term3)
        .wrapping_add(term4)
        ^ 0x3ad8025f;

    let state = ((slime_seed as u64) ^ SEED_XOR) & MASK;
    java_next_int_10_is_zero(state)
}

#[inline(always)]
fn java_next_int_10_is_zero(state0: u64) -> bool {
    let mut state = state0;
    loop {
        state = state.wrapping_mul(A).wrapping_add(C) & MASK;
        let bits = (state >> (48 - 31)) as u32;
        let val = bits % 10;
        if bits.wrapping_sub(val).wrapping_add(9) < (1u32 << 31) {
            return val == 0;
        }
    }
}

#[derive(Debug, Clone)]
pub struct SlimeGrid {
    pub origin_cx: i32,
    pub origin_cz: i32,
    pub width: usize,
    pub height: usize,
    pub cells: Vec<bool>,
}

impl SlimeGrid {
    #[must_use]
    pub fn new(
        world_seed: i64,
        origin_cx: i32,
        origin_cz: i32,
        width: usize,
        height: usize,
    ) -> Self {
        let mut cells = Vec::with_capacity(width * height);
        for dz in 0..height {
            for dx in 0..width {
                cells.push(is_slime_chunk(
                    world_seed,
                    origin_cx + dx as i32,
                    origin_cz + dz as i32,
                ));
            }
        }
        Self {
            origin_cx,
            origin_cz,
            width,
            height,
            cells,
        }
    }

    #[inline]
    #[must_use]
    pub fn get(&self, cx: i32, cz: i32) -> Option<bool> {
        let dx = (cx - self.origin_cx) as usize;
        let dz = (cz - self.origin_cz) as usize;
        if dx < self.width && dz < self.height {
            Some(self.cells[dz * self.width + dx])
        } else {
            None
        }
    }

    #[must_use]
    pub fn total_slime(&self) -> u32 {
        self.cells.iter().map(|&b| b as u32).sum()
    }
}

#[derive(Debug, Clone)]
pub struct DensityMap {
    pub origin_cx: i32,
    pub origin_cz: i32,
    pub out_width: usize,
    pub out_height: usize,
    pub window_w: usize,
    pub window_h: usize,
    pub scores: Vec<u32>,
}

impl DensityMap {
    #[must_use]
    pub fn max_score(&self) -> u32 {
        self.scores.iter().copied().max().unwrap_or(0)
    }

    pub fn hotspots_above(&self, threshold: u32) -> impl Iterator<Item = (i32, i32, u32)> + '_ {
        self.scores
            .iter()
            .enumerate()
            .filter_map(move |(idx, &score)| {
                if score >= threshold {
                    let dz = idx / self.out_width;
                    let dx = idx % self.out_width;
                    Some((
                        self.origin_cx + dx as i32,
                        self.origin_cz + dz as i32,
                        score,
                    ))
                } else {
                    None
                }
            })
    }
}

#[must_use]
pub fn slime_density_map(grid: &SlimeGrid, window_w: usize, window_h: usize) -> DensityMap {
    let w = grid.width;
    let h = grid.height;
    let mut integral: Vec<u32> = grid.cells.iter().map(|&b| b as u32).collect();

    for z in 0..h {
        for x in 1..w {
            integral[z * w + x] += integral[z * w + x - 1];
        }
    }
    for z in 1..h {
        for x in 0..w {
            integral[z * w + x] += integral[(z - 1) * w + x];
        }
    }

    let out_w = w.saturating_sub(window_w - 1);
    let out_h = h.saturating_sub(window_h - 1);
    let mut scores = Vec::with_capacity(out_w * out_h);

    for dz in 0..out_h {
        for dx in 0..out_w {
            let x1 = dx + window_w - 1;
            let z1 = dz + window_h - 1;

            let br = integral[z1 * w + x1];
            let bl = if dx > 0 { integral[z1 * w + dx - 1] } else { 0 };
            let tr = if dz > 0 {
                integral[(dz - 1) * w + x1]
            } else {
                0
            };
            let tl = if dx > 0 && dz > 0 {
                integral[(dz - 1) * w + dx - 1]
            } else {
                0
            };

            scores.push(br + tl - bl - tr);
        }
    }

    DensityMap {
        origin_cx: grid.origin_cx,
        origin_cz: grid.origin_cz,
        out_width: out_w,
        out_height: out_h,
        window_w,
        window_h,
        scores,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlimeCluster {
    pub chunk_x: i32,
    pub chunk_z: i32,
    pub count: u32,
    pub center_block_x: i64,
    pub center_block_z: i64,
}

impl SlimeCluster {
    fn from_hotspot(cx: i32, cz: i32, count: u32, window_w: usize, window_h: usize) -> Self {
        Self {
            chunk_x: cx,
            chunk_z: cz,
            count,
            center_block_x: (cx as i64) * 16 + (window_w as i64 * 8),
            center_block_z: (cz as i64) * 16 + (window_h as i64 * 8),
        }
    }
}

impl PartialOrd for SlimeCluster {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for SlimeCluster {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        other.count.cmp(&self.count)
    }
}

#[must_use]
pub fn find_slime_clusters(
    world_seed: i64,
    scan_cx: i32,
    scan_cz: i32,
    scan_w: usize,
    scan_h: usize,
    window_w: usize,
    window_h: usize,
    threshold: u32,
) -> Vec<SlimeCluster> {
    let grid = SlimeGrid::new(world_seed, scan_cx, scan_cz, scan_w, scan_h);
    let density = slime_density_map(&grid, window_w, window_h);
    let mut clusters: Vec<SlimeCluster> = density
        .hotspots_above(threshold)
        .map(|(cx, cz, count)| SlimeCluster::from_hotspot(cx, cz, count, window_w, window_h))
        .collect();
    clusters.sort_unstable();
    clusters
}

/// Generates a 32x32 chunk Slime heatmap centered around the given block coordinate.
#[must_use]
pub fn generate_slime_heatmap(
    world_seed: i64,
    center_x: i64,
    center_z: i64,
) -> Option<crate::ipc::SlimeHeatmapDto> {
    let center_cx = (center_x >> 4) as i32;
    let center_cz = (center_z >> 4) as i32;
    let width = 32usize;
    let height = 32usize;
    let origin_cx = center_cx - 16;
    let origin_cz = center_cz - 16;
    let mut bitmask = vec![0u8; (width * height + 7) / 8];

    for dz in 0..height {
        for dx in 0..width {
            let cx = origin_cx + dx as i32;
            let cz = origin_cz + dz as i32;
            if is_slime_chunk(world_seed, cx, cz) {
                let idx = dz * width + dx;
                bitmask[idx / 8] |= 1 << (idx % 8);
            }
        }
    }

    Some(crate::ipc::SlimeHeatmapDto {
        origin_cx,
        origin_cz,
        width,
        height,
        bitmask,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEED0_KNOWN_SLIME: &[(i32, i32, bool)] = &[
        (0, 0, false),
        (1, 0, false),
        (-20, -19, true),
        (-20, -4, true),
        (-19, -5, true),
        (5, 5, false),
        (-19, 5, true),
    ];

    #[test]
    fn is_slime_chunk_seed0_known_values() {
        for &(cx, cz, expected) in SEED0_KNOWN_SLIME {
            assert_eq!(
                is_slime_chunk(0, cx, cz),
                expected,
                "seed=0, chunk=({cx},{cz})"
            );
        }
    }

    const SEED12345_KNOWN_SLIME: &[(i32, i32, bool)] =
        &[(0, 0, false), (1, 1, false), (8, 8, false), (-8, -8, false)];

    #[test]
    fn is_slime_chunk_seed12345_spot_checks() {
        for &(cx, cz, expected) in SEED12345_KNOWN_SLIME {
            assert_eq!(
                is_slime_chunk(12345, cx, cz),
                expected,
                "seed=12345, chunk=({cx},{cz})"
            );
        }
    }

    #[test]
    fn is_slime_chunk_probability_approximately_10_percent() {
        let seed = 42i64;
        let total = 10_000;
        let count: u32 = (0..100i32)
            .flat_map(|cx| (0..100i32).map(move |cz| (cx, cz)))
            .map(|(cx, cz)| is_slime_chunk(seed, cx, cz) as u32)
            .sum();
        let fraction = count as f64 / total as f64;
        assert!((0.07..0.13).contains(&fraction));
    }

    #[test]
    fn is_slime_chunk_symmetric_regions() {
        let seed = 999i64;
        let mut found_slime = false;
        let mut found_non_slime = false;
        for cx in -20..20i32 {
            for cz in -20..20i32 {
                if is_slime_chunk(seed, cx, cz) {
                    found_slime = true;
                } else {
                    found_non_slime = true;
                }
            }
        }
        assert!(found_slime);
        assert!(found_non_slime);
    }

    #[test]
    fn slime_grid_matches_individual_calls() {
        let seed = 7i64;
        let grid = SlimeGrid::new(seed, -5, -5, 10, 10);
        for dz in 0..10usize {
            for dx in 0..10usize {
                let cx = -5 + dx as i32;
                let cz = -5 + dz as i32;
                assert_eq!(grid.get(cx, cz), Some(is_slime_chunk(seed, cx, cz)));
            }
        }
    }

    #[test]
    fn density_map_window_sums_correct() {
        let seed = 0i64;
        let grid = SlimeGrid::new(seed, 0, 0, 10, 10);
        let density = slime_density_map(&grid, 3, 3);
        for dz in 0..density.out_height {
            for dx in 0..density.out_width {
                let expected: u32 = (0..3usize)
                    .flat_map(|wz| (0..3usize).map(move |wx| (wx, wz)))
                    .map(|(wx, wz)| {
                        is_slime_chunk(seed, dx as i32 + wx as i32, dz as i32 + wz as i32) as u32
                    })
                    .sum();
                let got = density.scores[dz * density.out_width + dx];
                assert_eq!(got, expected);
            }
        }
    }

    #[test]
    fn density_map_output_dimensions() {
        let grid = SlimeGrid::new(0, 0, 0, 32, 32);
        let density = slime_density_map(&grid, 16, 16);
        assert_eq!(density.out_width, 32 - 16 + 1);
        assert_eq!(density.out_height, 32 - 16 + 1);
    }

    #[test]
    fn density_map_max_score_plausible() {
        let grid = SlimeGrid::new(0, 0, 0, 64, 64);
        let density = slime_density_map(&grid, 16, 16);
        let max = density.max_score();
        assert!(max <= 256);
        assert!(max > 0);
    }

    #[test]
    fn find_slime_clusters_threshold_filter() {
        let clusters = find_slime_clusters(0, 0, 0, 20, 20, 4, 4, 0);
        assert_eq!(clusters.len(), (20 - 4 + 1) * (20 - 4 + 1));
        let clusters_high = find_slime_clusters(0, 0, 0, 20, 20, 4, 4, 1000);
        assert!(clusters_high.is_empty());
    }

    #[test]
    fn find_slime_clusters_sorted_descending() {
        let clusters = find_slime_clusters(0, 0, 0, 64, 64, 8, 8, 1);
        for w in clusters.windows(2) {
            assert!(w[0].count >= w[1].count);
        }
    }

    #[test]
    fn slime_cluster_center_block_coords() {
        let c = SlimeCluster::from_hotspot(2, 3, 5, 4, 4);
        assert_eq!(c.center_block_x, 2 * 16 + 4 * 8);
        assert_eq!(c.center_block_z, 3 * 16 + 4 * 8);
    }

    #[test]
    fn test_generate_slime_heatmap_dimensions() {
        let hm = generate_slime_heatmap(0, 0, 0);
        assert!(hm.is_some());
        let h = hm.unwrap();
        assert_eq!(h.width, 32);
        assert_eq!(h.height, 32);
        assert_eq!(h.bitmask.len(), (32 * 32 + 7) / 8);
    }
}
