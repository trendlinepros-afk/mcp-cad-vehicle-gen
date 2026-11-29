//! Vehicle Studio's texture pipeline, all our own code:
//! - `unwrap`: automatic UV layout per surface,
//! - `library`: searchable online CC0 texture libraries (ambientCG, Poly
//!   Haven), downloaded and cached automatically,
//! - `bake`: per-texel geometry (occlusion, edges, seams) and layered,
//!   weathered materials (`materials`) written to colour/normal/ORM maps.

pub mod bake;
pub mod bvh;
pub mod library;
pub mod materials;
pub mod noise;
pub mod unwrap;

use vs_scene::texture::TextureSet;
use vs_scene::Scene;

/// Turn a freshly built scene into the one the app shows and bakes: the
/// texture step's settings applied, every surface unwrapped.
pub fn prepare(scene: &mut Scene, texture: Option<&TextureSet>) {
    prepare_with(scene, texture, &unwrap::Options::default());
}

/// `prepare` with a different texel budget (tests use a small one).
pub fn prepare_with(scene: &mut Scene, texture: Option<&TextureSet>, opts: &unwrap::Options) {
    if let Some(t) = texture {
        t.apply(scene);
    }
    unwrap::unwrap_scene(scene, opts);
}

/// The library texture chosen for each material in the texture step.
pub fn choices(texture: Option<&TextureSet>) -> bake::Choices {
    texture
        .map(|t| {
            t.materials
                .iter()
                .filter_map(|m| m.library.clone().map(|l| (m.name.clone(), l)))
                .collect()
        })
        .unwrap_or_default()
}
