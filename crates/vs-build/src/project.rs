//! Project-level pipeline shared by the app and the MCP server: build the
//! model, apply the texture step, unwrap, bake maps, export.

use std::path::{Path, PathBuf};

use vs_parts::Machine;
use vs_project::{Project, MACHINE_FILE, TEXTURE_FILE};
use vs_scene::texture::TextureSet;
use vs_scene::Scene;
use vs_texture::bake::{self, Index};
use vs_texture::library::Library;

use crate::Worker;

/// Baked maps live here inside the project.
pub const TEXTURES_DIR: &str = "textures";

pub fn textures_dir(project: &Path) -> PathBuf {
    project.join(TEXTURES_DIR)
}

/// The texture choices, with the texture source folded in so that
/// switching between own and library textures makes the bake stale.
fn choices(tex: Option<&TextureSet>) -> bake::Choices {
    let mut c = vs_texture::choices(tex);
    if tex.is_some_and(|t| t.textures == vs_scene::texture::TextureSource::Library) {
        c.insert("\u{0}textures".into(), "library".into());
    }
    c
}

pub fn texture_set(project: &Path) -> Option<TextureSet> {
    vs_project::read_json(&project.join(TEXTURE_FILE)).ok()
}

pub fn machine(project: &Path) -> Result<Machine, String> {
    let file = project.join(MACHINE_FILE);
    if !file.is_file() {
        return Err("No model yet: build it first.".into());
    }
    vs_project::read_json(&file).map_err(|e| e.to_string())
}

/// A built, textured, unwrapped scene and how it was built.
pub struct Prepared {
    pub scene: Scene,
    pub kernel: String,
    pub hash: String,
    /// The bake index, when its maps match this scene.
    pub baked: Option<Index>,
}

/// Build `machine` and prepare it the way the project shows it.
pub fn prepare(worker: &mut Worker, project: &Path, machine: &Machine) -> Result<Prepared, String> {
    let built = worker.build(machine)?;
    let mut scene: Scene = serde_json::from_str(&built.scene_json).map_err(|e| e.to_string())?;
    let tex = texture_set(project);
    vs_texture::prepare(&mut scene, tex.as_ref());
    let hash = bake::scene_hash(&scene, &choices(tex.as_ref()));
    let baked = bake::load_index(&textures_dir(project)).filter(|i| i.scene_hash == hash);
    Ok(Prepared {
        scene,
        kernel: built.kernel,
        hash,
        baked,
    })
}

/// Bake the project's maps (minutes for a big machine). Saves them in the
/// project's `textures/` folder and returns the index.
pub fn bake(
    worker: &mut Worker,
    project: &Path,
    library: &Library,
    progress: &(dyn Fn(f32, &str) + Sync),
) -> Result<Index, String> {
    let m = machine(project)?;
    let p = prepare(worker, project, &m)?;
    let tex = texture_set(project);
    let choices = choices(tex.as_ref());
    // Own textures only (the default): nothing downloaded.
    let lib = tex
        .as_ref()
        .is_some_and(|t| t.textures == vs_scene::texture::TextureSource::Library)
        .then_some(library);
    let (baked, index) = bake::bake(&p.scene, &choices, lib, progress);
    bake::save(&textures_dir(project), &baked, &index)?;
    if let Ok(mut proj) = Project::open(project) {
        let _ = proj.touch();
    }
    Ok(index)
}

/// One surface's maps for a textured game pack (RGBA8, `size` square).
pub struct LayerMaps {
    pub size: u32,
    /// sRGB albedo: clean, with wear only, with dirt only.
    pub base: Vec<u8>,
    pub wear: Vec<u8>,
    pub dirt: Vec<u8>,
    /// The clean bake's normal (OpenGL) and occlusion/roughness/metal.
    pub normal: Vec<u8>,
    pub orm: Vec<u8>,
}

/// Baked maps per texture key, and each (node, surface)'s key.
pub type LayerBake = (
    std::collections::HashMap<u64, LayerMaps>,
    std::collections::HashMap<(usize, usize), u64>,
);

/// Bake the project's prepared `scene` three times for a game pack's
/// layers: clean (new, no weathering) for the base, then with only wear
/// (chips, rust, streaks) and only dirt (dust, mud) at the project's
/// condition. Own textures unless the project allows the library.
pub fn bake_layers(
    project: &Path,
    scene: &Scene,
    library: &Library,
    progress: &(dyn Fn(f32, &str) + Sync),
) -> LayerBake {
    let tex = texture_set(project);
    let choices = choices(tex.as_ref());
    let lib = tex
        .as_ref()
        .is_some_and(|t| t.textures == vs_scene::texture::TextureSource::Library)
        .then_some(library);
    let variant = |f: &dyn Fn(&mut vs_scene::Layers), clean: bool| {
        let mut s = scene.clone();
        if clean {
            s.condition = 0.0;
        }
        for m in &mut s.materials {
            f(&mut m.layers);
        }
        s
    };
    let clean = variant(
        &|l| {
            *l = vs_scene::Layers {
                chips: 0.0,
                rust: 0.0,
                dust: 0.0,
                mud: 0.0,
                fade: 0.0,
                streaks: 0.0,
            }
        },
        true,
    );
    let wear = variant(
        // Chips, rust and streaks; not the overall fade (the game ages
        // paint itself, and a uniform fade would cover whole panels).
        &|l| {
            l.dust = 0.0;
            l.mud = 0.0;
            l.fade = 0.0;
        },
        false,
    );
    let dirt = variant(
        &|l| {
            l.chips = 0.0;
            l.rust = 0.0;
            l.fade = 0.0;
            l.streaks = 0.0;
        },
        false,
    );
    let (c, index) = bake::bake(&clean, &choices, lib, &|f, m| progress(f / 3.0, m));
    let (w, _) = bake::bake(&wear, &choices, lib, &|f, m| progress((1.0 + f) / 3.0, m));
    let (d, _) = bake::bake(&dirt, &choices, lib, &|f, m| progress((2.0 + f) / 3.0, m));
    let mut wear_of: std::collections::HashMap<u64, Vec<u8>> =
        w.into_iter().map(|b| (b.key, b.albedo)).collect();
    let mut dirt_of: std::collections::HashMap<u64, Vec<u8>> =
        d.into_iter().map(|b| (b.key, b.albedo)).collect();
    let maps = c
        .into_iter()
        .map(|b| {
            let wear = wear_of.remove(&b.key).unwrap_or_else(|| b.albedo.clone());
            let dirt = dirt_of.remove(&b.key).unwrap_or_else(|| b.albedo.clone());
            (
                b.key,
                LayerMaps {
                    size: b.size,
                    base: b.albedo,
                    wear,
                    dirt,
                    normal: b.normal,
                    orm: b.orm,
                },
            )
        })
        .collect();
    let key_of = index
        .entries
        .iter()
        .filter_map(|e| Some(((e.node, e.surface), u64::from_str_radix(&e.key, 16).ok()?)))
        .collect();
    (maps, key_of)
}

/// Read one baked map file (`<key>_<albedo|normal|orm>.png`).
pub fn read_map(project: &Path, key: &str, kind: &str) -> Result<Vec<u8>, String> {
    if !key.chars().all(|c| c.is_ascii_hexdigit())
        || key.len() != 16
        || !["albedo", "normal", "orm"].contains(&kind)
    {
        return Err("bad map name".into());
    }
    std::fs::read(textures_dir(project).join(format!("{key}_{kind}.png")))
        .map_err(|e| e.to_string())
}

/// Export the model as .glb (with baked maps when they're current) into
/// the project's `exports/` folder. Returns the file path.
pub fn export_glb(worker: &mut Worker, project: &Path, file_stem: &str) -> Result<PathBuf, String> {
    let m = machine(project)?;
    let p = prepare(worker, project, &m)?;
    let index = p.baked.clone();
    let lookup = |node: usize, surface: usize| -> Option<(String, vs_export::MapFiles)> {
        let e = index
            .as_ref()?
            .entries
            .iter()
            .find(|e| e.node == node && e.surface == surface)?;
        Some((
            e.key.clone(),
            vs_export::MapFiles {
                albedo: read_map(project, &e.key, "albedo").ok()?,
                normal: read_map(project, &e.key, "normal").ok()?,
                orm: read_map(project, &e.key, "orm").ok()?,
            },
        ))
    };
    let bytes = vs_export::glb(&p.scene, &lookup);
    let dir = project.join("exports");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stem: String = file_stem
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let path = dir.join(format!(
        "{}.glb",
        if stem.is_empty() { "machine" } else { &stem }
    ));
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(path)
}
