//! Seeing a pack the way the game does: its model read back from the
//! exported file, with each body's collision shapes drawn solid over a
//! ghost of the model.

use glam::Vec3;
use serde_json::Value;
use vs_scene::{Finish, Joint, Material, MeshData, Node, Scene, Surface};

/// File axes (y up, z forward) back to the Studio's (x forward, z up).
fn studio(p: [f32; 3]) -> [f32; 3] {
    [p[2], p[0], p[1]]
}

fn accessor<'a>(json: &Value, bin: &'a [u8], i: usize) -> Option<(&'a [u8], usize, u64)> {
    let a = &json["accessors"][i];
    let v = &json["bufferViews"][a["bufferView"].as_u64()? as usize];
    let off = v["byteOffset"].as_u64().unwrap_or(0) as usize
        + a["byteOffset"].as_u64().unwrap_or(0) as usize;
    let count = a["count"].as_u64()? as usize;
    Some((bin.get(off..)?, count, a["componentType"].as_u64()?))
}

fn floats3(json: &Value, bin: &[u8], i: usize) -> Option<Vec<[f32; 3]>> {
    let (b, n, _) = accessor(json, bin, i)?;
    (0..n)
        .map(|k| {
            let f = |j: usize| {
                let s = (k * 3 + j) * 4;
                Some(f32::from_le_bytes(b.get(s..s + 4)?.try_into().ok()?))
            };
            Some([f(0)?, f(1)?, f(2)?])
        })
        .collect()
}

fn indices(json: &Value, bin: &[u8], i: usize) -> Option<Vec<u32>> {
    let (b, n, kind) = accessor(json, bin, i)?;
    (0..n)
        .map(|k| match kind {
            5125 => Some(u32::from_le_bytes(
                b.get(k * 4..k * 4 + 4)?.try_into().ok()?,
            )),
            5123 => Some(u16::from_le_bytes(b.get(k * 2..k * 2 + 2)?.try_into().ok()?) as u32),
            _ => Some(*b.get(k)? as u32),
        })
        .collect()
}

/// Flat-shaded triangles (each its own three corners). `convex`: every
/// face is turned to face away from the middle (collision hulls).
fn flat(pos: &[[f32; 3]], idx: &[u32], convex: bool) -> MeshData {
    let mut m = MeshData::default();
    let mid = pos.iter().map(|p| Vec3::from(*p)).sum::<Vec3>() / pos.len().max(1) as f32;
    for t in idx.chunks_exact(3) {
        let [a, mut b, mut c] = [0, 1, 2].map(|k| Vec3::from(pos[t[k] as usize]));
        let mut n = (b - a).cross(c - a).normalize_or_zero();
        if convex && n.dot((a + b + c) / 3.0 - mid) < 0.0 {
            std::mem::swap(&mut b, &mut c);
            n = -n;
        }
        let n = n.to_array();
        for p in [a, b, c] {
            m.indices.push(m.positions.len() as u32);
            m.positions.push(p.to_array());
            m.normals.push(n);
        }
    }
    m
}

const PALETTE: [[f32; 3]; 8] = [
    [0.85, 0.2, 0.15],
    [0.15, 0.55, 0.9],
    [0.2, 0.75, 0.3],
    [0.95, 0.65, 0.1],
    [0.6, 0.3, 0.85],
    [0.1, 0.75, 0.75],
    [0.9, 0.35, 0.6],
    [0.55, 0.55, 0.2],
];

/// The pack's model as a scene: collision shapes in a colour per body,
/// the drawn model as a faint ghost behind them. Also how many collision
/// shapes each body has.
pub fn collision_scene(zip: &[u8]) -> Result<(Scene, Vec<(String, usize)>), String> {
    let files = crate::export::files(zip);
    let glb = files
        .iter()
        .find(|(n, _)| n.starts_with("meshes/") && n.ends_with(".glb"))
        .ok_or("the pack has no model")?;
    let (json, bin) = crate::glb::read(&glb.1).ok_or("the model can't be read")?;
    let nodes = json["nodes"].as_array().cloned().unwrap_or_default();
    // Parents and world positions (bodies are unrotated).
    let mut parent = vec![None; nodes.len()];
    for (i, n) in nodes.iter().enumerate() {
        for c in n["children"].as_array().into_iter().flatten() {
            if let Some(c) = c.as_u64() {
                parent[c as usize] = Some(i);
            }
        }
    }
    let world = |mut i: usize| {
        let mut t = Vec3::ZERO;
        loop {
            if let Some(a) = nodes[i]["translation"].as_array() {
                t += Vec3::new(
                    a[0].as_f64().unwrap_or(0.0) as f32,
                    a[1].as_f64().unwrap_or(0.0) as f32,
                    a[2].as_f64().unwrap_or(0.0) as f32,
                );
            }
            match parent[i] {
                Some(p) => i = p,
                None => return t,
            }
        }
    };
    let mut scene = Scene {
        materials: vec![Material {
            name: "ghost".into(),
            base_color: [0.6, 0.62, 0.65],
            roughness: 0.6,
            metallic: 0.0,
            wear: 0.0,
            opacity: 0.18,
            finish: Finish::Glass,
            layers: Default::default(),
            emissive: 0.0,
        }],
        condition: 0.0,
        ..Default::default()
    };
    let mut colour_of: Vec<(String, usize)> = Vec::new();
    let mut counts: Vec<(String, usize)> = Vec::new();
    for (i, n) in nodes.iter().enumerate() {
        let Some(mesh) = n["mesh"].as_u64() else {
            continue;
        };
        let name = n["name"].as_str().unwrap_or("");
        let at = world(i);
        let ucx = name
            .strip_prefix("UCX_")
            .map(|s| s.rsplit_once('_').map_or(s, |x| x.0).to_string());
        let material = match &ucx {
            Some(body) => {
                match colour_of.iter().find(|(b, _)| b == body) {
                    Some(&(_, m)) => m,
                    None => {
                        let c = PALETTE[colour_of.len() % PALETTE.len()];
                        scene.materials.push(Material {
                            name: format!("collision {body}"),
                            base_color: c,
                            roughness: 1.0,
                            metallic: 0.0,
                            wear: 0.0,
                            opacity: 1.0,
                            // Matte, so broad flat faces don't wash out in the sky's reflection.
                            finish: Finish::Rubber,
                            layers: Default::default(),
                            emissive: 0.0,
                        });
                        colour_of.push((body.clone(), scene.materials.len() - 1));
                        scene.materials.len() - 1
                    }
                }
            }
            None => 0,
        };
        if let Some(body) = &ucx {
            match counts.iter_mut().find(|(b, _)| b == body) {
                Some(c) => c.1 += 1,
                None => counts.push((body.clone(), 1)),
            }
        }
        let mut surfaces = Vec::new();
        for prim in json["meshes"][mesh as usize]["primitives"]
            .as_array()
            .into_iter()
            .flatten()
        {
            let (Some(pa), Some(ia)) = (
                prim["attributes"]["POSITION"].as_u64(),
                prim["indices"].as_u64(),
            ) else {
                continue;
            };
            let (Some(pos), Some(idx)) = (
                floats3(&json, bin, pa as usize),
                indices(&json, bin, ia as usize),
            ) else {
                continue;
            };
            let mut pos: Vec<[f32; 3]> = pos
                .iter()
                .map(|p| studio((Vec3::from(*p) + at).to_array()))
                .collect();
            if ucx.is_some() && !pos.is_empty() {
                // Grown 3 mm (for the picture only) so a shape lying on the
                // model's own faces shows in front of the ghost.
                let c = pos.iter().map(|p| Vec3::from(*p)).sum::<Vec3>() / pos.len() as f32;
                for p in &mut pos {
                    let v = Vec3::from(*p);
                    *p = (v + (v - c).normalize_or_zero() * 0.003).to_array();
                }
            }
            surfaces.push(Surface {
                material,
                mesh: flat(&pos, &idx, ucx.is_some()),
                texture_size: 0,
            });
        }
        scene.nodes.push(Node {
            name: name.to_string(),
            parent: None,
            origin: [0.0; 3],
            joint: Joint::Fixed,
            surfaces,
        });
    }
    if counts.is_empty() {
        return Err("the pack has no collision shapes".into());
    }
    // With every hinge at 0 an arm can hang below the ground: lift the
    // view so nothing is hidden under it.
    let low = scene
        .nodes
        .iter()
        .flat_map(|n| &n.surfaces)
        .flat_map(|s| &s.mesh.positions)
        .map(|p| p[2])
        .fold(f32::MAX, f32::min);
    if low < 0.0 {
        for n in &mut scene.nodes {
            n.origin[2] -= low;
        }
    }
    Ok((scene, counts))
}

/// A model file (pack model or a level of detail) as a scene in its own
/// flat colours, collision left out: for checking LODs by eye.
pub fn model_scene(glb: &[u8]) -> Result<Scene, String> {
    let (json, bin) = crate::glb::read(glb).ok_or("the model can't be read")?;
    let nodes = json["nodes"].as_array().cloned().unwrap_or_default();
    let mut parent = vec![None; nodes.len()];
    for (i, n) in nodes.iter().enumerate() {
        for c in n["children"].as_array().into_iter().flatten() {
            if let Some(c) = c.as_u64() {
                parent[c as usize] = Some(i);
            }
        }
    }
    let world = |mut i: usize| {
        let mut t = Vec3::ZERO;
        loop {
            if let Some(a) = nodes[i]["translation"].as_array() {
                t += Vec3::new(
                    a[0].as_f64().unwrap_or(0.0) as f32,
                    a[1].as_f64().unwrap_or(0.0) as f32,
                    a[2].as_f64().unwrap_or(0.0) as f32,
                );
            }
            match parent[i] {
                Some(p) => i = p,
                None => return t,
            }
        }
    };
    let mut scene = Scene {
        condition: 0.0,
        ..Default::default()
    };
    for m in json["materials"].as_array().into_iter().flatten() {
        let pbr = &m["pbrMetallicRoughness"];
        let c = |k: usize| pbr["baseColorFactor"][k].as_f64().unwrap_or(0.7) as f32;
        scene.materials.push(Material {
            name: m["name"].as_str().unwrap_or("").to_string(),
            base_color: [c(0), c(1), c(2)],
            roughness: pbr["roughnessFactor"].as_f64().unwrap_or(0.6) as f32,
            metallic: pbr["metallicFactor"].as_f64().unwrap_or(0.0) as f32,
            wear: 0.0,
            opacity: 1.0,
            finish: Finish::Paint,
            layers: Default::default(),
            emissive: 0.0,
        });
    }
    if scene.materials.is_empty() {
        return Err("the model has no materials".into());
    }
    for (i, n) in nodes.iter().enumerate() {
        let name = n["name"].as_str().unwrap_or("");
        let Some(mesh) = n["mesh"].as_u64().filter(|_| !name.starts_with("UCX_")) else {
            continue;
        };
        let at = world(i);
        let mut surfaces = Vec::new();
        for prim in json["meshes"][mesh as usize]["primitives"]
            .as_array()
            .into_iter()
            .flatten()
        {
            let (Some(pa), Some(ia)) = (
                prim["attributes"]["POSITION"].as_u64(),
                prim["indices"].as_u64(),
            ) else {
                continue;
            };
            let (Some(pos), Some(idx)) = (
                floats3(&json, bin, pa as usize),
                indices(&json, bin, ia as usize),
            ) else {
                continue;
            };
            let pos: Vec<[f32; 3]> = pos
                .iter()
                .map(|p| studio((Vec3::from(*p) + at).to_array()))
                .collect();
            surfaces.push(Surface {
                material: prim["material"].as_u64().unwrap_or(0) as usize,
                mesh: flat(&pos, &idx, false),
                texture_size: 0,
            });
        }
        scene.nodes.push(Node {
            name: name.to_string(),
            parent: None,
            origin: [0.0; 3],
            joint: Joint::Fixed,
            surfaces,
        });
    }
    Ok(scene)
}
