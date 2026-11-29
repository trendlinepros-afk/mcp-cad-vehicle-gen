//! Smooth, organic shapes generated directly as meshes (any kernel):
//! true rounded boxes, upholstered cushions that crown and bulge, piping,
//! bellows and lathe-turned parts. These replace "rounded boxes" wherever a
//! real part is soft or moulded, so nothing reads as blocky.

use std::collections::HashMap;

use glam::{Quat, Vec2, Vec3};
use vs_scene::MeshData;

/// Move and turn a mesh (rotation first, then translation).
pub fn place(mut m: MeshData, rot: Quat, at: Vec3) -> MeshData {
    for p in &mut m.positions {
        *p = (rot * Vec3::from(*p) + at).to_array();
    }
    for n in &mut m.normals {
        *n = (rot * Vec3::from(*n)).normalize_or_zero().to_array();
    }
    m
}

/// Recompute smooth vertex normals, welding vertices that share a position
/// (so grids meeting at an edge shade as one surface).
pub fn smooth_normals(m: &mut MeshData) {
    let key = |p: [f32; 3]| p.map(|v| (v * 1e5).round() as i64);
    let mut acc: HashMap<[i64; 3], Vec3> = HashMap::new();
    for t in m.indices.chunks_exact(3) {
        let p = [0, 1, 2].map(|k| Vec3::from(m.positions[t[k] as usize]));
        let n = (p[1] - p[0]).cross(p[2] - p[0]); // area-weighted
        for &v in t {
            *acc.entry(key(m.positions[v as usize]))
                .or_insert(Vec3::ZERO) += n;
        }
    }
    for (i, p) in m.positions.iter().enumerate() {
        if let Some(n) = acc.get(&key(*p)) {
            let n = n.normalize_or_zero();
            if n != Vec3::ZERO {
                m.normals[i] = n.to_array();
            }
        }
    }
}

/// Sample positions along one axis of half-size `h` with rounding radius
/// `r`: dense in the rounded bands, `flat` steps across the middle.
fn axis_samples(h: f32, r: f32, band: usize, flat: usize) -> Vec<f32> {
    let r = r.min(h);
    let mut v = Vec::new();
    for i in 0..band {
        // Cosine spacing so the arc gets even angular steps.
        let a = (i as f32 / band as f32) * std::f32::consts::FRAC_PI_2;
        v.push(-h + r * (1.0 - a.cos()));
    }
    let inner = h - r;
    for i in 0..=flat {
        v.push(-inner + 2.0 * inner * i as f32 / flat as f32);
    }
    for i in (0..band).rev() {
        let a = (i as f32 / band as f32) * std::f32::consts::FRAC_PI_2;
        v.push(h - r * (1.0 - a.cos()));
    }
    v.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    v
}

/// Shape options for [`rounded`].
#[derive(Debug, Clone, Copy)]
pub struct Soft {
    /// Edge radius.
    pub radius: f32,
    /// How far the +Z face domes up in the middle (upholstery, roofs).
    pub crown: f32,
    /// How far the side faces bow outward in the middle.
    pub bulge: f32,
    /// Grid density across flat areas (metres per step).
    pub step: f32,
}

impl Soft {
    pub fn round(radius: f32) -> Self {
        Self {
            radius,
            crown: 0.0,
            bulge: 0.0,
            step: 0.05,
        }
    }

    pub fn cushion(radius: f32, crown: f32, bulge: f32) -> Self {
        Self {
            radius,
            crown,
            bulge,
            step: 0.06,
        }
    }
}

/// A box of `size` centred on the origin with truly rounded edges and
/// corners (and optional crown and bulge), smooth-shaded.
pub fn rounded(size: [f32; 3], soft: Soft) -> MeshData {
    let h = Vec3::from(size) * 0.5;
    let r = soft.radius.min(h.min_element() * 0.98).max(0.0005);
    // Arc steps: enough for a smooth silhouette at that radius, no more.
    let band = ((r / 0.006).ceil() as usize).clamp(2, 4);
    // Flat faces need no subdivision; crowned or bulging ones do.
    let curved = soft.crown != 0.0 || soft.bulge != 0.0;
    let steps = |len: f32| {
        if curved {
            ((len / soft.step).ceil() as usize).clamp(2, 24)
        } else {
            1
        }
    };
    let xs = axis_samples(h.x, r, band, steps(size[0]));
    let ys = axis_samples(h.y, r, band, steps(size[1]));
    let zs = axis_samples(h.z, r, band, steps(size[2]));
    let inner = h - Vec3::splat(r);
    let mut m = MeshData::default();
    // Six faces: (fixed axis, sign, u axis, v axis) oriented outward.
    let faces: [(usize, f32, usize, usize); 6] = [
        (0, 1.0, 1, 2),
        (0, -1.0, 2, 1),
        (1, 1.0, 2, 0),
        (1, -1.0, 0, 2),
        (2, 1.0, 0, 1),
        (2, -1.0, 1, 0),
    ];
    let samples = [&xs, &ys, &zs];
    for (axis, sign, ua, va) in faces {
        let (us, vs) = (samples[ua], samples[va]);
        let base = m.positions.len() as u32;
        for &v in vs.iter() {
            for &u in us.iter() {
                let mut p = Vec3::ZERO;
                p[axis] = sign * h[axis];
                p[ua] = u;
                p[va] = v;
                let c = p.clamp(-inner, inner);
                let n = (p - c).normalize_or(Vec3::Z);
                let mut q = c + n * r;
                // Crown on top, bulge on the sides, fading toward the edges.
                let fx = 1.0 - (q.x / h.x).powi(2);
                let fy = 1.0 - (q.y / h.y).powi(2);
                let fz = 1.0 - (q.z / h.z).powi(2);
                if soft.crown != 0.0 && n.z > 0.0 {
                    q.z += soft.crown * fx.max(0.0) * fy.max(0.0) * n.z.powf(0.7);
                }
                if soft.bulge != 0.0 {
                    let side = Vec2::new(n.x, n.y);
                    let k = side.length();
                    if k > 1e-4 {
                        let along = if n.x.abs() > n.y.abs() { fy } else { fx };
                        let d = soft.bulge * along.max(0.0) * fz.max(0.0) * k;
                        q.x += n.x / k * d;
                        q.y += n.y / k * d;
                    }
                }
                m.positions.push(q.to_array());
                m.normals.push(n.to_array());
            }
        }
        let nu = us.len() as u32;
        for j in 0..vs.len() as u32 - 1 {
            for i in 0..nu - 1 {
                let a = base + j * nu + i;
                m.indices
                    .extend([a, a + 1, a + nu + 1, a, a + nu + 1, a + nu]);
            }
        }
    }
    if soft.crown != 0.0 || soft.bulge != 0.0 {
        smooth_normals(&mut m);
    }
    m
}

/// Sweep a circle of `radius` along `path` (piping, welts, bent rods).
pub fn sweep(path: &[Vec3], closed: bool, radius: f32, segs: usize) -> MeshData {
    let n = path.len();
    let mut m = MeshData::default();
    if n < 2 {
        return m;
    }
    let tangent = |i: usize| -> Vec3 {
        let (a, b) = if closed {
            (path[(i + n - 1) % n], path[(i + 1) % n])
        } else {
            (path[i.saturating_sub(1)], path[(i + 1).min(n - 1)])
        };
        (b - a).normalize_or(Vec3::X)
    };
    // Parallel-transported frame.
    let mut normal = tangent(0).any_orthonormal_vector();
    for (i, &pt) in path.iter().enumerate() {
        let t = tangent(i);
        normal = (normal - t * normal.dot(t)).normalize_or(t.any_orthonormal_vector());
        let bin = t.cross(normal);
        for k in 0..segs {
            let a = std::f32::consts::TAU * k as f32 / segs as f32;
            let d = normal * a.cos() + bin * a.sin();
            m.positions.push((pt + d * radius).to_array());
            m.normals.push(d.to_array());
        }
    }
    let rings = if closed { n } else { n - 1 };
    if !closed {
        // Flat end caps so the tube is a closed solid.
        for (i, dir) in [(0usize, -tangent(0)), (n - 1, tangent(n - 1))] {
            let centre = m.positions.len() as u32;
            m.positions.push(path[i].to_array());
            m.normals.push(dir.to_array());
            for k in 0..segs {
                let p = m.positions[i * segs + k];
                m.positions.push(p);
                m.normals.push(dir.to_array());
            }
            for k in 0..segs as u32 {
                let (a, b) = (centre + 1 + k, centre + 1 + (k + 1) % segs as u32);
                if i == 0 {
                    m.indices.extend([centre, b, a]);
                } else {
                    m.indices.extend([centre, a, b]);
                }
            }
        }
    }
    for i in 0..rings {
        let j = (i + 1) % n;
        for k in 0..segs {
            let k2 = (k + 1) % segs;
            let (a, b, c, d) = (
                (i * segs + k) as u32,
                (i * segs + k2) as u32,
                (j * segs + k2) as u32,
                (j * segs + k) as u32,
            );
            m.indices.extend([a, b, c, a, c, d]);
        }
    }
    m
}

/// The perimeter of a rounded rectangle (half sizes `hx`, `hy`, corner
/// radius `r`) at height `z`, counter-clockwise.
pub fn rounded_rect(hx: f32, hy: f32, r: f32, z: f32, per_corner: usize) -> Vec<Vec3> {
    let r = r.min(hx).min(hy);
    let mut pts = Vec::new();
    for (cx, cy, a0) in [
        (hx - r, hy - r, 0.0f32),
        (-(hx - r), hy - r, 90.0),
        (-(hx - r), -(hy - r), 180.0),
        (hx - r, -(hy - r), 270.0),
    ] {
        for i in 0..=per_corner {
            let a = (a0 + 90.0 * i as f32 / per_corner as f32).to_radians();
            pts.push(Vec3::new(cx + r * a.cos(), cy + r * a.sin(), z));
        }
    }
    pts
}

/// Turn a profile of (radius, z) points about the Z axis. Profiles that
/// start or end on the axis close themselves.
pub fn lathe(profile: &[(f32, f32)], segs: usize) -> MeshData {
    let mut m = MeshData::default();
    let n = profile.len();
    for (i, &(r, z)) in profile.iter().enumerate() {
        // Profile normal from neighbours (outward, in the r-z plane).
        let (a, b) = (profile[i.saturating_sub(1)], profile[(i + 1).min(n - 1)]);
        let (dr, dz) = (b.0 - a.0, b.1 - a.1);
        let (nr, nz) = {
            let l = (dr * dr + dz * dz).sqrt().max(1e-9);
            (dz / l, -dr / l)
        };
        for k in 0..segs {
            let t = std::f32::consts::TAU * k as f32 / segs as f32;
            let (s, c) = t.sin_cos();
            m.positions.push([r * c, r * s, z]);
            m.normals.push([nr * c, nr * s, nz]);
        }
    }
    for i in 0..n - 1 {
        for k in 0..segs {
            let k2 = (k + 1) % segs;
            let (a, b, c, d) = (
                (i * segs + k) as u32,
                (i * segs + k2) as u32,
                ((i + 1) * segs + k2) as u32,
                ((i + 1) * segs + k) as u32,
            );
            m.indices.extend([a, b, c, a, c, d]);
        }
    }
    // Close open ends with flat caps.
    for (i, down) in [(0usize, true), (n - 1, false)] {
        let (r, z) = profile[i];
        if r <= 1e-6 {
            continue;
        }
        let nz = if down { -1.0 } else { 1.0 };
        let centre = m.positions.len() as u32;
        m.positions.push([0.0, 0.0, z]);
        m.normals.push([0.0, 0.0, nz]);
        for k in 0..segs {
            let t = std::f32::consts::TAU * k as f32 / segs as f32;
            m.positions.push([r * t.cos(), r * t.sin(), z]);
            m.normals.push([0.0, 0.0, nz]);
        }
        for k in 0..segs as u32 {
            let (a, b) = (centre + 1 + k, centre + 1 + (k + 1) % segs as u32);
            if down {
                m.indices.extend([centre, b, a]);
            } else {
                m.indices.extend([centre, a, b]);
            }
        }
    }
    m
}

/// Rubber bellows (joystick boots, gaiters): `folds` rounded pleats from
/// radius `r0` at the bottom to `r1` at the top.
pub fn bellows(r0: f32, r1: f32, height: f32, folds: usize, depth: f32) -> MeshData {
    let steps = folds * 8;
    let profile: Vec<(f32, f32)> = (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let fold = (t * folds as f32 * std::f32::consts::PI).sin().abs();
            (r0 + (r1 - r0) * t + depth * fold, t * height)
        })
        .collect();
    let mut m = lathe(&profile, 32);
    smooth_normals(&mut m);
    m
}

/// Add `b` into `a`.
pub fn merge(a: &mut MeshData, b: MeshData) {
    let base = a.positions.len() as u32;
    a.positions.extend(b.positions);
    a.normals.extend(b.normals);
    a.indices.extend(b.indices.iter().map(|i| i + base));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn closed(m: &MeshData) -> bool {
        // Every welded edge shared by exactly two triangles.
        let key = |i: u32| m.positions[i as usize].map(|v| (v * 1e4).round() as i64);
        let mut edges: HashMap<([i64; 3], [i64; 3]), i32> = HashMap::new();
        for t in m.indices.chunks_exact(3) {
            for k in 0..3 {
                let (a, b) = (key(t[k]), key(t[(k + 1) % 3]));
                if a == b {
                    continue;
                }
                let e = if a < b { (a, b) } else { (b, a) };
                *edges.entry(e).or_insert(0) += 1;
            }
        }
        edges.values().all(|&c| c == 2)
    }

    #[test]
    fn rounded_box_is_closed_and_sized() {
        let m = rounded([0.4, 0.3, 0.1], Soft::round(0.03));
        assert!(closed(&m));
        let max = m
            .positions
            .iter()
            .fold(Vec3::splat(-9.0), |a, p| a.max(Vec3::from(*p)));
        assert!((max - Vec3::new(0.2, 0.15, 0.05)).abs().max_element() < 1e-4);
        // Normals point outward.
        for (p, n) in m.positions.iter().zip(&m.normals) {
            assert!(Vec3::from(*p).dot(Vec3::from(*n)) > 0.0);
        }
    }

    #[test]
    fn cushions_crown_and_stay_closed() {
        let m = rounded([0.4, 0.3, 0.08], Soft::cushion(0.03, 0.015, 0.008));
        assert!(closed(&m));
        let top = m.positions.iter().map(|p| p[2]).fold(f32::MIN, f32::max);
        assert!(top > 0.04 + 0.012, "crowned top {top}");
    }

    #[test]
    fn lathe_and_bellows_have_outward_normals() {
        let m = bellows(0.035, 0.018, 0.05, 4, 0.004);
        for (p, n) in m.positions.iter().zip(&m.normals) {
            let radial = Vec2::new(p[0], p[1]);
            if radial.length() > 1e-3 {
                assert!(radial.dot(Vec2::new(n[0], n[1])) >= -1e-3);
            }
        }
    }
}
