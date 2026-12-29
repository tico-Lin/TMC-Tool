//! Java LCG module root.
pub mod advance;
pub mod constants;
pub mod core;
pub mod cuda;
pub mod simd;
pub mod structure;

pub use constants::LcgConstants;
pub use core::JavaRng;
