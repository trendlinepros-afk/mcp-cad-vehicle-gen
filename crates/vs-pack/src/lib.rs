//! Dirt Digger machine packs from part-by-part machines.
//!
//! - [`spec`]: the project's `game` block (masses, controls, seat, lamps...).
//! - [`export`]: the pack (manifest, spec sheet, model, preview) and its
//!   side folder.
//! - [`check`]: the game's pack rules, as the modding kit's checker has them.
//! - [`hull`]: convex collision; [`cyl`]: real cylinders; [`tracks`].

pub mod check;
pub mod cyl;
pub mod draft;
pub mod export;
pub mod glb;
pub mod hull;
pub mod lod;
pub mod numbers;
pub mod spec;
pub mod textures;
pub mod tracks;
pub mod view;

pub use export::{export, missing, Exported, Missing};
pub use spec::{GameSpec, Kind, GAME_FILE};
