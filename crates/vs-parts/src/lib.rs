//! Parametric machine generators. Each family builds a [`vs_scene::Scene`]
//! through the [`vs_kernel::Kernel`] trait from typed, validated parameters.

pub mod builder;
pub mod custom;
mod decal;
pub mod details;
pub mod excavator;
pub mod generators;
pub mod interior;
mod kit;
pub mod pieces;
pub mod pieces_adt;
pub mod pieces_arm;
pub mod pieces_body;
pub mod pieces_dozer;
pub mod pieces_haul;
pub mod pieces_loader;
pub mod pieces_under;
pub mod pieces_wash;
pub mod profile;
pub mod smooth;

pub use builder::{srgb_to_linear, BuildError};

use serde::{Deserialize, Serialize};
use vs_kernel::Kernel;
use vs_scene::Scene;

/// A parametric machine: which generator family, with its parameters.
/// This is what a project's `machine.json` holds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "family", rename_all = "snake_case")]
pub enum Machine {
    Excavator {
        params: excavator::Params,
    },
    /// Any equipment assembled from CAD parts (generator sets, pumps, ...).
    Custom {
        params: custom::CustomMachine,
    },
}

impl Machine {
    pub fn build<K: Kernel>(&self, k: &mut K) -> Result<Scene, BuildError> {
        match self {
            Machine::Excavator { params } => excavator::build(k, params),
            Machine::Custom { params } => custom::build(k, params),
        }
    }
}
