//! Java LCG module root.
pub mod advance;
pub mod constants;
pub mod core;
pub mod simd;
pub mod structure;
pub mod cuda;

pub use constants::LcgConstants;
pub use core::JavaRng;
