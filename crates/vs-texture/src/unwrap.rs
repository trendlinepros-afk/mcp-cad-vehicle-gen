//! Automatic UV unwrapping: every surface gets its own square texture.
//!
//! Triangles are grouped into charts by which way they face (six box
//! directions) and by connectivity, each chart is projected flat onto its
//! box plane (true scale, no mirroring), and the charts are packed into the
//! square with a few texels of padding. Deterministic: the same mesh always
//! unwraps the same way, so bakes stay valid across rebuilds.

use std::collections::HashMap;

use glam::{Vec2, Vec3};
use vs_scene::{Finish, MeshData, Scene};

/// Padding between charts, in texels (enough for mip levels 0-2 and dilation).
const PAD_TEXELS: f32 = 4.0;

#[derive(Debug, Clone, Copy)]
pub struct Options {
    /// Total texels the whole machine may use (all surfaces' squares summed).
    pub budget_texels: f64,
    /// Smallest and largest texture side in pixels.
    pub min_size: u32,
    pub max_size: u32,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            budget_texels: 20.0e6,
            min_size: 64,
            max_size: 2048,
        }
    }
}

/// Wanted detail (pixels per metre) for a finish: upholstery and screens
/// are seen close up and need stitch-level detail.
pub fn density_for(f: Finish) -> f32 {
    match f {
        Finish::Leather | Finish::Fabric => 900.0,
        Finish::Screen => 1400.0,
        Finish::Plastic | Finish::FloorMat => 600.0,
        Finish::TreadPlate => 500.0,
        Finish::Glass => 160.0,
        _ => 360.0,
    }
}

fn face_bucket(n: Vec3) -> u8 {
    let a = n.abs();
    if a.x >= a.y && a.x >= a.z {
        if n.x >= 0.0 {
            0
        } else {
            1
        }
    } else if a.y >= a.z {
        if n.y >= 0.0 {
            2
        } else {
            3
        }
    } else if n.z >= 0.0 {
        4
    } else {
        5
    }
}

/// Planar coordinates on a bucket's plane, oriented as seen from outside
/// (right-handed, never mirrored; "up" is +Z on the side planes).
pub fn project(bucket: u8, p: Vec3) -> Vec2 {
    match bucket {
        0 => Vec2::new(p.y, p.z),
        1 => Vec2::new(-p.y, p.z),
        2 => Vec2::new(-p.x, p.z),
        3 => Vec2::new(p.x, p.z),
        4 => Vec2::new(p.x, p.y),
        _ => Vec2::new(p.x, -p.y),
    }
}

/// Surface area of a mesh (m²).
pub fn area(m: &MeshData) -> f32 {
    m.indices
        .chunks_exact(3)
        .map(|t| {
            let p = |i: u32| Vec3::from(m.positions[i as usize]);
            (p(t[1]) - p(t[0])).cross(p(t[2]) - p(t[0])).length() * 0.5
        })
        .sum()
}

struct Chart {
    tris: Vec<usize>,
    bucket: u8,
    min: Vec2,
    max: Vec2,
    /// Placement of `min` in the atlas (metres).
    offset: Vec2,
}

/// Unwrap one mesh into a square of `size` pixels at about `density`
/// pixels per metre. Returns the mesh with UVs (vertices split at chart
/// borders) and the size actually used.
pub fn unwrap(mesh: &MeshData, density: f32, opts: &Options) -> (MeshData, u32) {
    let ntri = mesh.indices.len() / 3;
    if ntri == 0 {
        return (mesh.clone(), 0);
    }
    let pos = |i: u32| Vec3::from(mesh.positions[i as usize]);
    // Weld by position so charts connect across split normals.
    let mut weld: HashMap<[i64; 3], u32> = HashMap::new();
    let welded: Vec<u32> = mesh
        .positions
        .iter()
        .map(|p| {
            let key = p.map(|v| (v as f64 * 1e5).round() as i64);
            let next = weld.len() as u32;
            *weld.entry(key).or_insert(next)
        })
        .collect();
    let buckets: Vec<u8> = (0..ntri)
        .map(|t| {
            let [a, b, c] = [0, 1, 2].map(|k| mesh.indices[t * 3 + k]);
            let n = (pos(b) - pos(a)).cross(pos(c) - pos(a));
            let n = if n.length_squared() > 1e-20 {
                n
            } else {
                Vec3::from(mesh.normals[a as usize])
            };
            face_bucket(n)
        })
        .collect();
    // Edge -> triangles.
    let mut edges: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
    for t in 0..ntri {
        for k in 0..3 {
            let a = welded[mesh.indices[t * 3 + k] as usize];
            let b = welded[mesh.indices[t * 3 + (k + 1) % 3] as usize];
            edges.entry((a.min(b), a.max(b))).or_default().push(t);
        }
    }
    // Flood fill charts of same-facing connected triangles.
    let mut chart_of = vec![usize::MAX; ntri];
    let mut charts: Vec<Chart> = Vec::new();
    for seed in 0..ntri {
        if chart_of[seed] != usize::MAX {
            continue;
        }
        let id = charts.len();
        let bucket = buckets[seed];
        let mut stack = vec![seed];
        chart_of[seed] = id;
        let mut tris = Vec::new();
        while let Some(t) = stack.pop() {
            tris.push(t);
            for k in 0..3 {
                let a = welded[mesh.indices[t * 3 + k] as usize];
                let b = welded[mesh.indices[t * 3 + (k + 1) % 3] as usize];
                if let Some(list) = edges.get(&(a.min(b), a.max(b))) {
                    for &o in list {
                        if chart_of[o] == usize::MAX && buckets[o] == bucket {
                            chart_of[o] = id;
                            stack.push(o);
                        }
                    }
                }
            }
        }
        tris.sort_unstable();
        let (mut min, mut max) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
        for &t in &tris {
            for k in 0..3 {
                let q = project(bucket, pos(mesh.indices[t * 3 + k]));
                min = min.min(q);
                max = max.max(q);
            }
        }
        charts.push(Chart {
            tris,
            bucket,
            min,
            max,
            offset: Vec2::ZERO,
        });
    }
    // Texture size from area and wanted density.
    let total: f32 = charts
        .iter()
        .map(|c| (c.max - c.min).max(Vec2::splat(1e-4)))
        .map(|d| d.x * d.y)
        .sum();
    let side_m = (total * 1.25).sqrt().max(1e-3);
    let size = ((side_m * density / 64.0).ceil() as u32 * 64).clamp(opts.min_size, opts.max_size);
    let eff = size as f32 / side_m;
    let pad = PAD_TEXELS / eff;
    // Shelf packing, tallest first; widen the shelf until roughly square.
    let mut order: Vec<usize> = (0..charts.len()).collect();
    order.sort_by(|&a, &b| {
        let ha = charts[a].max.y - charts[a].min.y;
        let hb = charts[b].max.y - charts[b].min.y;
        hb.total_cmp(&ha).then(a.cmp(&b))
    });
    let dims: Vec<Vec2> = charts
        .iter()
        .map(|c| c.max - c.min + Vec2::splat(pad))
        .collect();
    let widest = dims.iter().map(|d| d.x).fold(0.0f32, f32::max);
    let pack = |width: f32, place: &mut dyn FnMut(usize, Vec2)| -> f32 {
        let (mut x, mut y, mut row_h) = (0.0f32, 0.0f32, 0.0f32);
        for &i in &order {
            let d = dims[i];
            if x + d.x > width && x > 0.0 {
                y += row_h;
                x = 0.0;
                row_h = 0.0;
            }
            place(i, Vec2::new(x + pad * 0.5, y + pad * 0.5));
            x += d.x;
            row_h = row_h.max(d.y);
        }
        y + row_h
    };
    let mut width = side_m.max(widest);
    for _ in 0..12 {
        let h = pack(width, &mut |_, _| {});
        if h <= width * 1.02 {
            break;
        }
        width *= ((h / width).sqrt()).max(1.03);
    }
    let mut offsets = vec![Vec2::ZERO; charts.len()];
    let height = pack(width, &mut |i, at| offsets[i] = at);
    for (c, o) in charts.iter_mut().zip(offsets) {
        c.offset = o;
    }
    let side = width.max(height);
    // New vertices per (vertex, chart).
    let mut out = MeshData::default();
    let mut remap: HashMap<(u32, usize), u32> = HashMap::new();
    let mut indices = vec![0u32; mesh.indices.len()];
    for (ci, c) in charts.iter().enumerate() {
        for &t in &c.tris {
            for k in 0..3 {
                let v = mesh.indices[t * 3 + k];
                let idx = *remap.entry((v, ci)).or_insert_with(|| {
                    let q = project(c.bucket, pos(v)) - c.min + c.offset;
                    out.positions.push(mesh.positions[v as usize]);
                    out.normals.push(mesh.normals[v as usize]);
                    out.uvs.push([q.x / side, 1.0 - q.y / side]);
                    (out.positions.len() - 1) as u32
                });
                indices[t * 3 + k] = idx;
            }
        }
    }
    out.indices = indices;
    (out, size)
}

fn mesh_key(m: &MeshData, material: usize) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ material as u64;
    let mut eat = |v: u32| {
        h ^= v as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    };
    eat(m.indices.len() as u32);
    for p in &m.positions {
        for c in p {
            eat(c.to_bits());
        }
    }
    for &i in &m.indices {
        eat(i);
    }
    h
}

/// Unwrap every surface of the scene (in place). Identical meshes with the
/// same material (track shoes, rollers, bolts) unwrap identically and later
/// share one texture. Sizes are scaled so the whole machine fits the budget.
pub fn unwrap_scene(scene: &mut Scene, opts: &Options) {
    // Unique surfaces and their wanted texel counts.
    let mut unique: HashMap<u64, (f32, f32)> = HashMap::new(); // key -> (area, density)
    for n in &scene.nodes {
        for s in &n.surfaces {
            if s.mesh.indices.is_empty() {
                continue;
            }
            let key = mesh_key(&s.mesh, s.material);
            let d = density_for(scene.materials[s.material].finish);
            unique.entry(key).or_insert_with(|| (area(&s.mesh), d));
        }
    }
    let wanted: f64 = unique
        .values()
        .map(|(a, d)| (*a as f64 * 1.25) * (*d as f64).powi(2))
        .sum();
    let scale = if wanted > opts.budget_texels {
        (opts.budget_texels / wanted).sqrt() as f32
    } else {
        1.0
    };
    let mut done: HashMap<u64, (MeshData, u32)> = HashMap::new();
    for n in &mut scene.nodes {
        for s in &mut n.surfaces {
            if s.mesh.indices.is_empty() || !s.mesh.uvs.is_empty() {
                continue;
            }
            let key = mesh_key(&s.mesh, s.material);
            let (mesh, size) = done
                .entry(key)
                .or_insert_with(|| {
                    let d = unique[&key].1 * scale;
                    unwrap(&s.mesh, d, opts)
                })
                .clone();
            s.mesh = mesh;
            s.texture_size = size;
        }
    }
}

/// Key identifying a surface's texture: the same for identical surfaces.
pub fn surface_key(m: &MeshData, material: usize) -> u64 {
    mesh_key(m, material)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube() -> MeshData {
        // 24-vertex cube (split normals), 1 m.
        let mut m = MeshData::default();
        let faces: [([f32; 3], [f32; 3], [f32; 3]); 6] = [
            ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
            ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
            ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
            ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
            ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
            ([0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]),
        ];
        for (n, u, v) in faces {
            let (n, u, v) = (Vec3::from(n), Vec3::from(u), Vec3::from(v));
            let base = m.positions.len() as u32;
            for (a, b) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
                m.positions.push((n * 0.5 + u * a + v * b).to_array());
                m.normals.push(n.to_array());
            }
            m.indices
                .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
        m
    }

    #[test]
    fn cube_unwraps_into_six_non_overlapping_charts() {
        let (m, size) = unwrap(&cube(), 256.0, &Options::default());
        assert_eq!(m.uvs.len(), m.positions.len());
        assert!(size >= 64);
        assert!(m
            .uvs
            .iter()
            .all(|uv| (0.0..=1.0).contains(&uv[0]) && (0.0..=1.0).contains(&uv[1])));
        // Chart boxes don't overlap.
        let mut boxes: Vec<(Vec2, Vec2)> = Vec::new();
        for f in 0..6 {
            let uv: Vec<Vec2> = (0..4)
                .map(|k| Vec2::from(m.uvs[m.indices[f * 6 + [0, 1, 2, 5][k]] as usize]))
                .collect();
            let lo = uv.iter().fold(Vec2::splat(9.0), |a, b| a.min(*b));
            let hi = uv.iter().fold(Vec2::splat(-9.0), |a, b| a.max(*b));
            boxes.push((lo, hi));
        }
        for i in 0..6 {
            for j in i + 1..6 {
                let (a, b) = (boxes[i], boxes[j]);
                let overlap = a.0.x < b.1.x - 1e-4
                    && b.0.x < a.1.x - 1e-4
                    && a.0.y < b.1.y - 1e-4
                    && b.0.y < a.1.y - 1e-4;
                assert!(!overlap, "charts {i} and {j} overlap");
            }
        }
    }

    #[test]
    fn unwrapping_is_deterministic() {
        let a = unwrap(&cube(), 300.0, &Options::default());
        let b = unwrap(&cube(), 300.0, &Options::default());
        assert_eq!(a.0, b.0);
        assert_eq!(a.1, b.1);
    }
}
