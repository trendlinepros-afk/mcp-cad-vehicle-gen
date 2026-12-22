//! Collision for the game: convex hulls that follow a body's solid pieces.
//!
//! Each piece (a closed shell of the body's mesh) gets one hull if it is
//! nearly convex. A piece that isn't (a bucket's curved wrapper, an
//! L-shaped bracket) is cut in two along its longest side, again and again,
//! until each part's hull is mostly solid, so a bucket's bowl stays empty.
//! Thin rods and tubes (rails, hoses), glass and mirrors get none. At most
//! 32 hulls a body (the largest kept) and 64 points a hull.

use glam::{DVec3, Vec3};
use vs_scene::bvh::Bvh;

pub const MAX_HULLS: usize = 32;
pub const MAX_POINTS: usize = 64;

/// A convex hull: its points and outward-wound triangles over them.
#[derive(Debug, Clone)]
pub struct Hull {
    pub points: Vec<DVec3>,
    pub tris: Vec<[usize; 3]>,
}

impl Hull {
    pub fn volume(&self) -> f64 {
        let c = self.points.iter().copied().sum::<DVec3>() / self.points.len().max(1) as f64;
        self.tris
            .iter()
            .map(|t| {
                let [a, b, d] = t.map(|i| self.points[i] - c);
                a.dot(b.cross(d)) / 6.0
            })
            .sum()
    }

    pub fn contains(&self, p: DVec3, eps: f64) -> bool {
        self.tris.iter().all(|t| {
            let [a, b, c] = t.map(|i| self.points[i]);
            let n = (b - a).cross(c - a);
            n.dot(p - a) <= eps * n.length()
        })
    }
}

/// The convex hull of `pts` (None when they span no volume).
pub fn hull(pts: &[DVec3]) -> Option<Hull> {
    // Unique points.
    let mut p: Vec<DVec3> = Vec::new();
    for &q in pts {
        if !p.iter().any(|r| r.distance_squared(q) < 1e-12) {
            p.push(q);
        }
    }
    if p.len() < 4 {
        return None;
    }
    let scale = p
        .iter()
        .fold(DVec3::splat(f64::MIN), |a, b| a.max(*b))
        .distance(p.iter().fold(DVec3::splat(f64::MAX), |a, b| a.min(*b)))
        .max(1e-9);
    let eps = 1e-9 * scale;
    // A first tetrahedron from extreme points.
    let i0 = 0;
    let i1 = (0..p.len()).max_by(|&a, &b| {
        p[a].distance_squared(p[i0])
            .total_cmp(&p[b].distance_squared(p[i0]))
    })?;
    let line = |q: DVec3| (q - p[i0]).cross(p[i1] - p[i0]).length();
    let i2 = (0..p.len()).max_by(|&a, &b| line(p[a]).total_cmp(&line(p[b])))?;
    if line(p[i2]) < eps * scale {
        return None;
    }
    let plane_n = (p[i1] - p[i0]).cross(p[i2] - p[i0]);
    let i3 = (0..p.len()).max_by(|&a, &b| {
        plane_n
            .dot(p[a] - p[i0])
            .abs()
            .total_cmp(&plane_n.dot(p[b] - p[i0]).abs())
    })?;
    if plane_n.dot(p[i3] - p[i0]).abs() < eps * plane_n.length() * scale.max(1e-3) {
        return None;
    }
    let mut faces: Vec<[usize; 3]> = vec![[i0, i1, i2], [i0, i3, i1], [i1, i3, i2], [i2, i3, i0]];
    let centre = (p[i0] + p[i1] + p[i2] + p[i3]) / 4.0;
    for f in &mut faces {
        let n = (p[f[1]] - p[f[0]]).cross(p[f[2]] - p[f[0]]);
        if n.dot(centre - p[f[0]]) > 0.0 {
            f.swap(1, 2);
        }
    }
    let above = |f: &[usize; 3], q: DVec3| {
        let n = (p[f[1]] - p[f[0]]).cross(p[f[2]] - p[f[0]]);
        n.dot(q - p[f[0]]) > eps * n.length()
    };
    for (qi, &q) in p.iter().enumerate() {
        if [i0, i1, i2, i3].contains(&qi) {
            continue;
        }
        let visible: Vec<usize> = (0..faces.len()).filter(|&k| above(&faces[k], q)).collect();
        if visible.is_empty() {
            continue;
        }
        // Horizon: edges of visible faces not shared with another visible face.
        let mut edges: Vec<(usize, usize)> = Vec::new();
        for &k in &visible {
            let f = faces[k];
            for e in [(f[0], f[1]), (f[1], f[2]), (f[2], f[0])] {
                if let Some(at) = edges.iter().position(|&(a, b)| a == e.1 && b == e.0) {
                    edges.swap_remove(at);
                } else {
                    edges.push(e);
                }
            }
        }
        let mut keep: Vec<[usize; 3]> = faces
            .iter()
            .enumerate()
            .filter(|(k, _)| !visible.contains(k))
            .map(|(_, f)| *f)
            .collect();
        for (a, b) in edges {
            keep.push([a, b, qi]);
        }
        faces = keep;
    }
    // Keep only the points the faces use.
    let mut map = vec![usize::MAX; p.len()];
    let mut points = Vec::new();
    for f in &faces {
        for &i in f {
            if map[i] == usize::MAX {
                map[i] = points.len();
                points.push(p[i]);
            }
        }
    }
    let tris = faces.iter().map(|f| f.map(|i| map[i])).collect();
    Some(Hull { points, tris })
}

/// At most `n` points: the extremes first, then each next farthest from
/// those chosen (the hull's shape survives).
pub fn thin(points: &[DVec3], n: usize) -> Vec<DVec3> {
    if points.len() <= n {
        return points.to_vec();
    }
    let mut chosen: Vec<DVec3> = Vec::new();
    for axis in [DVec3::X, DVec3::Y, DVec3::Z] {
        for s in [1.0, -1.0] {
            if let Some(q) = points
                .iter()
                .copied()
                .max_by(|a, b| (a.dot(axis) * s).total_cmp(&(b.dot(axis) * s)))
            {
                if !chosen.contains(&q) {
                    chosen.push(q);
                }
            }
        }
    }
    let mut dist: Vec<f64> = points
        .iter()
        .map(|q| {
            chosen
                .iter()
                .map(|c| c.distance_squared(*q))
                .fold(f64::MAX, f64::min)
        })
        .collect();
    while chosen.len() < n {
        let (i, _) = dist
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap();
        let q = points[i];
        chosen.push(q);
        for (k, d) in dist.iter_mut().enumerate() {
            *d = d.min(points[k].distance_squared(q));
        }
    }
    chosen
}

/// A hull within the point budget.
pub fn bounded(pts: &[DVec3]) -> Option<Hull> {
    let h = hull(pts)?;
    if h.points.len() <= MAX_POINTS {
        return Some(h);
    }
    hull(&thin(&h.points, MAX_POINTS))
}

/// One solid piece of a body: its triangles (already in the body's frame).
pub struct Piece {
    pub tris: Vec<[DVec3; 3]>,
}

/// Rails, hoses, wires: long and thin. They get no collision.
fn thin_rod(lo: DVec3, hi: DVec3) -> bool {
    let mut d = (hi - lo).to_array();
    d.sort_by(f64::total_cmp);
    d[1] < 0.06 && d[2] > 6.0 * d[1]
}

/// How much of the hull of these triangles' points is inside the solid.
fn solid_share(h: &Hull, solid: &Bvh, seed: &mut u64) -> f64 {
    let lo = h
        .points
        .iter()
        .fold(DVec3::splat(f64::MAX), |a, b| a.min(*b));
    let hi = h
        .points
        .iter()
        .fold(DVec3::splat(f64::MIN), |a, b| a.max(*b));
    let mut rnd = || {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        (*seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let (mut tried, mut inside, mut solid_n) = (0, 0, 0);
    while inside < 160 && tried < 4000 {
        tried += 1;
        let q = lo + (hi - lo) * DVec3::new(rnd(), rnd(), rnd());
        if !h.contains(q, 0.0) {
            continue;
        }
        inside += 1;
        if solid.inside(q.as_vec3()) {
            solid_n += 1;
        }
    }
    if inside == 0 {
        1.0
    } else {
        solid_n as f64 / inside as f64
    }
}

/// One candidate collision shape: the triangles it wraps and their hull.
struct Cand {
    tris: Vec<[DVec3; 3]>,
    hull: Hull,
    /// Which solid it belongs to (for the inside test).
    piece: usize,
    /// Share of the hull that is solid (1 = fits the part closely).
    share: f64,
    depth: u32,
    /// Can't be cut further.
    done: bool,
}

/// Cut `tris` in two across the axis that leaves the least empty space
/// (the smallest total hull volume), at the middle of the triangles.
#[allow(clippy::type_complexity)]
fn best_cut(tris: &[[DVec3; 3]]) -> Option<(Vec<[DVec3; 3]>, Vec<[DVec3; 3]>, Hull, Hull)> {
    let mut best: Option<(f64, Vec<[DVec3; 3]>, Vec<[DVec3; 3]>, Hull, Hull)> = None;
    for axis in [DVec3::X, DVec3::Y, DVec3::Z] {
        let mut keys: Vec<f64> = tris
            .iter()
            .map(|t| ((t[0] + t[1] + t[2]) / 3.0).dot(axis))
            .collect();
        keys.sort_by(f64::total_cmp);
        let mid = keys[keys.len() / 2];
        let (a, b): (Vec<_>, Vec<_>) = tris
            .iter()
            .partition(|t| ((t[0] + t[1] + t[2]) / 3.0).dot(axis) < mid);
        if a.is_empty() || b.is_empty() {
            continue;
        }
        let ha = bounded(&a.iter().flatten().copied().collect::<Vec<_>>());
        let hb = bounded(&b.iter().flatten().copied().collect::<Vec<_>>());
        let (Some(ha), Some(hb)) = (ha, hb) else {
            continue;
        };
        let v = ha.volume() + hb.volume();
        if best.as_ref().is_none_or(|b| v < b.0) {
            best = Some((v, a, b, ha, hb));
        }
    }
    best.map(|(_, a, b, ha, hb)| (a, b, ha, hb))
}

impl Hull {
    pub fn area(&self) -> f64 {
        self.tris
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|i| self.points[i]);
                (b - a).cross(c - a).length() * 0.5
            })
            .sum()
    }
}

/// Collision hulls for a body's pieces (at most 32), and how many small
/// ones were left out to stay within that. Each solid piece starts as one
/// hull; the budget then goes to cutting the emptiest ones (a bucket's
/// bowl, an L-shaped bracket) along the axis that removes the most empty
/// space, until every hull fits its part closely or the budget is spent.
/// When there are more pieces than the budget, the smallest by surface
/// are left out (bolts and lugs before plates).
pub fn body_hulls(pieces: &[Piece]) -> (Vec<Hull>, usize) {
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    let mut solids = Vec::new();
    let mut cands: Vec<Cand> = Vec::new();
    for piece in pieces {
        let pts: Vec<DVec3> = piece.tris.iter().flatten().copied().collect();
        if pts.is_empty() {
            continue;
        }
        let lo = pts.iter().fold(DVec3::splat(f64::MAX), |a, b| a.min(*b));
        let hi = pts.iter().fold(DVec3::splat(f64::MIN), |a, b| a.max(*b));
        if thin_rod(lo, hi) {
            continue;
        }
        let Some(hull) = bounded(&pts) else { continue };
        let solid = Bvh::new(
            piece
                .tris
                .iter()
                .map(|t| t.map(|v| v.as_vec3()))
                .collect::<Vec<[Vec3; 3]>>(),
        );
        let share = solid_share(&hull, &solid, &mut seed);
        cands.push(Cand {
            tris: piece.tris.clone(),
            hull,
            piece: solids.len(),
            share,
            depth: 0,
            done: false,
        });
        solids.push(solid);
    }
    let mut dropped = 0;
    if cands.len() > MAX_HULLS {
        cands.sort_by(|a, b| b.hull.area().total_cmp(&a.hull.area()));
        dropped = cands.len() - MAX_HULLS;
        cands.truncate(MAX_HULLS);
    }
    // Cut the hull with the most empty space in it, while the budget lasts.
    while cands.len() < MAX_HULLS {
        let Some(worst) = cands
            .iter()
            .enumerate()
            .filter(|(_, c)| !c.done && c.share <= 0.7 && c.depth < 7 && c.tris.len() >= 8)
            .max_by(|a, b| {
                let e = |c: &Cand| (1.0 - c.share) * c.hull.volume();
                e(a.1).total_cmp(&e(b.1))
            })
            .map(|(i, _)| i)
        else {
            break;
        };
        match best_cut(&cands[worst].tris) {
            Some((a, b, ha, hb)) => {
                let (piece, depth) = (cands[worst].piece, cands[worst].depth + 1);
                let sa = solid_share(&ha, &solids[piece], &mut seed);
                let sb = solid_share(&hb, &solids[piece], &mut seed);
                cands[worst] = Cand {
                    tris: a,
                    hull: ha,
                    piece,
                    share: sa,
                    depth,
                    done: false,
                };
                cands.push(Cand {
                    tris: b,
                    hull: hb,
                    piece,
                    share: sb,
                    depth,
                    done: false,
                });
            }
            None => cands[worst].done = true,
        }
    }
    let mut out: Vec<Hull> = cands.into_iter().map(|c| c.hull).collect();
    out.sort_by(|a, b| b.volume().total_cmp(&a.volume()));
    (out, dropped)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube_tris(lo: DVec3, hi: DVec3) -> Vec<[DVec3; 3]> {
        let v = |i: usize| {
            DVec3::new(
                if i & 1 == 0 { lo.x } else { hi.x },
                if i & 2 == 0 { lo.y } else { hi.y },
                if i & 4 == 0 { lo.z } else { hi.z },
            )
        };
        let faces = [
            [0, 2, 3, 1],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 6, 7, 3],
            [0, 4, 6, 2],
            [1, 3, 7, 5],
        ];
        faces
            .iter()
            .flat_map(|f| [[v(f[0]), v(f[1]), v(f[2])], [v(f[0]), v(f[2]), v(f[3])]])
            .collect()
    }

    #[test]
    fn a_box_is_one_hull_of_its_corners() {
        let t = cube_tris(DVec3::ZERO, DVec3::new(2.0, 1.0, 0.5));
        let (h, dropped) = body_hulls(&[Piece { tris: t }]);
        assert_eq!((h.len(), dropped), (1, 0));
        assert_eq!(h[0].points.len(), 8);
        assert!((h[0].volume() - 1.0).abs() < 1e-9, "{}", h[0].volume());
    }

    #[test]
    fn an_l_shape_is_cut_so_its_corner_stays_empty() {
        // Two boxes welded into one L-shaped shell: floor and back wall.
        let mut t = cube_tris(DVec3::ZERO, DVec3::new(1.0, 1.0, 0.05));
        t.extend(cube_tris(
            DVec3::new(0.0, 0.0, 0.05),
            DVec3::new(0.05, 1.0, 1.0),
        ));
        let (h, _) = body_hulls(&[Piece { tris: t }]);
        assert!(h.len() >= 2, "{}", h.len());
        // The corner of the L's hollow is outside every hull.
        let p = DVec3::new(0.6, 0.5, 0.6);
        assert!(h.iter().all(|x| !x.contains(p, 1e-9)));
    }

    #[test]
    fn rails_get_no_collision_and_points_stay_within_budget() {
        let rail = cube_tris(DVec3::ZERO, DVec3::new(2.0, 0.04, 0.04));
        assert!(body_hulls(&[Piece { tris: rail }]).0.is_empty());
        // A sphere-ish cloud: the hull is thinned to 64 points.
        let pts: Vec<DVec3> = (0..500)
            .map(|i| {
                let a = i as f64 * 2.399963;
                let z = 1.0 - 2.0 * (i as f64 + 0.5) / 500.0;
                let r = (1.0 - z * z).sqrt();
                DVec3::new(r * a.cos(), r * a.sin(), z)
            })
            .collect();
        let h = bounded(&pts).unwrap();
        assert!(h.points.len() <= MAX_POINTS);
        assert!(h.volume() > 3.0, "{}", h.volume());
    }
}
