//! CUDA integration for Tier-0 candidate generation.
//!
//! This module provides the `cudarc` bindings required to offload the
//! 48-bit structural LCG search and Minimum Enclosing Circle (MEC)
//! distance pruning directly to one or multiple NVIDIA GPUs.

#[cfg(feature = "cuda")]
use cudarc::driver::{CudaDevice, CudaSlice, LaunchAsync, LaunchConfig};
#[cfg(feature = "cuda")]
use cudarc::nvrtc::compile_ptx;
#[cfg(feature = "cuda")]
use std::sync::Arc;

#[cfg(feature = "cuda")]
const TIER0_KERNEL: &str = include_str!("kernels/tier0_search.cu");

/// Arguments passed directly to the CUDA `tier0_search` kernel.
///
/// Matches the exact 96-byte C struct layout in `kernels/tier0_search.cu`
/// with zero implicit padding.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tier0Args {
    pub start_seed: u64,
    pub count: u64,
    pub salt: u64,
    pub chunk_range: u32,
    pub spacing: i32,
    pub block_offset: i32,
    pub max_dist_sq: f32,
    pub bounds_min_x: i32,
    pub bounds_max_x: i32,
    pub bounds_min_z: i32,
    pub bounds_max_z: i32,
    pub regions: [[i32; 2]; 4],
    pub max_candidates: u32,
    pub check_bounds: u32,
}

#[cfg(feature = "cuda")]
unsafe impl cudarc::driver::DeviceRepr for Tier0Args {}

/// Pure-Rust mirror of the CUDA `tier0_search` kernel predicate for host-side
/// unit testing and CPU/GPU consistency verification.
#[must_use]
pub fn simulate_tier0_kernel_seed(seed48: u64, args: &Tier0Args) -> bool {
    use crate::lcg::constants::{A, C, MASK, REGION_MIX_X, REGION_MIX_Z, SEED_XOR};

    fn next_int_bounded(state: &mut u64, bound: u32) -> u32 {
        let mut s = *state;
        if bound.is_power_of_two() {
            s = s.wrapping_mul(A).wrapping_add(C) & MASK;
            *state = s;
            return ((bound as u64 * (s >> 17)) >> 31) as u32;
        }
        loop {
            s = s.wrapping_mul(A).wrapping_add(C) & MASK;
            let bits = (s >> 17) as i32;
            let val = bits % (bound as i32);
            if bits.wrapping_sub(val).wrapping_add(bound as i32 - 1) >= 0 {
                *state = s;
                return val as u32;
            }
        }
    }

    let seed48 = seed48 & MASK;
    let mut positions_x = [0i32; 4];
    let mut positions_z = [0i32; 4];

    for i in 0..4 {
        let rx = args.regions[i][0] as i64;
        let rz = args.regions[i][1] as i64;

        let mix_x = (rx as u64).wrapping_mul(REGION_MIX_X);
        let mix_z = (rz as u64).wrapping_mul(REGION_MIX_Z);
        let struct_seed = seed48
            .wrapping_add(mix_x)
            .wrapping_add(mix_z)
            .wrapping_add(args.salt)
            & MASK;

        let mut state = (struct_seed ^ SEED_XOR) & MASK;
        let ox = next_int_bounded(&mut state, args.chunk_range);
        let oz = next_int_bounded(&mut state, args.chunk_range);

        let px = ((rx * args.spacing as i64 + ox as i64) * 16 + args.block_offset as i64) as i32;
        let pz = ((rz * args.spacing as i64 + oz as i64) * 16 + args.block_offset as i64) as i32;

        if args.check_bounds != 0
            && (px < args.bounds_min_x
                || px > args.bounds_max_x
                || pz < args.bounds_min_z
                || pz > args.bounds_max_z)
        {
            return false;
        }

        if i > 0 {
            let dx = (px - positions_x[0]) as f32;
            let dz = (pz - positions_z[0]) as f32;
            if dx * dx + dz * dz > args.max_dist_sq {
                return false;
            }
        }

        positions_x[i] = px;
        positions_z[i] = pz;
    }

    true
}

/// Information about a detected CUDA compute device.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CudaDeviceSummary {
    pub device_index: usize,
    pub is_available: bool,
}

/// Helper to divide a large seed search space evenly among multiple GPUs or worker threads.
#[must_use]
pub fn partition_seed_range(start_seed: u64, end_seed: u64, partitions: usize) -> Vec<(u64, u64)> {
    if partitions == 0 || start_seed >= end_seed {
        return Vec::new();
    }
    let total_seeds = end_seed - start_seed;
    let actual_partitions = partitions.min(total_seeds as usize);
    let chunk_size = total_seeds / actual_partitions as u64;
    let remainder = total_seeds % actual_partitions as u64;

    let mut ranges = Vec::with_capacity(actual_partitions);
    let mut cur = start_seed;

    for i in 0..actual_partitions {
        let extra = if (i as u64) < remainder { 1 } else { 0 };
        let next = cur + chunk_size + extra;
        ranges.push((cur, next));
        cur = next;
    }

    ranges
}

/// Returns the number of accessible CUDA-capable GPU devices without mutating global panic hooks.
#[must_use]
pub fn get_cuda_device_count() -> usize {
    #[cfg(feature = "cuda")]
    {
        cudarc::driver::result::init()
            .and_then(|()| cudarc::driver::result::device::get_count())
            .map(|count| count.max(0) as usize)
            .unwrap_or(0)
    }
    #[cfg(not(feature = "cuda"))]
    {
        0
    }
}

/// Checks whether at least one CUDA GPU device is initialized and available.
#[must_use]
pub fn is_cuda_available() -> bool {
    get_cuda_device_count() > 0
}

#[cfg(feature = "cuda")]
pub struct CudaSearcher {
    dev: Arc<CudaDevice>,
    max_candidates: usize,
    d_results: CudaSlice<u64>,
    d_result_count: CudaSlice<u32>,
}

#[cfg(feature = "cuda")]
impl CudaSearcher {
    /// Creates a new `CudaSearcher` on default device 0.
    pub fn new() -> crate::error::Result<Self> {
        Self::new_with_device(0)
    }

    /// Creates a new `CudaSearcher` bound to the specified GPU device index.
    pub fn new_with_device(device_ordinal: usize) -> crate::error::Result<Self> {
        cudarc::driver::result::init().map_err(|e| {
            crate::error::ChimeraError::Cuda(format!("Failed to initialize CUDA driver: {}", e))
        })?;
        let device_count = cudarc::driver::result::device::get_count()
            .map_err(|e| {
                crate::error::ChimeraError::Cuda(format!(
                    "Failed to query CUDA device count: {}",
                    e
                ))
            })?
            .max(0) as usize;
        if device_ordinal >= device_count {
            return Err(crate::error::ChimeraError::Cuda(format!(
                "Invalid CUDA device ordinal {} (available devices: {})",
                device_ordinal, device_count
            )));
        }

        let dev = CudaDevice::new(device_ordinal).map_err(|e| {
            crate::error::ChimeraError::Cuda(format!(
                "Failed to initialize CUDA device {}: {}",
                device_ordinal, e
            ))
        })?;

        let ptx = compile_ptx(TIER0_KERNEL).map_err(|e| {
            crate::error::ChimeraError::Cuda(format!("Failed to compile CUDA kernel PTX: {}", e))
        })?;
        dev.load_ptx(ptx, "tier0", &["tier0_search"]).map_err(|e| {
            crate::error::ChimeraError::Cuda(format!(
                "Failed to load PTX into device {}: {}",
                device_ordinal, e
            ))
        })?;

        let max_candidates = 500_000;
        let d_results = dev.alloc_zeros::<u64>(max_candidates).map_err(|e| {
            crate::error::ChimeraError::Cuda(format!(
                "Failed to allocate results buffer on GPU {}: {}",
                device_ordinal, e
            ))
        })?;
        let d_result_count = dev.alloc_zeros::<u32>(1).map_err(|e| {
            crate::error::ChimeraError::Cuda(format!(
                "Failed to allocate count buffer on GPU {}: {}",
                device_ordinal, e
            ))
        })?;

        Ok(Self {
            dev,
            max_candidates,
            d_results,
            d_result_count,
        })
    }

    /// Executes the high-speed Tier-0 LCG and MEC kernel over `[start_seed, end_seed)`.
    #[allow(clippy::too_many_arguments)]
    pub fn scan_range(
        &mut self,
        start_seed: u64,
        end_seed: u64,
        salt: u64,
        chunk_range: u32,
        spacing: i32,
        block_offset: i32,
        max_dist_sq: f32,
        regions: [(i64, i64); 4],
        bounds: Option<crate::features::bounds::CoordinateBounds>,
    ) -> crate::error::Result<Vec<u64>> {
        let total_seeds = end_seed.saturating_sub(start_seed);
        if total_seeds == 0 {
            return Ok(Vec::new());
        }

        let check_bounds = u32::from(bounds.is_some());
        let b = bounds.unwrap_or(crate::features::bounds::CoordinateBounds {
            min_x: 0,
            max_x: 0,
            min_z: 0,
            max_z: 0,
        });

        // Reset GPU candidate count
        self.dev
            .htod_sync_copy_into(&[0u32], &mut self.d_result_count)
            .map_err(|e| {
                crate::error::ChimeraError::Cuda(format!(
                    "Failed to reset count buffer on GPU: {}",
                    e
                ))
            })?;

        let block_size = 256;
        let grid_size = ((total_seeds + block_size as u64 - 1) / block_size as u64) as u32;

        let f = self.dev.get_func("tier0", "tier0_search").ok_or_else(|| {
            crate::error::ChimeraError::Cuda("Kernel function tier0_search not loaded".into())
        })?;

        let cfg = LaunchConfig {
            grid_dim: (grid_size, 1, 1),
            block_dim: (block_size, 1, 1),
            shared_mem_bytes: 0,
        };

        let args = Tier0Args {
            start_seed,
            count: total_seeds,
            salt,
            chunk_range,
            spacing,
            block_offset,
            max_dist_sq,
            bounds_min_x: b.min_x as i32,
            bounds_max_x: b.max_x as i32,
            bounds_min_z: b.min_z as i32,
            bounds_max_z: b.max_z as i32,
            regions: regions.map(|(rx, rz)| [rx as i32, rz as i32]),
            max_candidates: self.max_candidates as u32,
            check_bounds,
        };

        unsafe {
            f.launch(cfg, (args, &mut self.d_results, &mut self.d_result_count))
                .map_err(|e| {
                    crate::error::ChimeraError::Cuda(format!("GPU Kernel Launch Failed: {:?}", e))
                })?;
        }

        let host_count_slice = self.dev.dtoh_sync_copy(&self.d_result_count).map_err(|e| {
            crate::error::ChimeraError::Cuda(format!("Failed to copy count from GPU: {}", e))
        })?;
        let host_count = host_count_slice[0] as usize;
        let count = host_count.min(self.max_candidates);

        if count == 0 {
            return Ok(Vec::new());
        }

        let mut host_results = vec![0u64; count];
        let valid_slice = self.d_results.slice(0..count);
        self.dev
            .dtoh_sync_copy_into(&valid_slice, &mut host_results)
            .map_err(|e| {
                crate::error::ChimeraError::Cuda(format!(
                    "Failed to copy candidates from GPU: {}",
                    e
                ))
            })?;

        Ok(host_results)
    }
}

#[cfg(not(feature = "cuda"))]
pub struct CudaSearcher;

#[cfg(not(feature = "cuda"))]
impl CudaSearcher {
    pub fn new() -> crate::error::Result<Self> {
        Err(crate::error::ChimeraError::Cuda(
            "CUDA support is not enabled in this build. Compile with --features cuda to enable GPU acceleration.".into(),
        ))
    }

    pub fn new_with_device(_device_ordinal: usize) -> crate::error::Result<Self> {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::geometry::AFK_RADIUS;
    use crate::features::structures::{get_structure_config, StructureKind};
    use crate::features::version::GameVersion;
    use crate::pipeline::tier0::{tier0_check_regions, QuadSearchConfig};

    #[test]
    fn test_tier0_args_abi_layout() {
        assert_eq!(std::mem::size_of::<Tier0Args>(), 96);
        assert_eq!(std::mem::align_of::<Tier0Args>(), 8);
    }

    #[test]
    fn test_cuda_kernel_matches_cpu_tier0_check_regions() {
        let origin_regions = [(-1i64, -1i64), (0, -1), (-1, 0), (0, 0)];
        for kind in [
            StructureKind::WitchHut,
            StructureKind::OceanMonument,
            StructureKind::AncientCity, // chunk_range = 16 (power of 2)
        ] {
            let sc = get_structure_config(kind, GameVersion::V1_21).unwrap();
            let max_afk_radius = 350.0;
            let cfg = QuadSearchConfig {
                structure: kind,
                regions: origin_regions,
                max_afk_radius,
                bounds: None,
                version: GameVersion::V1_21,
            };
            let args = Tier0Args {
                start_seed: 0,
                count: 1,
                salt: sc.salt,
                chunk_range: sc.chunk_range(),
                spacing: sc.spacing as i32,
                block_offset: sc.block_offset as i32,
                max_dist_sq: (max_afk_radius * 2.0).powi(2) as f32,
                bounds_min_x: 0,
                bounds_max_x: 0,
                bounds_min_z: 0,
                bounds_max_z: 0,
                regions: origin_regions.map(|(rx, rz)| [rx as i32, rz as i32]),
                max_candidates: 1,
                check_bounds: 0,
            };

            for seed48 in 0..5_000u64 {
                if tier0_check_regions(seed48, &origin_regions, &cfg).is_some() {
                    assert!(
                        simulate_tier0_kernel_seed(seed48, &args),
                        "CUDA kernel missed CPU-accepted {:?} seed48={}",
                        kind,
                        seed48
                    );
                }
            }
        }

        // Non-origin junction for verified Quad Witch Hut seed 875063645
        let non_origin = [(-1i64, 2i64), (0, 2), (-1, 3), (0, 3)];
        let sc = get_structure_config(StructureKind::WitchHut, GameVersion::V1_21).unwrap();
        let cfg = QuadSearchConfig {
            structure: StructureKind::WitchHut,
            regions: non_origin,
            max_afk_radius: AFK_RADIUS,
            bounds: None,
            version: GameVersion::V1_21,
        };
        let args = Tier0Args {
            start_seed: 0,
            count: 1,
            salt: sc.salt,
            chunk_range: sc.chunk_range(),
            spacing: sc.spacing as i32,
            block_offset: sc.block_offset as i32,
            max_dist_sq: (AFK_RADIUS * 2.0).powi(2) as f32,
            bounds_min_x: 0,
            bounds_max_x: 0,
            bounds_min_z: 0,
            bounds_max_z: 0,
            regions: non_origin.map(|(rx, rz)| [rx as i32, rz as i32]),
            max_candidates: 1,
            check_bounds: 0,
        };
        assert!(
            tier0_check_regions(875063645, &non_origin, &cfg).is_some(),
            "CPU tier0_check_regions must accept 875063645 on non-origin junction"
        );
        assert!(
            simulate_tier0_kernel_seed(875063645, &args),
            "CUDA kernel must accept 875063645 on non-origin junction"
        );
    }

    #[test]
    fn test_partition_seed_range() {
        let partitions = partition_seed_range(0, 100, 4);
        assert_eq!(partitions.len(), 4);
        assert_eq!(partitions[0], (0, 25));
        assert_eq!(partitions[1], (25, 50));
        assert_eq!(partitions[2], (50, 75));
        assert_eq!(partitions[3], (75, 100));
    }

    #[test]
    fn test_partition_seed_range_with_remainder() {
        let partitions = partition_seed_range(10, 21, 3);
        assert_eq!(partitions.len(), 3);
        assert_eq!(partitions[0], (10, 14)); // 4
        assert_eq!(partitions[1], (14, 18)); // 4
        assert_eq!(partitions[2], (18, 21)); // 3
        let total: u64 = partitions.iter().map(|(s, e)| e - s).sum();
        assert_eq!(total, 11);
    }

    #[test]
    fn test_partition_seed_range_edge_cases() {
        assert!(partition_seed_range(100, 100, 4).is_empty());
        assert!(partition_seed_range(100, 50, 4).is_empty());
        assert!(partition_seed_range(0, 10, 0).is_empty());
    }

    #[test]
    fn test_cuda_available_does_not_panic() {
        let _ = is_cuda_available();
        let _ = get_cuda_device_count();
    }
}
