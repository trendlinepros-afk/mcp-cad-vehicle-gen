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

/// Makers' names in what an exported model shows: its file name and the
/// names of its parts and materials. `marks` is the project's own make and
/// model. (The .glb holds no other text; its pictures are the app's baked
/// maps. Whole-file scanning would trip over random bytes and numbers.)
fn brand_names(scene: &Scene, marks: &[String]) -> Vec<String> {
    let mut out: Vec<String> = scene
        .nodes
        .iter()
        .map(|n| ("part", &n.name))
        .chain(scene.materials.iter().map(|m| ("material", &m.name)))
        .filter_map(|(kind, name)| {
            brand_in(name, marks).map(|w| format!("{kind} `{name}` has the name `{w}`"))
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

/// The maker's name or the project's make or model in `text`, if any.
fn brand_in(text: &str, marks: &[String]) -> Option<String> {
    // `cat_320-boom` and `CAT 320 boom` read the same.
    let plain = |s: &str| {
        s.to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    };
    let low = plain(text);
    let is_word = |w: &str| low.split(' ').any(|token| token == w);
    vs_pack::export::MAKERS
        .iter()
        .find(|w| is_word(w))
        .map(|w| w.to_string())
        .or_else(|| {
            marks
                .iter()
                .map(|m| plain(m))
                // A short one ("cat", "20") only as a word of its own, or
                // it would be found inside "location" and "bolt_120".
                .find(|m| match m.chars().count() {
                    0 | 1 => false,
                    2 | 3 => is_word(m),
                    _ => low.contains(m.as_str()),
                })
        })
}

/// Export the model as .glb (with baked maps when they're current) into
/// the project's `exports/` folder. Returns the file path. Refused while a
/// part or material carries a maker's name; a file name that would have one
/// (from the project's name) becomes plain `machine.glb`. Only the model and
/// its baked maps go in: never the project's photos.
pub fn export_glb(worker: &mut Worker, project: &Path, file_stem: &str) -> Result<PathBuf, String> {
    let m = machine(project)?;
    let p = prepare(worker, project, &m)?;
    let marks: Vec<String> = Project::open(project)
        .map(|p| [p.meta.make, p.meta.model].into_iter().flatten().collect())
        .unwrap_or_default();
    let brands = brand_names(&p.scene, &marks);
    if !brands.is_empty() {
        return Err(format!(
            "Not exported: exports must be free of makers' names. Rename these first:\n- {}",
            brands.join("\n- ")
        ));
    }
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
        if stem.is_empty() || brand_in(&stem, &marks).is_some() {
            "machine"
        } else {
            &stem
        }
    ));
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vs_project::MachineClass;

    #[test]
    fn finds_makers_and_the_projects_own_names() {
        let marks = vec!["Acme".to_string(), "X 20".into(), "CAT".into()];
        for bad in [
            "Komatsu_boom",
            "acme yellow",
            "decal_x-20",
            "cat_grille",
            "stick (VOLVO)",
        ] {
            assert!(brand_in(bad, &marks).is_some(), "{bad}");
        }
        for good in ["catwalk", "location_bracket", "bolt_120", "category", "ram"] {
            assert_eq!(brand_in(good, &marks), None, "{good}");
        }
    }

    fn machine(part: &str) -> Machine {
        serde_json::from_value(serde_json::json!({ "family": "custom", "params": {
            "materials": [{ "name": "paint", "color": [0.9, 0.7, 0.1] }],
            "parts": [{ "name": part, "shape": { "type": "box", "size": [1.0, 1.0, 1.0] },
                        "position": [0, 0, 0.5], "material": "paint" }]
        }}))
        .unwrap()
    }

    #[test]
    fn export_is_brand_free_and_holds_no_photos() {
        let root = std::env::temp_dir().join(format!("vs-export-brand-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut p = Project::create(&root, "Acme X20 digger", MachineClass::Excavator).unwrap();
        p.set_identity("Acme", "X20", "").unwrap();
        // A reference photo with bytes to look for in the export.
        let photo = b"\x89PNG-reference-photo-of-the-real-machine";
        std::fs::create_dir_all(p.path.join("photos")).unwrap();
        std::fs::write(p.path.join("photos/ref.png"), photo).unwrap();
        let mut w = Worker::new(None);
        let save = |m: &Machine| vs_project::write_json(&p.path.join(MACHINE_FILE), m).unwrap();
        let stem = vs_project::slugify(&p.meta.name);

        for bad in ["Komatsu_boom", "acme_badge"] {
            save(&machine(bad));
            let e = export_glb(&mut w, &p.path, &stem).unwrap_err();
            assert!(e.contains(bad), "{e}");
        }
        let written = std::fs::read_dir(p.path.join("exports")).map_or(0, |d| d.count());
        assert_eq!(written, 0, "nothing written");

        save(&machine("boom"));
        let out = export_glb(&mut w, &p.path, &stem).unwrap();
        // The project's name has the maker in it: not in the file name.
        assert_eq!(out.file_name().unwrap(), "machine.glb");
        let bytes = std::fs::read(&out).unwrap();
        assert!(!bytes.windows(photo.len()).any(|w| w == photo));
        let doc = vs_export::read_json(&bytes).unwrap();
        assert!(doc.get("images").is_none(), "no pictures without a bake");
        let named = export_glb(&mut w, &p.path, "pump-skid").unwrap();
        assert_eq!(named.file_name().unwrap(), "pump-skid.glb");
        let _ = std::fs::remove_dir_all(&root);
    }
}
