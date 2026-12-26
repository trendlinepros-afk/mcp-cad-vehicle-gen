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

/// A face of a growing hull: its corners, its plane in whole grid steps,
/// and its outward direction (length 1).
struct Face {
    at: [usize; 3],
    n: [i64; 3],
    d: i128,
    out: DVec3,
}

/// The convex hull of `pts` (None when they span no volume).
pub fn hull(pts: &[DVec3]) -> Option<Hull> {
    grow(pts, usize::MAX)
}

/// The convex hull of `pts` over at most `most` of them: from the four
/// farthest apart, the point that sticks out most is added each time, so
/// what a budget leaves outside is as little as it can be.
///
/// Sides are judged in whole micrometres with exact arithmetic. With
/// rounded sums, points that lie almost in one plane (every flat plate
/// has them) are seen as above one of its triangles and below the next,
/// and the hull folds over itself and grows faces without end.
fn grow(pts: &[DVec3], most: usize) -> Option<Hull> {
    let lo = pts.iter().fold(DVec3::splat(f64::MAX), |a, b| a.min(*b));
    let hi = pts.iter().fold(DVec3::splat(f64::MIN), |a, b| a.max(*b));
    let size = (hi - lo).max_element();
    if !size.is_finite() || size <= 0.0 {
        return None;
    }
    // Finer than any part needs, and coarse enough for a normal in 64 bits.
    let step = (size / (1u64 << 30) as f64).max(1e-6);
    let mut seen = std::collections::HashSet::with_capacity(pts.len());
    let mut p: Vec<DVec3> = Vec::new();
    let mut g: Vec<[i64; 3]> = Vec::new();
    for &q in pts {
        let at = ((q - lo) / step).round();
        let key = at.to_array().map(|v| v as i64);
        if seen.insert(key) {
            // The whole step, not `q`: a sliver of a face over points moved
            // by even half a step would lean out past its neighbours.
            p.push(lo + at * step);
            g.push(key);
        }
    }
    if p.len() < 4 {
        return None;
    }
    // A first tetrahedron from extreme points.
    let far = |score: &dyn Fn(usize) -> f64| {
        (0..p.len())
            .max_by(|&a, &b| score(a).total_cmp(&score(b)))
            .unwrap_or(0)
    };
    let i0 = 0;
    let i1 = far(&|i| p[i].distance_squared(p[i0]));
    let line = (p[i1] - p[i0]).normalize_or_zero();
    let i2 = far(&|i| (p[i] - p[i0]).cross(line).length());
    let plane = (p[i1] - p[i0]).cross(p[i2] - p[i0]).normalize_or_zero();
    let i3 = far(&|i| plane.dot(p[i] - p[i0]).abs());
    // Flat or straight, but for rounding.
    if plane.dot(p[i3] - p[i0]).abs() < 2.0 * step {
        return None;
    }
    let face = |at: [usize; 3]| {
        let [a, b, c] = at.map(|i| g[i]);
        let u: [i64; 3] = std::array::from_fn(|k| b[k] - a[k]);
        let v: [i64; 3] = std::array::from_fn(|k| c[k] - a[k]);
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let d = (0..3).map(|k| n[k] as i128 * a[k] as i128).sum();
        let out = DVec3::from_array(n.map(|v| v as f64)).normalize_or_zero();
        Face { at, n, d, out }
    };
    let above = |f: &Face, i: usize| {
        let q = g[i];
        (0..3).map(|k| f.n[k] as i128 * q[k] as i128).sum::<i128>() > f.d
    };
    let mut faces: Vec<Face> = Vec::new();
    for (at, other) in [
        ([i0, i1, i2], i3),
        ([i0, i3, i1], i2),
        ([i1, i3, i2], i0),
        ([i2, i3, i0], i1),
    ] {
        let f = face(at);
        faces.push(if above(&f, other) {
            face([at[0], at[2], at[1]])
        } else {
            f
        });
    }
    // How far each point sticks out, and past which face (its serial
    // number); none once it is inside.
    let reach = |i: usize, f: &Face| {
        above(f, i).then(|| f.out.dot(p[i] - p[f.at[0]]).max(f64::MIN_POSITIVE))
    };
    let farther = |a: &mut Option<(f64, usize)>, d: f64, id: usize| {
        if a.is_none_or(|b| d > b.0) {
            *a = Some((d, id));
        }
    };
    let mut faces: Vec<(usize, Face)> = faces.into_iter().enumerate().collect();
    let mut next = faces.len();
    let mut outside: Vec<Option<(f64, usize)>> = (0..p.len())
        .map(|i| {
            let mut best = None;
            for (id, f) in &faces {
                if let Some(d) = reach(i, f) {
                    farther(&mut best, d, *id);
                }
            }
            best
        })
        .collect();
    let mut edges = std::collections::BTreeSet::new();
    for _ in 4..most {
        let Some((i, _)) = outside
            .iter()
            .enumerate()
            .filter_map(|(i, o)| Some((i, (*o)?.0)))
            .max_by(|a, b| a.1.total_cmp(&b.1))
        else {
            break;
        };
        // The faces this point sees go; their outline is joined to it.
        edges.clear();
        let first_new = next;
        faces.retain(|(_, f)| {
            if !above(f, i) {
                return true;
            }
            let [a, b, c] = f.at;
            for e in [(a, b), (b, c), (c, a)] {
                if !edges.remove(&(e.1, e.0)) {
                    edges.insert(e);
                }
            }
            false
        });
        for &(a, b) in &edges {
            faces.push((next, face([a, b, i])));
            next += 1;
        }
        // Serial numbers only rise, so `faces` is sorted by them.
        let new_from = faces.partition_point(|f| f.0 < first_new);
        for (q, o) in outside.iter_mut().enumerate() {
            let Some((_, id)) = *o else { continue };
            let stands = faces[..new_from].binary_search_by_key(&id, |f| f.0).is_ok();
            let look = if stands { new_from } else { 0 };
            if !stands {
                *o = None;
            }
            for (id, f) in &faces[look..] {
                if let Some(d) = reach(q, f) {
                    farther(o, d, *id);
                }
            }
        }
    }
    let faces: Vec<Face> = faces.into_iter().map(|f| f.1).collect();
    // Keep only the points the faces use.
    let mut map = vec![usize::MAX; p.len()];
    let mut points = Vec::new();
    for f in &faces {
        for &i in &f.at {
            if map[i] == usize::MAX {
                map[i] = points.len();
                points.push(p[i]);
            }
        }
    }
    let tris = faces.iter().map(|f| f.at.map(|i| map[i])).collect();
    Some(Hull { points, tris })
}

/// A hull within the point budget.
pub fn bounded(pts: &[DVec3]) -> Option<Hull> {
    grow(pts, MAX_POINTS)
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

    /// A ready-made piece's closed shells, set at `at` as an export sees
    /// them (32-bit positions).
    fn shells_of(json: serde_json::Value, at: Vec3) -> Vec<Vec<[DVec3; 3]>> {
        let d: vs_parts::generators::Detail = serde_json::from_value(json.clone()).unwrap();
        let mut tris: Vec<[DVec3; 3]> = Vec::new();
        for (_, m) in vs_parts::generators::expand(&d).unwrap_or_else(|e| panic!("{json}: {e}")) {
            tris.extend(m.indices.chunks_exact(3).map(|t| {
                [0, 1, 2].map(|k| (Vec3::from(m.positions[t[k] as usize]) + at).as_dvec3())
            }));
        }
        crate::export::shells(&tris)
    }

    /// Plates and bent sheets are full of points that lie almost in one
    /// plane. They used to make a hull grow faces without end (a fender, a
    /// hood without a split: minutes to for ever). Every hull must be a
    /// closed surface over no more faces than its points allow, with every
    /// point of its piece inside it.
    #[test]
    fn bent_plates_get_a_closed_hull_round_all_their_points() {
        use serde_json::json;
        let at = [
            Vec3::ZERO,
            Vec3::new(2.2, 1.04, 0.525),
            Vec3::new(-0.5, -1.09, 0.39),
        ];
        for piece in [
            json!({"kind": "fender"}),
            json!({"kind": "fender", "radius": 0.45, "width": 0.26, "flat_top": 0.88, "stays": 0, "flap": true}),
            json!({"kind": "hood", "split": 0.0}),
            json!({"kind": "hood", "split": 0.01}),
            json!({"kind": "hood"}),
            json!({"kind": "tyre"}),
            json!({"kind": "dump_body"}),
            json!({"kind": "tailgate"}),
            json!({"kind": "cab_shell"}),
            json!({"kind": "counterweight"}),
        ] {
            for at in at {
                let shells = shells_of(piece.clone(), at);
                for s in &shells {
                    let pts: Vec<DVec3> = s.iter().flatten().copied().collect();
                    let Some(h) = hull(&pts) else { continue };
                    assert_eq!(h.tris.len(), 2 * h.points.len() - 4, "{piece}");
                    let mut edges = std::collections::HashSet::new();
                    for t in &h.tris {
                        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                            assert!(edges.insert((a, b)), "{piece}: an edge used twice");
                        }
                    }
                    assert!(edges.iter().all(|&(a, b)| edges.contains(&(b, a))));
                    // Within the budget of 64 points a little may show.
                    let b = bounded(&pts).unwrap();
                    assert!(b.points.len() <= MAX_POINTS);
                    for q in &pts {
                        assert!(h.contains(*q, 3e-6), "{piece}: {q} is outside its hull");
                        assert!(b.contains(*q, 0.02), "{piece}: {q} is far outside");
                    }
                }
                let pieces: Vec<Piece> = shells.into_iter().map(|tris| Piece { tris }).collect();
                let (hulls, _) = body_hulls(&pieces);
                assert!(!hulls.is_empty() && hulls.len() <= MAX_HULLS, "{piece}");
                assert!(hulls.iter().all(|h| h.points.len() <= MAX_POINTS));
            }
        }
    }
}
