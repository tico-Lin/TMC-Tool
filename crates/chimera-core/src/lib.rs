#![allow(missing_docs)]
#![allow(dead_code)]
#![allow(unexpected_cfgs)]
#![allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    unsafe_op_in_unsafe_fn
)]
#![allow(
    clippy::inline_always,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::module_name_repetitions,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
)]

pub mod features;
pub mod pipeline;
pub mod error;
pub mod lcg;
pub mod ipc;

pub use error::{ChimeraError, Result};
pub use lcg::JavaRng;

