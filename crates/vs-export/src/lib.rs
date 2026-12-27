//! glTF 2.0 binary export (.glb), imported natively by Unreal Engine 5.
//!
//! - One glTF node per scene node, in the default pose, with pivots on the
//!   hinge pins; joint limits and axes go in each node's `extras` so the
//!   game can rig them.
//! - Z-up metres converted to glTF's Y-up with one root rotation.
//! - Baked maps embedded as PNG: base colour, normal (OpenGL convention, as
//!   glTF expects), and one ORM image serving occlusion (R) and
//!   metallic-roughness (G roughness, B metal), exactly glTF's layout.

use std::collections::HashMap;

use glam::{Mat4, Quat};
use serde_json::{json, Value};
use vs_scene::{Joint, MeshData, Scene};

/// PNG files for one baked texture set.
pub struct MapFiles {
    pub albedo: Vec<u8>,
    pub normal: Vec<u8>,
    pub orm: Vec<u8>,
}

#[derive(Default)]
struct Builder {
    bin: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl Builder {
    fn align(&mut self) {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
    }

    fn view(&mut self, bytes: &[u8], target: Option<u32>) -> usize {
        self.align();
        let offset = self.bin.len();
        self.bin.extend_from_slice(bytes);
        let mut v = json!({ "buffer": 0, "byteOffset": offset, "byteLength": bytes.len() });
        if let Some(t) = target {
            v["target"] = json!(t);
        }
        self.views.push(v);
        self.views.len() - 1
    }

    fn floats(&mut self, data: &[f32], comps: usize, ty: &str, minmax: bool) -> usize {
        let bytes: Vec<u8> = data.iter().flat_map(|f| f.to_le_bytes()).collect();
        let view = self.view(&bytes, Some(34962));
        let mut a = json!({ "bufferView": view, "componentType": 5126, "count": data.len() / comps, "type": ty });
        if minmax && !data.is_empty() {
            let mut lo = vec![f32::MAX; comps];
            let mut hi = vec![f32::MIN; comps];
            for c in data.chunks_exact(comps) {
                for k in 0..comps {
                    lo[k] = lo[k].min(c[k]);
                    hi[k] = hi[k].max(c[k]);
                }
            }
            a["min"] = json!(lo);
            a["max"] = json!(hi);
        }
        self.accessors.push(a);
        self.accessors.len() - 1
    }

    fn indices(&mut self, data: &[u32]) -> usize {
        let bytes: Vec<u8> = data.iter().flat_map(|i| i.to_le_bytes()).collect();
        let view = self.view(&bytes, Some(34963));
        self.accessors.push(json!({ "bufferView": view, "componentType": 5125, "count": data.len(), "type": "SCALAR" }));
        self.accessors.len() - 1
    }
}

fn joint_extras(j: &Joint, scene: &Scene) -> Value {
    match j {
        Joint::Fixed => json!({ "joint": "fixed" }),
        Joint::Revolute {
            axis,
            min,
            max,
            default,
        } => json!({
            "joint": "revolute", "axis_z_up": axis, "min_rad": min, "max_rad": max, "default_rad": default
        }),
        Joint::Drive { min, max, default } => {
            json!({ "joint": "drive", "min": min, "max": max, "default": default })
        }
        Joint::Spin { drive, axis, ratio } => {
            json!({ "joint": "spin", "drive": scene.nodes[*drive].name, "axis_z_up": axis, "ratio": ratio })
        }
        Joint::Aim { target, point, pin } => {
            json!({ "joint": "aim", "target": scene.nodes[*target].name, "point": point, "pin": pin })
        }
        Joint::AimY { target, point } => {
            json!({ "joint": "aim_y", "target": scene.nodes[*target].name, "point": point })
        }
        Joint::OnPath {
            path,
            drive,
            offset,
        } => {
            json!({ "joint": "on_path", "path": path, "drive": scene.nodes[*drive].name, "offset": offset })
        }
        Joint::Reach {
            target,
            point,
            length,
            reach,
            flip,
        } => json!({
            "joint": "reach", "target": scene.nodes[*target].name, "point": point, "length": length, "reach": reach, "flip": flip
        }),
    }
}

/// Build a .glb. `maps(node, surface)` gives the baked maps' texture key
/// and PNGs for a surface, if it was baked.
pub fn glb(scene: &Scene, maps: &dyn Fn(usize, usize) -> Option<(String, MapFiles)>) -> Vec<u8> {
    let pose = scene.default_pose();
    let world = scene.world_transforms(&pose);
    let mut b = Builder::default();
    let mut images: Vec<Value> = Vec::new();
    let mut textures: Vec<Value> = Vec::new();
    let mut materials: Vec<Value> = Vec::new();
    let mut plain: HashMap<usize, usize> = HashMap::new();
    let mut baked: HashMap<String, usize> = HashMap::new();

    let mut image = |b: &mut Builder, png: &[u8]| -> usize {
        let view = b.view(png, None);
        images.push(json!({ "bufferView": view, "mimeType": "image/png" }));
        textures.push(json!({ "source": images.len() - 1, "sampler": 0 }));
        textures.len() - 1
    };

    let mut material_for = |b: &mut Builder, node: usize, si: usize, mat: usize| -> usize {
        let m = &scene.materials[mat];
        let blend = m.opacity < 0.999;
        if let Some((key, files)) = maps(node, si) {
            if let Some(&i) = baked.get(&key) {
                return i;
            }
            let (a, n, o) = (
                image(b, &files.albedo),
                image(b, &files.normal),
                image(b, &files.orm),
            );
            let mut v = json!({
                "name": format!("{}_{}", m.name, &key[..8.min(key.len())]),
                "pbrMetallicRoughness": {
                    "baseColorTexture": { "index": a },
                    "baseColorFactor": [1.0, 1.0, 1.0, m.opacity],
                    "metallicRoughnessTexture": { "index": o },
                },
                "normalTexture": { "index": n },
                "occlusionTexture": { "index": o },
                "doubleSided": true,
            });
            if m.emissive > 0.0 {
                v["emissiveTexture"] = json!({ "index": a });
                v["emissiveFactor"] = json!([1.0, 1.0, 1.0]);
                v["extensions"] = json!({ "KHR_materials_emissive_strength": { "emissiveStrength": m.emissive * 2.5 } });
            }
            if blend {
                v["alphaMode"] = json!("BLEND");
            }
            materials.push(v);
            baked.insert(key, materials.len() - 1);
            return materials.len() - 1;
        }
        *plain.entry(mat).or_insert_with(|| {
            let mut v = json!({
                "name": m.name,
                "pbrMetallicRoughness": {
                    "baseColorFactor": [m.base_color[0], m.base_color[1], m.base_color[2], m.opacity],
                    "metallicFactor": m.metallic,
                    "roughnessFactor": m.roughness,
                },
                "doubleSided": true,
            });
            if blend {
                v["alphaMode"] = json!("BLEND");
            }
            if m.emissive > 0.0 {
                v["emissiveFactor"] = json!([m.base_color[0], m.base_color[1], m.base_color[2]]);
            }
            materials.push(v);
            materials.len() - 1
        })
    };

    let mut meshes: Vec<Value> = Vec::new();
    let primitive = |b: &mut Builder, m: &MeshData, material: usize| -> Value {
        let pos = vs_mark::mark_points(&m.positions).concat();
        let nor: Vec<f32> = m.normals.iter().flatten().copied().collect();
        let mut attrs = json!({
            "POSITION": b.floats(&pos, 3, "VEC3", true),
            "NORMAL": b.floats(&nor, 3, "VEC3", false),
        });
        if m.uvs.len() == m.positions.len() && !m.uvs.is_empty() {
            let uv: Vec<f32> = m.uvs.iter().flatten().copied().collect();
            attrs["TEXCOORD_0"] = json!(b.floats(&uv, 2, "VEC2", false));
        }
        json!({ "attributes": attrs, "indices": b.indices(&m.indices), "material": material, "mode": 4 })
    };

    let mut nodes: Vec<Value> = Vec::new();
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); scene.nodes.len()];
    let mut roots: Vec<usize> = Vec::new();
    for (i, n) in scene.nodes.iter().enumerate() {
        let parent_w = n.parent.map(|p| world[p]).unwrap_or(Mat4::IDENTITY);
        let local = parent_w.inverse() * world[i];
        let (_, r, t) = local.to_scale_rotation_translation();
        let mut node = json!({
            "name": n.name,
            "translation": t.to_array(),
            "rotation": r.normalize().to_array(),
            "extras": joint_extras(&n.joint, scene),
        });
        let prims: Vec<Value> = n
            .surfaces
            .iter()
            .enumerate()
            .filter(|(_, s)| !s.mesh.indices.is_empty())
            .map(|(si, s)| {
                let mat = material_for(&mut b, i, si, s.material);
                primitive(&mut b, &s.mesh, mat)
            })
            .collect();
        if !prims.is_empty() {
            meshes.push(json!({ "name": n.name, "primitives": prims }));
            node["mesh"] = json!(meshes.len() - 1);
        }
        nodes.push(node);
        match n.parent {
            Some(p) => children[p].push(i),
            None => roots.push(i),
        }
    }
    for (i, c) in children.iter().enumerate() {
        if !c.is_empty() {
            nodes[i]["children"] = json!(c);
        }
    }
    // Hoses as they hang in the default pose.
    let mut hose_prims = Vec::new();
    for (mat, m) in scene.hose_meshes(&world) {
        let material = material_for(&mut b, usize::MAX, 0, mat);
        hose_prims.push(primitive(&mut b, &m, material));
    }
    if !hose_prims.is_empty() {
        meshes.push(json!({ "name": "hoses", "primitives": hose_prims }));
        nodes.push(json!({ "name": "hoses", "mesh": meshes.len() - 1, "extras": { "note": "rebuild as splines between their anchors to animate" } }));
        roots.push(nodes.len() - 1);
    }
    // Root: Z-up to Y-up.
    let root_rot = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    nodes.push(json!({ "name": "machine", "rotation": root_rot.to_array(), "children": roots }));
    let root = nodes.len() - 1;

    b.align();
    let mut doc = json!({
        "asset": { "version": "2.0", "generator": "Vehicle Studio", "extras": { vs_mark::TAG_KEY: vs_mark::TAG } },
        "scene": 0,
        "scenes": [{ "name": "machine", "nodes": [root] }],
        "nodes": nodes,
        "meshes": meshes,
        "materials": materials,
        "accessors": b.accessors,
        "bufferViews": b.views,
        "buffers": [{ "byteLength": b.bin.len() }],
        "samplers": [{ "magFilter": 9729, "minFilter": 9987, "wrapS": 33071, "wrapT": 33071 }],
    });
    if !images.is_empty() {
        doc["images"] = json!(images);
        doc["textures"] = json!(textures);
    }
    if scene.materials.iter().any(|m| m.emissive > 0.0) {
        doc["extensionsUsed"] = json!(["KHR_materials_emissive_strength"]);
    }
    let mut js = serde_json::to_vec(&doc).unwrap_or_default();
    while !js.len().is_multiple_of(4) {
        js.push(b' ');
    }
    let total = 12 + 8 + js.len() + 8 + b.bin.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(js.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&js);
    out.extend_from_slice(&(b.bin.len() as u32).to_le_bytes());
    out.extend_from_slice(b"BIN\0");
    out.extend_from_slice(&b.bin);
    out
}

/// Read a .glb's JSON chunk back (for tests and checks).
pub fn read_json(glb: &[u8]) -> Option<Value> {
    if glb.len() < 20 || &glb[0..4] != b"glTF" {
        return None;
    }
    let len = u32::from_le_bytes(glb[12..16].try_into().ok()?) as usize;
    serde_json::from_slice(glb.get(20..20 + len)?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use vs_scene::{Finish, Layers, Material, Node, Surface};

    #[test]
    fn writes_a_valid_glb() {
        let mesh = MeshData {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 3],
            indices: vec![0, 1, 2],
            uvs: vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
        };
        let scene = Scene {
            nodes: vec![
                Node {
                    name: "base".into(),
                    parent: None,
                    origin: [0.0; 3],
                    joint: Joint::Fixed,
                    surfaces: vec![Surface {
                        material: 0,
                        mesh: mesh.clone(),
                        texture_size: 64,
                    }],
                },
                Node {
                    name: "arm".into(),
                    parent: Some(0),
                    origin: [1.0, 0.0, 0.5],
                    joint: Joint::Revolute {
                        axis: [0.0, 1.0, 0.0],
                        min: -1.0,
                        max: 1.0,
                        default: 0.2,
                    },
                    surfaces: vec![Surface {
                        material: 0,
                        mesh,
                        texture_size: 0,
                    }],
                },
            ],
            materials: vec![Material {
                name: "M_Paint".into(),
                base_color: [1.0, 0.5, 0.0],
                roughness: 0.4,
                metallic: 0.0,
                wear: 0.3,
                opacity: 1.0,
                finish: Finish::Paint,
                layers: Layers::default(),
                emissive: 0.0,
            }],
            paths: vec![],
            hoses: vec![],
            condition: 0.35,
            textured: true,
            contacts: vec![],
            rubs: vec![],
        };
        let png = vec![0x89, b'P', b'N', b'G'];
        let out = glb(&scene, &|node, _| {
            (node == 0).then(|| {
                (
                    "abcdef0123456789".to_string(),
                    MapFiles {
                        albedo: png.clone(),
                        normal: png.clone(),
                        orm: png.clone(),
                    },
                )
            })
        });
        assert_eq!(out.len() % 4, 0);
        assert_eq!(
            u32::from_le_bytes(out[8..12].try_into().unwrap()) as usize,
            out.len()
        );
        let doc = read_json(&out).unwrap();
        assert_eq!(doc["nodes"].as_array().unwrap().len(), 3);
        assert_eq!(doc["images"].as_array().unwrap().len(), 3);
        assert_eq!(doc["materials"].as_array().unwrap().len(), 2);
        assert_eq!(doc["nodes"][1]["extras"]["joint"], "revolute");
        assert_eq!(doc["nodes"][0]["children"][0], 1);
        // Arm sits at its pivot relative to the base.
        let t = &doc["nodes"][1]["translation"];
        assert!((t[0].as_f64().unwrap() - 1.0).abs() < 1e-5);
        let bin_len = doc["buffers"][0]["byteLength"].as_u64().unwrap() as usize;
        assert!(bin_len > 0 && bin_len <= out.len());
    }
}
