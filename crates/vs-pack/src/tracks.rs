//! A tracked machine's tracks for the game: the TRACK_ places, the numbers
//! the sheet needs, and one shoe as its own model.

use glam::{Mat4, Vec3};
use serde_json::{json, Map, Value};
use vs_parts::custom::CustomMachine;
use vs_scene::{Joint, Scene};

use crate::glb::{Doc, GNode, Mat, Prim};

pub struct TrackSheet {
    pub places: Vec<(String, Vec3)>,
    pub numbers: Map<String, Value>,
    pub front: Vec<String>,
    pub rear: Vec<String>,
}

fn r3(v: f32) -> f64 {
    ((v as f64) * 1000.0).round() / 1000.0 + 0.0
}

pub fn sheet_numbers(
    scene: &Scene,
    m: &CustomMachine,
    world: &[Mat4],
    origin: Vec3,
) -> Option<TrackSheet> {
    if m.tracks.is_empty() {
        return None;
    }
    let node = |name: &str| scene.nodes.iter().position(|n| n.name == name);
    let mut places = Vec::new();
    let (mut front, mut rear) = (Vec::new(), Vec::new());
    let (mut xe, mut re, mut yc) = (Vec::new(), Vec::new(), Vec::new());
    let mut rollers: Vec<(f32, f64)> = Vec::new();
    let t0 = &m.tracks[0];
    for t in &m.tracks {
        let w = node(&t.parent).map(|n| world[n])?;
        let f = w.transform_point3(Vec3::new(t.front[0] as f32, t.y as f32, t.front[1] as f32));
        let r = w.transform_point3(Vec3::new(t.rear[0] as f32, t.y as f32, t.rear[1] as f32));
        let side = if f.y >= origin.y { "L" } else { "R" };
        let (fname, rname) = (format!("TRACK_Front{side}"), format!("TRACK_Rear{side}"));
        if front.contains(&fname) {
            continue;
        }
        places.push((fname.clone(), f));
        places.push((rname.clone(), r));
        front.push(fname);
        rear.push(rname);
        xe.push(((f.x - origin.x).abs() + (r.x - origin.x).abs()) * 0.5);
        re.push(((f.z + r.z) * 0.5) - origin.z);
        yc.push((f.y - origin.y).abs());
        // Road rollers: wheels on this track below its centres, not at the ends.
        for p in m
            .parts
            .iter()
            .filter(|p| p.spins_with.as_ref().is_some_and(|s| s.track == t.name))
        {
            let Some(n) = node(&p.name) else { continue };
            let c = world[n].transform_point3(Vec3::ZERO);
            let near_end = c.distance(f) < 0.05 || c.distance(r) < 0.05;
            if !near_end
                && c.z < (f.z + r.z) * 0.5
                && (c.y - origin.y).signum() == (f.y - origin.y).signum()
            {
                rollers.push((c.x - origin.x, p.spins_with.as_ref().unwrap().radius));
            }
        }
    }
    let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len().max(1) as f32;
    let mut nums = Map::new();
    nums.insert("width".into(), json!(t0.shoe_width));
    nums.insert("yc".into(), json!(r3(mean(&yc))));
    nums.insert("xe".into(), json!(r3(mean(&xe))));
    nums.insert("re".into(), json!(r3(mean(&re))));
    nums.insert(
        "belt_t".into(),
        json!(r3(t0
            .grouser_height
            .unwrap_or(0.55 * t0.shoe_pitch)
            .max(0.3 * t0.shoe_pitch) as f32)),
    );
    if !rollers.is_empty() {
        let mut xs: Vec<f32> = rollers.iter().map(|r| r.0).collect();
        xs.sort_by(f32::total_cmp);
        xs.dedup_by(|a, b| (*a - *b).abs() < 0.02);
        nums.insert(
            "roller_r".into(),
            json!(r3(
                (rollers.iter().map(|r| r.1).sum::<f64>() / rollers.len() as f64) as f32
            )),
        );
        nums.insert(
            "roller_x".into(),
            json!(xs.iter().map(|x| r3(*x)).collect::<Vec<_>>()),
        );
    }
    nums.insert("pitch".into(), json!(t0.shoe_pitch));
    Some(TrackSheet {
        places,
        numbers: nums,
        front,
        rear,
    })
}

/// One track shoe as its own model (file axes), for the game's moving track.
pub fn shoe_glb(scene: &Scene) -> Option<Vec<u8>> {
    let n = scene
        .nodes
        .iter()
        .find(|n| matches!(n.joint, Joint::OnPath { .. }))?;
    let mut doc = Doc::default();
    let mut mesh = Vec::new();
    for s in &n.surfaces {
        let sm = &scene.materials[s.material];
        let slot = match doc
            .materials
            .iter()
            .position(|m| m.name == crate::export::material_name(sm))
        {
            Some(i) => i,
            None => {
                doc.materials.push(Mat {
                    name: crate::export::material_name(sm),
                    color: [sm.base_color[0], sm.base_color[1], sm.base_color[2], 1.0],
                    metallic: sm.metallic,
                    roughness: sm.roughness,
                });
                doc.materials.len() - 1
            }
        };
        mesh.push(Prim {
            positions: s
                .mesh
                .positions
                .iter()
                .map(|p| crate::export::to_file(Vec3::from(*p)).to_array())
                .collect(),
            normals: s
                .mesh
                .normals
                .iter()
                .map(|p| crate::export::to_file(Vec3::from(*p)).to_array())
                .collect(),
            indices: s.mesh.indices.clone(),
            material: Some(slot),
            uvs: vec![],
        });
    }
    doc.add(GNode {
        name: "TrackShoe".into(),
        mesh,
        ..Default::default()
    });
    Some(doc.write("pack export"))
}
