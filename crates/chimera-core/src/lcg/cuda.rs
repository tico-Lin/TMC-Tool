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
#[repr(C)]
#[derive(Clone, Copy, Debug)]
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
    pub check_bounds: bool,
    pub _pad: [u8; 3], // 4-byte alignment padding for bool
    pub max_candidates: u32,
}

#[cfg(feature = "cuda")]
unsafe impl cudarc::driver::DeviceRepr for Tier0Args {}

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

#[cfg(feature = "cuda")]
static PANIC_HOOK_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Returns the number of accessible CUDA-capable GPU devices.
///
/// Uses `CudaDevice::count()` which calls `cuDeviceGetCount` directly,
/// avoiding the buggy `CudaDevice::new()` path in cudarc 0.10.0 that
/// panics on invalid device ordinals.
#[must_use]
pub fn get_cuda_device_count() -> usize {
    #[cfg(feature = "cuda")]
    {
        // CudaDevice::count() internally calls result::init().unwrap(),
        // which panics if no CUDA driver is installed at all — catch that
        // and suppress the panic output.
        let _guard = PANIC_HOOK_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let prev_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let result = std::panic::catch_unwind(|| CudaDevice::count().unwrap_or(0).max(0) as usize);
        std::panic::set_hook(prev_hook);
        result.unwrap_or(0)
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
        // cudarc 0.10.0 has internal unwrap()s in CudaDevice::new() that can
        // panic on invalid devices. Temporarily suppress panic output and catch them.
        let result = {
            let _guard = PANIC_HOOK_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let prev_hook = std::panic::take_hook();
            std::panic::set_hook(Box::new(|_| {})); // silence panic messages
            let r = std::panic::catch_unwind(|| CudaDevice::new(device_ordinal));
            std::panic::set_hook(prev_hook); // restore the original hook
            r
        };

        let dev = result
            .map_err(|_| crate::error::ChimeraError::Cuda(
                format!("CUDA device {} caused a panic during initialization (possibly invalid ordinal)", device_ordinal)
            ))?
            .map_err(|e| crate::error::ChimeraError::Cuda(format!("Failed to initialize CUDA device {}: {}", device_ordinal, e)))?;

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
    pub fn scan_range(
        &mut self,
        start_seed: u64,
        end_seed: u64,
        salt: u64,
        chunk_range: u32,
        spacing: i32,
        block_offset: i32,
        max_dist_sq: f32,
        bounds: Option<crate::features::bounds::CoordinateBounds>,
    ) -> crate::error::Result<Vec<u64>> {
        let total_seeds = end_seed.saturating_sub(start_seed);
        if total_seeds == 0 {
            return Ok(Vec::new());
        }

        let check_bounds = bounds.is_some();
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
            check_bounds,
            _pad: [0; 3],
            max_candidates: self.max_candidates as u32,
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
