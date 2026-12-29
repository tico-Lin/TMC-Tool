//! Error types for `chimera-core`.

use thiserror::Error;

/// Top-level error enum for the chimera-core engine.
#[derive(Debug, Error)]
pub enum ChimeraError {
    /// A caller-supplied bound was zero or out of range.
    #[error("invalid bound for nextInt: {0} (must be ≥ 1)")]
    InvalidBound(u32),

    /// Internal invariant violated — indicates a bug.
    #[error("internal engine error: {0}")]
    Internal(String),

    /// CUDA hardware acceleration error.
    #[error("CUDA error: {0}")]
    Cuda(String),
}

/// Convenience alias.
pub type Result<T> = std::result::Result<T, ChimeraError>;
