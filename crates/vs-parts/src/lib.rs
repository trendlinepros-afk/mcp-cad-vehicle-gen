//! Parametric machine generators. Each family builds a [`vs_scene::Scene`]
//! through the [`vs_kernel::Kernel`] trait from typed, validated parameters.

pub mod builder;
pub mod excavator;

pub use builder::{srgb_to_linear, BuildError};
