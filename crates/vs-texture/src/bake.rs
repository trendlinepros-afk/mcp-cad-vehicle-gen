//! The baker: renders each unwrapped surface into colour, normal and
//! occlusion/roughness/metal maps.
//!
//! Per texel it finds the surface point (rasterising triangles in UV
//! space), then measures the geometry around it: ambient occlusion by ray
//! casting against the whole machine, distance to sharp convex edges
//! (where paint wears through), distance to seams (where upholstery is
//! stitched), height and facing. `materials::shade` turns that into
//! layered, weathered PBR values.

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use glam::{Mat4, Vec2, Vec3};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use vs_scene::{MeshData, Scene};

use crate::bvh::Bvh;
use crate::library::{self, LibTexture, Library};
use crate::materials::{shade, Ctx, Recipe};
use crate::noise::{hash3, unit};
use crate::unwrap::surface_key;

pub const INDEX_FILE: &str = "index.json";

/// One baked texture set (shared by identical surfaces).
pub struct Baked {
    pub key: u64,
    pub size: u32,
    /// RGBA8, row 0 at the top: sRGB albedo; tangent-space normal (OpenGL,
    /// +Y up); occlusion, roughness, metal, glow.
    pub albedo: Vec<u8>,
    pub normal: Vec<u8>,
    pub orm: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct IndexEntry {
    pub node: usize,
    pub node_name: String,
    pub surface: usize,
    pub key: String,
    pub size: u32,
}

/// What's in a project's `textures/` folder.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Index {
    /// Identifies the geometry and materials the maps were baked for.
    pub scene_hash: String,
    pub entries: Vec<IndexEntry>,
    /// Library textures used, per material.
    #[serde(default)]
    pub sources: Vec<(String, String)>,
    #[serde(default)]
    pub seconds: f32,
}

/// Which library texture each material uses (material name -> spec;
/// missing = the default for its finish; empty string = procedural only).
pub type Choices = HashMap<String, String>;

/// Fingerprint of the (unwrapped, textured) scene: geometry, UVs and
/// material settings. Maps are valid while this matches.
pub fn scene_hash(scene: &Scene, choices: &Choices) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |b: &[u8]| {
        for &x in b {
            h ^= x as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    for n in &scene.nodes {
        for s in &n.surfaces {
            eat(&surface_key(&s.mesh, s.material).to_le_bytes());
            eat(&s.texture_size.to_le_bytes());
        }
    }
    eat(serde_json::to_string(&scene.materials)
        .unwrap_or_default()
        .as_bytes());
    eat(&scene.condition.to_le_bytes());
    let mut c: Vec<_> = choices.iter().collect();
    c.sort();
    eat(format!("{c:?}").as_bytes());
    eat(serde_json::to_string(&scene.rubs)
        .unwrap_or_default()
        .as_bytes());
    eat(b"v8");
    format!("{h:016x}")
}

struct Gbuf {
    size: usize,
    chart: Vec<i32>,
    p: Vec<Vec3>,
    n: Vec<Vec3>,
}

fn rasterise(m: &MeshData, size: usize, tri_chart: &[i32]) -> Gbuf {
    let mut g = Gbuf {
        size,
        chart: vec![-1; size * size],
        p: vec![Vec3::ZERO; size * size],
        n: vec![Vec3::Z; size * size],
    };
    let s = size as f32;
    for (t, tri) in m.indices.chunks_exact(3).enumerate() {
        let uv = [0, 1, 2].map(|k| Vec2::from(m.uvs[tri[k] as usize]) * s);
        let p = [0, 1, 2].map(|k| Vec3::from(m.positions[tri[k] as usize]));
        let n = [0, 1, 2].map(|k| Vec3::from(m.normals[tri[k] as usize]));
        let lo = uv[0].min(uv[1]).min(uv[2]).floor().max(Vec2::ZERO);
        let hi = uv[0].max(uv[1]).max(uv[2]).ceil().min(Vec2::splat(s - 1.0));
        let area = (uv[1] - uv[0]).perp_dot(uv[2] - uv[0]);
        if area.abs() < 1e-12 {
            continue;
        }
        for y in lo.y as usize..=hi.y as usize {
            for x in lo.x as usize..=hi.x as usize {
                let c = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let w0 = (uv[1] - c).perp_dot(uv[2] - c) / area;
                let w1 = (uv[2] - c).perp_dot(uv[0] - c) / area;
                let w2 = 1.0 - w0 - w1;
                if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                    continue;
                }
                let i = y * size + x;
                g.chart[i] = tri_chart[t];
                g.p[i] = p[0] * w0 + p[1] * w1 + p[2] * w2;
                g.n[i] = (n[0] * w0 + n[1] * w1 + n[2] * w2).normalize_or(Vec3::Z);
            }
        }
    }
    g
}

/// Charts = triangles connected through shared (UV-split) vertices.
fn charts(m: &MeshData) -> (Vec<i32>, usize) {
    let nv = m.positions.len();
    let mut parent: Vec<usize> = (0..nv).collect();
    fn find(p: &mut [usize], mut x: usize) -> usize {
        while p[x] != x {
            p[x] = p[p[x]];
            x = p[x];
        }
        x
    }
    for t in m.indices.chunks_exact(3) {
        let a = find(&mut parent, t[0] as usize);
        for &v in &t[1..] {
            let b = find(&mut parent, v as usize);
            if a != b {
                parent[b] = a;
            }
        }
    }
    let mut ids: HashMap<usize, i32> = HashMap::new();
    let tri: Vec<i32> = m
        .indices
        .chunks_exact(3)
        .map(|t| {
            let r = find(&mut parent, t[0] as usize);
            let next = ids.len() as i32;
            *ids.entry(r).or_insert(next)
        })
        .collect();
    (tri, ids.len())
}

/// Vector (in texels, image axes) to the nearest chart border, per texel.
fn border_field(g: &Gbuf) -> Vec<Vec2> {
    let s = g.size as i32;
    let at = |x: i32, y: i32| -> i32 {
        if x < 0 || y < 0 || x >= s || y >= s {
            -1
        } else {
            g.chart[(y * s + x) as usize]
        }
    };
    let far = Vec2::splat(1e4);
    let mut v: Vec<Vec2> = vec![far; g.chart.len()];
    for y in 0..s {
        for x in 0..s {
            let c = at(x, y);
            if c < 0 {
                continue;
            }
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                if at(x + dx, y + dy) != c {
                    v[(y * s + x) as usize] = Vec2::new(dx as f32 * 0.5, dy as f32 * 0.5);
                }
            }
        }
    }
    // Two chamfer passes propagating the nearest-border vector.
    let pass = |v: &mut Vec<Vec2>, order: &[(i32, i32)], rev: bool| {
        let ys: Vec<i32> = if rev {
            (0..s).rev().collect()
        } else {
            (0..s).collect()
        };
        let xs: Vec<i32> = if rev {
            (0..s).rev().collect()
        } else {
            (0..s).collect()
        };
        for &y in &ys {
            for &x in &xs {
                let i = (y * s + x) as usize;
                let c = g.chart[i];
                if c < 0 {
                    continue;
                }
                for &(dx, dy) in order {
                    if at(x + dx, y + dy) != c {
                        continue;
                    }
                    let cand =
                        v[((y + dy) * s + x + dx) as usize] + Vec2::new(dx as f32, dy as f32);
                    if cand.length_squared() < v[i].length_squared() {
                        v[i] = cand;
                    }
                }
            }
        }
    };
    pass(&mut v, &[(-1, 0), (0, -1), (-1, -1), (1, -1)], false);
    pass(&mut v, &[(1, 0), (0, 1), (1, 1), (-1, 1)], true);
    v
}

/// Sharp convex edges of a mesh (object space), in a grid for lookups.
struct Edges {
    cell: f32,
    grid: HashMap<(i32, i32, i32), Vec<u32>>,
    segs: Vec<(Vec3, Vec3)>,
}

const EDGE_REACH: f32 = 0.05;

impl Edges {
    /// `buried(p)`: is `p` inside the part's material? Used to drop edges
    /// that aren't really exposed: a boss flush with a plate, or a part
    /// sunk inside another, has edges that no one can see or rub.
    fn new(m: &MeshData, buried: &dyn Fn(Vec3) -> bool) -> Self {
        let pos = |i: u32| Vec3::from(m.positions[i as usize]);
        let mut weld: HashMap<[i64; 3], u32> = HashMap::new();
        let w: Vec<u32> = m
            .positions
            .iter()
            .map(|p| {
                let k = p.map(|v| (v as f64 * 1e4).round() as i64);
                let n = weld.len() as u32;
                *weld.entry(k).or_insert(n)
            })
            .collect();
        let mut faces: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
        let tris: Vec<[u32; 3]> = m
            .indices
            .chunks_exact(3)
            .map(|t| [t[0], t[1], t[2]])
            .collect();
        for (ti, t) in tris.iter().enumerate() {
            for k in 0..3 {
                let (a, b) = (w[t[k] as usize], w[t[(k + 1) % 3] as usize]);
                faces.entry((a.min(b), a.max(b))).or_default().push(ti);
            }
        }
        let normal = |t: &[u32; 3]| {
            (pos(t[1]) - pos(t[0]))
                .cross(pos(t[2]) - pos(t[0]))
                .normalize_or_zero()
        };
        let mut segs = Vec::new();
        for list in faces.values() {
            if list.len() != 2 {
                continue;
            }
            let (t1, t2) = (&tris[list[0]], &tris[list[1]]);
            let (n1, n2) = (normal(t1), normal(t2));
            if n1.dot(n2) > 0.94 {
                continue; // under ~20 degrees: smooth
            }
            // Shared edge endpoints and the far vertex of the second face.
            let shared: Vec<u32> = t1
                .iter()
                .copied()
                .filter(|v| t2.iter().any(|u| w[*u as usize] == w[*v as usize]))
                .collect();
            if shared.len() != 2 {
                continue;
            }
            let far = t2
                .iter()
                .copied()
                .find(|u| !shared.iter().any(|v| w[*v as usize] == w[*u as usize]));
            let Some(far) = far else { continue };
            let (a, b) = (pos(shared[0]), pos(shared[1]));
            if n1.dot(pos(far) - a) < -1e-6 {
                // Just off each adjacent face, beside the edge: if either
                // point is inside material, the edge is buried or flush.
                let mid = (a + b) * 0.5;
                let exposed = [(t1, n1), (t2, n2)].iter().all(|(t, n)| {
                    let c = (pos(t[0]) + pos(t[1]) + pos(t[2])) / 3.0;
                    let into = (c - mid) - *n * (c - mid).dot(*n);
                    let into = into.normalize_or_zero() * 0.0025;
                    !buried(mid + into + *n * 0.0015)
                });
                if exposed {
                    segs.push((a, b));
                }
            }
        }
        let cell = EDGE_REACH * 2.0;
        let mut grid: HashMap<(i32, i32, i32), Vec<u32>> = HashMap::new();
        for (i, (a, b)) in segs.iter().enumerate() {
            let lo = (a.min(*b) - Vec3::splat(EDGE_REACH)) / cell;
            let hi = (a.max(*b) + Vec3::splat(EDGE_REACH)) / cell;
            let (lo, hi) = (lo.floor(), hi.floor());
            let count = (hi - lo + Vec3::ONE).element_product();
            if count > 4000.0 {
                continue; // absurdly long edge: skip rather than flood the grid
            }
            for z in lo.z as i32..=hi.z as i32 {
                for y in lo.y as i32..=hi.y as i32 {
                    for x in lo.x as i32..=hi.x as i32 {
                        grid.entry((x, y, z)).or_default().push(i as u32);
                    }
                }
            }
        }
        Self { cell, grid, segs }
    }

    fn distance(&self, p: Vec3) -> f32 {
        let k = (p / self.cell).floor();
        let mut best = 1.0f32;
        if let Some(list) = self.grid.get(&(k.x as i32, k.y as i32, k.z as i32)) {
            for &i in list {
                let (a, b) = self.segs[i as usize];
                let ab = b - a;
                let t = ((p - a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
                best = best.min(p.distance(a + ab * t));
            }
        }
        best
    }
}

fn cosine_dir(n: Vec3, u1: f32, u2: f32) -> Vec3 {
    let r = u1.sqrt();
    let phi = std::f32::consts::TAU * u2;
    let (t, b) = n.any_orthonormal_pair();
    (t * (r * phi.cos()) + b * (r * phi.sin()) + n * (1.0 - u1).max(0.0).sqrt()).normalize()
}

fn encode_srgb(v: f32) -> u8 {
    (vs_scene::texture::linear_to_srgb(v.clamp(0.0, 1.0)) * 255.0 + 0.5) as u8
}

fn unorm(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// Push valid texels outward so filtering and mips never see the empty
/// background (prevents dark seams).
fn dilate(maps: &mut [&mut Vec<u8>], valid: &mut [bool], size: usize, steps: usize) {
    for _ in 0..steps {
        let snapshot = valid.to_vec();
        let mut fills: Vec<(usize, [[u32; 4]; 3], u32)> = Vec::new();
        for y in 0..size {
            for x in 0..size {
                let i = y * size + x;
                if snapshot[i] {
                    continue;
                }
                let mut acc = [[0u32; 4]; 3];
                let mut n = 0;
                for (dx, dy) in [
                    (1i32, 0i32),
                    (-1, 0),
                    (0, 1),
                    (0, -1),
                    (1, 1),
                    (-1, -1),
                    (1, -1),
                    (-1, 1),
                ] {
                    let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                    if nx < 0 || ny < 0 || nx >= size as i32 || ny >= size as i32 {
                        continue;
                    }
                    let j = ny as usize * size + nx as usize;
                    if snapshot[j] {
                        for (m, a) in maps.iter().zip(acc.iter_mut()) {
                            for c in 0..4 {
                                a[c] += m[j * 4 + c] as u32;
                            }
                        }
                        n += 1;
                    }
                }
                if n > 0 {
                    fills.push((i, acc, n));
                }
            }
        }
        if fills.is_empty() {
            break;
        }
        for (i, acc, n) in fills {
            for (m, a) in maps.iter_mut().zip(acc.iter()) {
                for c in 0..4 {
                    m[i * 4 + c] = (a[c] / n) as u8;
                }
            }
            valid[i] = true;
        }
    }
}

/// How much a point is rubbed by soil (0..1), and where it is across,
/// up from and along the scratches (metres).
fn rubbed(rubs: &[vs_scene::Rub], node: usize, p: Vec3, n: Vec3) -> (f32, Vec3) {
    let mut best = (0.0f32, Vec3::ZERO);
    for r in rubs.iter().filter(|r| r.node == node) {
        let (along, up) = (Vec3::from(r.along), Vec3::from(r.up));
        let d = p - Vec3::from(r.origin);
        let (s, h) = (d.dot(along), d.dot(up));
        let k = match r.bed {
            None => {
                let back = (1.0 + s / r.reach.max(1e-3)).clamp(0.0, 1.0);
                back * (1.0 - 0.75 * (h / r.height.max(1e-3)).clamp(0.0, 1.0))
            }
            Some([lo, hi]) => {
                let (lo, hi) = (Vec3::from(lo), Vec3::from(hi));
                let slack = Vec3::splat(0.03);
                let within = p.cmpge(lo - slack).all() && p.cmple(hi + slack).all();
                // Facing the middle of the bed: its inside skin.
                let mid = Vec3::new(p.x, p.y, 0.0) - (lo + hi) * 0.5 * Vec3::new(1.0, 1.0, 0.0);
                let inward = n.z > 0.7 && p.z < hi.z - 0.15 * (hi.z - lo.z)
                    || n.z.abs() < 0.7
                        && n.dot(mid) < -0.2 * mid.length()
                        // (Not the flanks of the ribs outside the walls.)
                        && (n.x.abs() < 0.7 && p.x < hi.x - 0.004
                            || n.x.abs() >= 0.7
                                && p.y.abs() < hi.y - 0.05
                                && p.x > lo.x + 0.7 * (hi.x - lo.x));
                if within && inward {
                    1.0 - 0.6 * (h / r.height.max(1e-3)).clamp(0.0, 1.0)
                } else {
                    0.0
                }
            }
        };
        let k = match r.hollow {
            Some((c, radius)) if k < 1.0 => {
                let across = along.cross(up);
                let to = Vec3::from(c) - p;
                let side = to.dot(across);
                let flat = to - across * side;
                let cheek = n.dot(across);
                let inside = flat.length() < radius
                    && if cheek.abs() > 0.7 {
                        cheek * side > 0.0
                    } else {
                        n.dot(flat) > 0.15 * flat.length()
                    };
                if inside {
                    k.max(0.92)
                } else {
                    k
                }
            }
            _ => k,
        };
        if k > best.0 {
            best = (k, Vec3::new(d.dot(along.cross(up)), h, s));
        }
    }
    best
}

/// Where the machine gets dirty by itself: what throws mud, and the pins
/// that are greased (all in world space, in the rest pose).
struct Places {
    scale: f32,
    throwers: Vec<(usize, Vec3, Vec3)>,
    pins: Vec<(Vec3, Vec3)>,
}

impl Places {
    fn of(scene: &Scene, world: &[Mat4], scale: f32) -> Self {
        let mut throwers = Vec::new();
        let mut pins = Vec::new();
        for (i, n) in scene.nodes.iter().enumerate() {
            let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
            let mut rubber = false;
            for s in &n.surfaces {
                rubber |= scene.materials[s.material].finish == vs_scene::Finish::Rubber;
                for p in &s.mesh.positions {
                    let p = world[i].transform_point3(Vec3::from(*p));
                    lo = lo.min(p);
                    hi = hi.max(p);
                }
            }
            let size = hi - lo;
            let name = n.name.to_lowercase();
            let wheel = rubber
                && size.x > 0.5
                && (size.x - size.z).abs() < 0.12 * size.x
                && size.y < size.x
                && lo.z < 0.12 * size.z;
            let track = size.x > 1.0 && name.starts_with("track") && lo.z < 0.1;
            let drum = name.contains("trommel") || name.contains("drum");
            // Hung on plain hinges, never greased.
            let light = ["gate", "door", "hatch", "cover", "lid", "flap"]
                .iter()
                .any(|w| name.contains(w));
            if wheel || track || (drum && size.x > 0.8) {
                throwers.push((i, lo, hi));
            }
            match n.joint {
                vs_scene::Joint::Revolute { axis, min, max, .. }
                    if !wheel && !drum && !light && max - min < 6.2 =>
                {
                    let turn = match n.parent {
                        Some(p) => world[p],
                        None => Mat4::IDENTITY,
                    };
                    pins.push((
                        world[i].w_axis.truncate(),
                        turn.transform_vector3(Vec3::from(axis))
                            .normalize_or(Vec3::Y),
                    ));
                }
                vs_scene::Joint::AimY { .. } | vs_scene::Joint::Aim { .. } => {
                    pins.push((world[i].w_axis.truncate(), world[i].y_axis.truncate()));
                }
                _ => {}
            }
        }
        Self {
            scale,
            throwers,
            pins,
        }
    }

    fn splash(&self, node: usize, p: Vec3) -> f32 {
        self.throwers
            .iter()
            .filter(|t| t.0 != node)
            .map(|(_, lo, hi)| {
                let d = (*lo - p).max(p - *hi).max(Vec3::ZERO);
                // Little goes up, more goes back, out and down.
                let up = (p.z - 0.5 * (lo.z + hi.z)).max(0.0) / (hi.z - lo.z).max(0.1);
                let far = d.length() / (0.8 * self.scale);
                (-far).exp() * (1.0 - 0.75 * up).clamp(0.0, 1.0)
            })
            .fold(0.0, f32::max)
    }

    fn grease(&self, p: Vec3) -> f32 {
        let r0 = 0.07 * self.scale;
        self.pins
            .iter()
            .map(|(c, axis)| {
                let d = p - *c;
                let along = d.dot(*axis);
                if along.abs() > 0.8 * self.scale {
                    return 0.0;
                }
                let r = (d - *axis * along).length();
                let ends = 1.0 - (along.abs() / (0.8 * self.scale)).powi(3);
                (1.0 - (r - r0) / r0).clamp(0.0, 1.0) * ends
            })
            .fold(0.0, f32::max)
    }
}

struct Job<'a> {
    node: usize,
    surface: usize,
    key: u64,
    mesh: &'a MeshData,
    material: usize,
    size: u32,
    world: Mat4,
}

/// Bake every unwrapped surface. `progress(fraction, message)`.
pub fn bake(
    scene: &Scene,
    choices: &Choices,
    lib: Option<&Library>,
    progress: &(dyn Fn(f32, &str) + Sync),
) -> (Vec<Baked>, Index) {
    let started = std::time::Instant::now();
    let pose = scene.default_pose();
    let world = scene.world_transforms(&pose);
    // Occluders: every opaque surface and the hoses, in world space.
    progress(0.0, "Preparing geometry");
    let mut tris: Vec<[Vec3; 3]> = Vec::new();
    for (i, n) in scene.nodes.iter().enumerate() {
        for s in &n.surfaces {
            if scene.materials[s.material].opacity < 0.9 {
                continue;
            }
            let m = &s.mesh;
            for t in m.indices.chunks_exact(3) {
                tris.push(
                    [0, 1, 2]
                        .map(|k| world[i].transform_point3(Vec3::from(m.positions[t[k] as usize]))),
                );
            }
        }
    }
    for (_, m) in scene.hose_meshes(&world) {
        for t in m.indices.chunks_exact(3) {
            tris.push([0, 1, 2].map(|k| Vec3::from(m.positions[t[k] as usize])));
        }
    }
    let bvh = Bvh::new(tris);
    let scale = scene
        .bounds(&pose)
        .map(|(a, b)| ((b.truncate() - a.truncate()).length().max(4.0) / 12.0).max(0.3))
        .unwrap_or(1.0);

    let places = Places::of(scene, &world, scale);

    // Library textures per material.
    let mut sources = Vec::new();
    let mut base_tex: Vec<Option<Arc<LibTexture>>> = Vec::new();
    for m in &scene.materials {
        let spec = choices
            .get(&m.name)
            .cloned()
            .or_else(|| library::default_for(m.finish).map(str::to_owned))
            .unwrap_or_default();
        let t = if spec.is_empty() {
            None
        } else {
            progress(0.02, &format!("Getting texture {spec}"));
            lib.and_then(|l| l.load(&spec))
        };
        if t.is_some() {
            sources.push((m.name.clone(), spec));
        }
        base_tex.push(t);
    }
    let rust = lib.and_then(|l| l.load(library::RUST));
    let mud = lib.and_then(|l| l.load(library::MUD));

    // Unique surfaces.
    let mut jobs: Vec<Job> = Vec::new();
    let mut entries = Vec::new();
    let mut seen: HashMap<u64, ()> = HashMap::new();
    for (ni, n) in scene.nodes.iter().enumerate() {
        for (si, s) in n.surfaces.iter().enumerate() {
            if s.mesh.indices.is_empty()
                || s.mesh.uvs.len() != s.mesh.positions.len()
                || s.texture_size == 0
            {
                continue;
            }
            let key = surface_key(&s.mesh, s.material);
            entries.push(IndexEntry {
                node: ni,
                node_name: n.name.clone(),
                surface: si,
                key: format!("{key:016x}"),
                size: s.texture_size,
            });
            if seen.insert(key, ()).is_none() {
                jobs.push(Job {
                    node: ni,
                    surface: si,
                    key,
                    mesh: &s.mesh,
                    material: s.material,
                    size: s.texture_size,
                    world: world[ni],
                });
            }
        }
    }
    let total_texels: f64 = jobs.iter().map(|j| (j.size as f64).powi(2)).sum();
    let done_texels = AtomicUsize::new(0);
    let mut out = Vec::with_capacity(jobs.len());
    for job in &jobs {
        let _ = (job.node, job.surface);
        let mat = &scene.materials[job.material];
        let size = job.size as usize;
        let m = job.mesh;
        let (tri_chart, nchart) = charts(m);
        let g = rasterise(m, size, &tri_chart);
        // Metres per UV unit (for pattern scale) from edge lengths.
        let (mut l3, mut l2) = (0.0f64, 0.0f64);
        for t in m.indices.chunks_exact(3) {
            for k in 0..3 {
                let (a, b) = (t[k] as usize, t[(k + 1) % 3] as usize);
                l3 += (Vec3::from(m.positions[a]) - Vec3::from(m.positions[b])).length() as f64;
                l2 += (Vec2::from(m.uvs[a]) - Vec2::from(m.uvs[b])).length() as f64;
            }
        }
        let m_per_uv = if l2 > 0.0 { (l3 / l2) as f32 } else { 1.0 };
        let texel_m = m_per_uv / size as f32;
        // Chart boxes (UV) and sizes (metres).
        let mut boxes = vec![(Vec2::splat(9.0), Vec2::splat(-9.0)); nchart];
        for (t, tri) in m.indices.chunks_exact(3).enumerate() {
            let c = tri_chart[t] as usize;
            for &v in tri {
                let uv = Vec2::from(m.uvs[v as usize]);
                boxes[c].0 = boxes[c].0.min(uv);
                boxes[c].1 = boxes[c].1.max(uv);
            }
        }
        let border = border_field(&g);
        // The whole part as a solid, for telling exposed edges from buried.
        let part = Bvh::new(
            scene.nodes[job.node]
                .surfaces
                .iter()
                .filter(|s| scene.materials[s.material].opacity >= 0.9)
                .flat_map(|s| {
                    s.mesh
                        .indices
                        .chunks_exact(3)
                        .map(|t| [0, 1, 2].map(|k| Vec3::from(s.mesh.positions[t[k] as usize])))
                })
                .collect(),
        );
        let edges = Edges::new(m, &|p| part.inside(p));
        let normal_w = |n: Vec3| job.world.transform_vector3(n).normalize_or(Vec3::Z);
        // Ambient occlusion on a half-resolution grid.
        let half = size.div_ceil(2);
        let ao_short = 0.25 * scale.max(0.6);
        let ao_long = 1.6 * scale;
        let ao: Vec<(f32, f32)> = (0..half * half)
            .into_par_iter()
            .map(|bi| {
                let (bx, by) = (bi % half, bi / half);
                let mut idx = None;
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let (x, y) = (bx * 2 + dx, by * 2 + dy);
                    if x < size && y < size && g.chart[y * size + x] >= 0 {
                        idx = Some(y * size + x);
                        break;
                    }
                }
                let Some(i) = idx else { return (1.0, 1.0) };
                let n = normal_w(g.n[i]);
                let p = job.world.transform_point3(g.p[i]) + n * 0.004;
                let (mut hit_s, mut hit_l) = (0, 0);
                const NS: u32 = 20;
                const NL: u32 = 8;
                for k in 0..NS {
                    let h = hash3(bi as i32, k as i32, 1, job.key as u32);
                    let d =
                        cosine_dir(n, (k as f32 + unit(h)) / NS as f32, unit(h.rotate_left(16)));
                    if bvh.occluded(p, d, ao_short) {
                        hit_s += 1;
                    }
                }
                for k in 0..NL {
                    let h = hash3(bi as i32, k as i32, 2, job.key as u32);
                    let d =
                        cosine_dir(n, (k as f32 + unit(h)) / NL as f32, unit(h.rotate_left(16)));
                    if bvh.occluded(p, d, ao_long) {
                        hit_l += 1;
                    }
                }
                (
                    1.0 - hit_s as f32 / NS as f32,
                    1.0 - hit_l as f32 / NL as f32,
                )
            })
            .collect();
        let ao_at = |x: usize, y: usize| -> (f32, f32) {
            // 3x3 blur over the half grid.
            let (bx, by) = ((x / 2) as i32, (y / 2) as i32);
            let (mut a, mut b, mut n) = (0.0, 0.0, 0.0);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (cx, cy) = (bx + dx, by + dy);
                    if cx < 0 || cy < 0 || cx >= half as i32 || cy >= half as i32 {
                        continue;
                    }
                    let v = ao[cy as usize * half + cx as usize];
                    a += v.0;
                    b += v.1;
                    n += 1.0;
                }
            }
            (a / n, b / n)
        };
        let recipe = Recipe {
            finish: mat.finish,
            color: Vec3::from(mat.base_color),
            rough: mat.roughness,
            metal: mat.metallic,
            wear: mat.wear,
            layers: mat.layers,
            condition: scene.condition,
            base: base_tex[job.material].as_deref(),
            tile: library::default_tile(mat.finish),
            rust: rust.as_deref(),
            mud: mud.as_deref(),
            seed: job.material as u32 * 7919 + 13,
        };
        // Shade.
        let texels: Vec<Option<crate::materials::Texel>> = (0..size * size)
            .into_par_iter()
            .map(|i| {
                let c = g.chart[i];
                if c < 0 {
                    return None;
                }
                let (x, y) = (i % size, i / size);
                let uv = Vec2::new(
                    (x as f32 + 0.5) / size as f32,
                    (y as f32 + 0.5) / size as f32,
                );
                let q = Vec2::new(uv.x, 1.0 - uv.y) * m_per_uv;
                let bv = border[i];
                let bq = Vec2::new(bv.x, -bv.y);
                let bdir = if bq.length_squared() > 1e-6 {
                    bq.normalize().perp()
                } else {
                    Vec2::X
                };
                let (bmin, bmax) = boxes[c as usize];
                let span = (bmax - bmin).max(Vec2::splat(1e-6));
                let local = (uv - bmin) / span;
                let (a1, a2) = ao_at(x, y);
                let (rub, rub_c) = rubbed(&scene.rubs, job.node, g.p[i], g.n[i]);
                let pw = job.world.transform_point3(g.p[i]);
                let ctx = Ctx {
                    p: g.p[i],
                    pw,
                    nw: normal_w(g.n[i]),
                    q,
                    border_dir: bdir,
                    border: bv.length().min(1e3) * texel_m,
                    edge: edges.distance(g.p[i]),
                    ao: a1,
                    ao_far: a2,
                    rub,
                    rub_c,
                    splash: places.splash(job.node, pw),
                    grease: places.grease(pw),
                    chart_uv: Vec2::new(local.x, 1.0 - local.y),
                    chart_size: span * m_per_uv,
                    scale,
                    texel: texel_m,
                };
                Some(shade(&recipe, &ctx))
            })
            .collect();
        // Height to normals, combined with the library's detail normals.
        let mut albedo = vec![0u8; size * size * 4];
        let mut normal = vec![0u8; size * size * 4];
        let mut orm = vec![0u8; size * size * 4];
        let mut valid = vec![false; size * size];
        let h_at = |x: i32, y: i32, c: i32, fallback: f32| -> f32 {
            if x < 0 || y < 0 || x >= size as i32 || y >= size as i32 {
                return fallback;
            }
            let j = y as usize * size + x as usize;
            if g.chart[j] != c {
                return fallback;
            }
            texels[j].map(|t| t.height).unwrap_or(fallback)
        };
        for i in 0..size * size {
            let Some(t) = texels[i] else { continue };
            let (x, y) = ((i % size) as i32, (i / size) as i32);
            let c = g.chart[i];
            let dhdx =
                (h_at(x + 1, y, c, t.height) - h_at(x - 1, y, c, t.height)) / (2.0 * texel_m);
            // +q.y is up the image.
            let dhdy =
                (h_at(x, y - 1, c, t.height) - h_at(x, y + 1, c, t.height)) / (2.0 * texel_m);
            let nh = Vec3::new(-dhdx, -dhdy, 1.0).normalize();
            let nd = t.detail;
            let n = Vec3::new(nh.x + nd.x, nh.y + nd.y, nh.z * nd.z).normalize();
            albedo[i * 4..i * 4 + 4].copy_from_slice(&[
                encode_srgb(t.albedo.x),
                encode_srgb(t.albedo.y),
                encode_srgb(t.albedo.z),
                255,
            ]);
            normal[i * 4..i * 4 + 4].copy_from_slice(&[
                unorm(n.x * 0.5 + 0.5),
                unorm(n.y * 0.5 + 0.5),
                unorm(n.z * 0.5 + 0.5),
                255,
            ]);
            orm[i * 4..i * 4 + 4].copy_from_slice(&[
                unorm(t.ao),
                unorm(t.rough),
                unorm(t.metal),
                255,
            ]);
            valid[i] = true;
        }
        dilate(
            &mut [&mut albedo, &mut normal, &mut orm],
            &mut valid,
            size,
            8,
        );
        // Fill whatever is still empty with neutral values.
        for i in 0..size * size {
            if !valid[i] {
                albedo[i * 4..i * 4 + 4].copy_from_slice(&[128, 128, 128, 255]);
                normal[i * 4..i * 4 + 4].copy_from_slice(&[128, 128, 255, 255]);
                orm[i * 4..i * 4 + 4].copy_from_slice(&[255, 200, 0, 255]);
            }
        }
        let done = done_texels.fetch_add(size * size, Ordering::Relaxed) + size * size;
        progress(
            0.05 + 0.95 * (done as f64 / total_texels.max(1.0)) as f32,
            &format!("Baked {} ({}x{})", scene.nodes[job.node].name, size, size),
        );
        out.push(Baked {
            key: job.key,
            size: job.size,
            albedo,
            normal,
            orm,
        });
    }
    let index = Index {
        scene_hash: scene_hash(scene, choices),
        entries,
        sources,
        seconds: started.elapsed().as_secs_f32(),
    };
    (out, index)
}

/// Write the maps as PNGs and the index into `dir` (replacing old bakes).
pub fn save(dir: &Path, baked: &[Baked], index: &Index) -> Result<(), String> {
    if dir.exists() {
        for e in std::fs::read_dir(dir).map_err(|e| e.to_string())?.flatten() {
            let p = e.path();
            if p.extension().is_some_and(|x| x == "png") {
                let _ = std::fs::remove_file(p);
            }
        }
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    baked.par_iter().try_for_each(|b| -> Result<(), String> {
        for (name, data) in [
            ("albedo", &b.albedo),
            ("normal", &b.normal),
            ("orm", &b.orm),
        ] {
            image::save_buffer(
                dir.join(format!("{:016x}_{name}.png", b.key)),
                data,
                b.size,
                b.size,
                image::ExtendedColorType::Rgba8,
            )
            .map_err(|e| e.to_string())?;
        }
        Ok(())
    })?;
    std::fs::write(
        dir.join(INDEX_FILE),
        serde_json::to_vec_pretty(index).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}

/// Read a project's bake index, if any.
pub fn load_index(dir: &Path) -> Option<Index> {
    serde_json::from_slice(&std::fs::read(dir.join(INDEX_FILE)).ok()?).ok()
}
