//! A small glTF 2.0 binary writer for packs: plain positions, normals and
//! 32-bit indices, flat materials, named nodes. No extensions, no
//! compression, no sparse accessors (the game takes none of them).

use serde_json::{json, Value};

#[derive(Debug, Clone, Default)]
pub struct Prim {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
    pub material: Option<usize>,
    /// Texture coordinates (textured packs only).
    pub uvs: Vec<[f32; 2]>,
}

impl Prim {
    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }
}

#[derive(Debug, Clone)]
pub struct Mat {
    pub name: String,
    /// Linear RGBA.
    pub color: [f32; 4],
    pub metallic: f32,
    pub roughness: f32,
}

#[derive(Debug, Clone, Default)]
pub struct GNode {
    pub name: String,
    pub parent: Option<usize>,
    pub translation: [f32; 3],
    /// Unit quaternion (x, y, z, w); None for no rotation.
    pub rotation: Option<[f32; 4]>,
    pub mesh: Vec<Prim>,
}

#[derive(Debug, Clone, Default)]
pub struct Doc {
    pub nodes: Vec<GNode>,
    pub materials: Vec<Mat>,
}

impl Doc {
    pub fn add(&mut self, node: GNode) -> usize {
        self.nodes.push(node);
        self.nodes.len() - 1
    }

    pub fn find(&self, name: &str) -> Option<usize> {
        self.nodes.iter().position(|n| n.name == name)
    }

    pub fn triangles(&self) -> usize {
        self.nodes
            .iter()
            .flat_map(|n| &n.mesh)
            .map(Prim::triangles)
            .sum()
    }

    pub fn write(&self, generator: &str) -> Vec<u8> {
        let mut bin: Vec<u8> = Vec::new();
        let mut views: Vec<Value> = Vec::new();
        let mut accessors: Vec<Value> = Vec::new();
        let mut view = |bin: &mut Vec<u8>, bytes: &[u8], target: u32| {
            while !bin.len().is_multiple_of(4) {
                bin.push(0);
            }
            let at = bin.len();
            bin.extend_from_slice(bytes);
            views.push(json!({ "buffer": 0, "byteOffset": at, "byteLength": bytes.len(), "target": target }));
            views.len() - 1
        };
        let mut meshes: Vec<Value> = Vec::new();
        let mut nodes: Vec<Value> = Vec::new();
        for n in &self.nodes {
            let mut v = json!({ "name": n.name });
            if n.translation != [0.0; 3] {
                v["translation"] = json!(n.translation.map(round));
            }
            if let Some(q) = n.rotation {
                v["rotation"] = json!(q);
            }
            let prims: Vec<Value> = n
                .mesh
                .iter()
                .filter(|p| !p.indices.is_empty())
                .map(|p| {
                    let points = vs_mark::mark_points(&p.positions);
                    let pos: Vec<u8> = points.iter().flatten().flat_map(|f| f.to_le_bytes()).collect();
                    let pv = view(&mut bin, &pos, 34962);
                    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
                    for q in &points {
                        for k in 0..3 {
                            lo[k] = lo[k].min(q[k]);
                            hi[k] = hi[k].max(q[k]);
                        }
                    }
                    accessors.push(json!({ "bufferView": pv, "componentType": 5126, "count": p.positions.len(),
                        "type": "VEC3", "min": lo, "max": hi }));
                    let pa = accessors.len() - 1;
                    let mut attrs = json!({ "POSITION": pa });
                    if p.normals.len() == p.positions.len() {
                        let nb: Vec<u8> = p.normals.iter().flatten().flat_map(|f| f.to_le_bytes()).collect();
                        let nv = view(&mut bin, &nb, 34962);
                        accessors.push(json!({ "bufferView": nv, "componentType": 5126, "count": p.normals.len(), "type": "VEC3" }));
                        attrs["NORMAL"] = json!(accessors.len() - 1);
                    }
                    if !p.uvs.is_empty() && p.uvs.len() == p.positions.len() {
                        let ub: Vec<u8> = p.uvs.iter().flatten().flat_map(|f| f.to_le_bytes()).collect();
                        let uv = view(&mut bin, &ub, 34962);
                        accessors.push(json!({ "bufferView": uv, "componentType": 5126, "count": p.uvs.len(), "type": "VEC2" }));
                        attrs["TEXCOORD_0"] = json!(accessors.len() - 1);
                    }
                    let ib: Vec<u8> = p.indices.iter().flat_map(|i| i.to_le_bytes()).collect();
                    let iv = view(&mut bin, &ib, 34963);
                    accessors.push(json!({ "bufferView": iv, "componentType": 5125, "count": p.indices.len(), "type": "SCALAR" }));
                    let mut prim = json!({ "attributes": attrs, "indices": accessors.len() - 1 });
                    if let Some(m) = p.material {
                        prim["material"] = json!(m);
                    }
                    prim
                })
                .collect();
            if !prims.is_empty() {
                meshes.push(json!({ "name": n.name, "primitives": prims }));
                v["mesh"] = json!(meshes.len() - 1);
            }
            nodes.push(v);
        }
        for (i, n) in self.nodes.iter().enumerate() {
            if let Some(p) = n.parent {
                let kids = nodes[p].get("children").cloned().unwrap_or(json!([]));
                let mut kids = kids.as_array().cloned().unwrap_or_default();
                kids.push(json!(i));
                nodes[p]["children"] = json!(kids);
            }
        }
        let roots: Vec<usize> = (0..self.nodes.len())
            .filter(|&i| self.nodes[i].parent.is_none())
            .collect();
        let mut doc = json!({
            "asset": { "version": "2.0", "generator": generator, "extras": { vs_mark::TAG_KEY: vs_mark::TAG } },
            "scene": 0,
            "scenes": [{ "nodes": roots }],
            "nodes": nodes,
        });
        if !meshes.is_empty() {
            doc["meshes"] = json!(meshes);
            doc["accessors"] = json!(accessors);
            doc["bufferViews"] = json!(views);
        }
        if !self.materials.is_empty() {
            doc["materials"] = json!(self
                .materials
                .iter()
                .map(|m| json!({
                    "name": m.name,
                    "pbrMetallicRoughness": {
                        "baseColorFactor": m.color,
                        "metallicFactor": m.metallic,
                        "roughnessFactor": m.roughness,
                    },
                    "alphaMode": if m.color[3] < 1.0 { "BLEND" } else { "OPAQUE" },
                }))
                .collect::<Vec<_>>());
        }
        while !bin.len().is_multiple_of(4) {
            bin.push(0);
        }
        if !bin.is_empty() {
            doc["buffers"] = json!([{ "byteLength": bin.len() }]);
        }
        let mut text = serde_json::to_vec(&doc).unwrap();
        while !text.len().is_multiple_of(4) {
            text.push(b' ');
        }
        let total = 12 + 8 + text.len() + if bin.is_empty() { 0 } else { 8 + bin.len() };
        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(&0x4654_6C67u32.to_le_bytes());
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend_from_slice(&(total as u32).to_le_bytes());
        out.extend_from_slice(&(text.len() as u32).to_le_bytes());
        out.extend_from_slice(&0x4E4F_534Au32.to_le_bytes());
        out.extend_from_slice(&text);
        if !bin.is_empty() {
            out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
            out.extend_from_slice(&0x004E_4942u32.to_le_bytes());
            out.extend_from_slice(&bin);
        }
        out
    }
}

fn round(v: f32) -> f32 {
    (v * 1e5).round() / 1e5
}

/// The JSON chunk of a .glb, and its binary chunk.
pub fn read(glb: &[u8]) -> Option<(Value, &[u8])> {
    if glb.len() < 20 || &glb[0..4] != b"glTF" {
        return None;
    }
    let jlen = u32::from_le_bytes(glb[12..16].try_into().ok()?) as usize;
    let json: Value = serde_json::from_slice(glb.get(20..20 + jlen)?).ok()?;
    let bin = if glb.len() >= 28 + jlen {
        let blen = u32::from_le_bytes(glb[20 + jlen..24 + jlen].try_into().ok()?) as usize;
        glb.get(28 + jlen..28 + jlen + blen).unwrap_or(&[])
    } else {
        &[]
    };
    Some((json, bin))
}
