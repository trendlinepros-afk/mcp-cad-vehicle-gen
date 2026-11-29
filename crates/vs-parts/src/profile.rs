//! Curved, smooth-shaded solids from 2-D outlines: what real machines are
//! made of (bucket wrappers and side plates, booms, ears with pin holes,
//! fenders, hoods). Outlines through a few control points become smooth
//! curves; a point given twice in a row stays a sharp corner.
//!
//! - [`prism`]: a closed outline (with holes) extruded to a thickness, with
//!   truly rounded edges.
//! - [`plate`]: a bent plate: an open curve thickened and run across a width.
//! - [`loft`]: a solid through several outlines along its length (tapers,
//!   flares).
//!
//! All are built in the (u, v, w) frame: outlines in u-v, thickness or
//! length along w, centred on w = 0 (loft sections sit at their own w).

use glam::{Vec2, Vec3};
use vs_scene::MeshData;

/// Turn (radians) above which an outline vertex is a sharp corner.
const CREASE: f32 = 0.6;

/// Smooth an outline through its control points (centripetal Catmull-Rom,
/// about every `spacing` metres). Consecutive duplicate points mark sharp
/// corners: the curve passes through them without rounding.
pub fn spline(points: &[Vec2], closed: bool, spacing: f32) -> Vec<Vec2> {
    // Split at corners (duplicated points) into runs splined separately.
    let mut pts: Vec<Vec2> = Vec::new();
    let mut corner: Vec<bool> = Vec::new();
    for &p in points {
        if let Some(&last) = pts.last() {
            if last.distance(p) < 1e-6 {
                *corner.last_mut().unwrap() = true;
                continue;
            }
        }
        pts.push(p);
        corner.push(false);
    }
    if closed && pts.len() > 2 && pts[0].distance(*pts.last().unwrap()) < 1e-6 {
        pts.pop();
        corner.pop();
        corner[0] = true;
    }
    let n = pts.len();
    if n < 3 {
        return pts;
    }
    let seg_count = if closed { n } else { n - 1 };
    let at = |i: isize| -> Vec2 {
        if closed {
            pts[i.rem_euclid(n as isize) as usize]
        } else {
            pts[i.clamp(0, n as isize - 1) as usize]
        }
    };
    let is_corner = |i: isize| -> bool {
        if closed {
            corner[i.rem_euclid(n as isize) as usize]
        } else {
            i <= 0 || i >= n as isize - 1 || corner[i as usize]
        }
    };
    let mut out = Vec::new();
    for s in 0..seg_count as isize {
        let (p1, p2) = (at(s), at(s + 1));
        // At a corner, the tangent ignores the far side (no overshoot).
        let p0 = if is_corner(s) {
            p1 * 2.0 - p2
        } else {
            at(s - 1)
        };
        let p3 = if is_corner(s + 1) {
            p2 * 2.0 - p1
        } else {
            at(s + 2)
        };
        let steps = ((p1.distance(p2) / spacing).ceil() as usize).clamp(1, 48);
        for k in 0..steps {
            out.push(catmull_rom(p0, p1, p2, p3, k as f32 / steps as f32));
        }
    }
    if !closed {
        out.push(*pts.last().unwrap());
    }
    out.dedup_by(|a, b| a.distance(*b) < 1e-6);
    out
}

fn catmull_rom(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, t: f32) -> Vec2 {
    // Centripetal parameterisation (no cusps or loops).
    let knot = |a: Vec2, b: Vec2| a.distance(b).max(1e-5).sqrt();
    let t0 = 0.0;
    let t1 = t0 + knot(p0, p1);
    let t2 = t1 + knot(p1, p2);
    let t3 = t2 + knot(p2, p3);
    let t = t1 + (t2 - t1) * t;
    let lerp = |a: Vec2, b: Vec2, ta: f32, tb: f32| {
        if (tb - ta).abs() < 1e-9 {
            a
        } else {
            a * ((tb - t) / (tb - ta)) + b * ((t - ta) / (tb - ta))
        }
    };
    let a1 = lerp(p0, p1, t0, t1);
    let a2 = lerp(p1, p2, t1, t2);
    let a3 = lerp(p2, p3, t2, t3);
    let b1 = lerp(a1, a2, t0, t2);
    let b2 = lerp(a2, a3, t1, t3);
    lerp(b1, b2, t1, t2)
}

fn signed_area(p: &[Vec2]) -> f32 {
    let mut a = 0.0;
    for i in 0..p.len() {
        let (u, v) = (p[i], p[(i + 1) % p.len()]);
        a += u.x * v.y - v.x * u.y;
    }
    a * 0.5
}

/// One ring entry: position and the outline's outward normal there. Sharp
/// corners appear twice (one normal per side).
#[derive(Clone, Copy)]
struct Entry {
    pos: Vec2,
    /// Outward normal (away from the material).
    n: Vec2,
    /// Mitre direction for insetting (normal / cos half-angle).
    miter: Vec2,
    /// Starts a new face after a crease (no quad from the previous entry).
    crease: bool,
}

/// Ring entries for a loop with material on its left.
#[allow(clippy::needless_range_loop)]
fn entries(loop_: &[Vec2]) -> Vec<Entry> {
    let n = loop_.len();
    let edge_n = |i: usize| {
        let d = (loop_[(i + 1) % n] - loop_[i]).normalize_or_zero();
        Vec2::new(d.y, -d.x)
    };
    let mut out = Vec::new();
    for i in 0..n {
        let (na, nb) = (edge_n((i + n - 1) % n), edge_n(i));
        let mid = (na + nb).normalize_or(nb);
        let cos = mid.dot(nb).max(0.35);
        let miter = mid / cos;
        let turn = na.angle_to(nb).abs();
        if turn > CREASE {
            out.push(Entry {
                pos: loop_[i],
                n: na,
                miter,
                crease: false,
            });
            out.push(Entry {
                pos: loop_[i],
                n: nb,
                miter,
                crease: true,
            });
        } else {
            out.push(Entry {
                pos: loop_[i],
                n: mid,
                miter,
                crease: false,
            });
        }
    }
    out
}

/// Triangulate a polygon (counter-clockwise) with holes (clockwise) by ear
/// clipping, holes bridged into the outline. Returns indices into the
/// concatenation outer ++ holes.
pub fn triangulate(outer: &[Vec2], holes: &[Vec<Vec2>]) -> Vec<[u32; 3]> {
    // Indices follow the given order: outer, then each hole in turn.
    let mut all: Vec<Vec2> = outer.to_vec();
    let mut bases = Vec::new();
    for h in holes {
        bases.push(all.len());
        all.extend(h.iter().copied());
    }
    let mut poly: Vec<usize> = (0..outer.len()).collect();
    // Bridge holes, rightmost first.
    let mut order: Vec<usize> = (0..holes.len()).collect();
    let max_x = |h: &Vec<Vec2>| h.iter().map(|p| p.x).fold(f32::MIN, f32::max);
    order.sort_by(|&a, &b| max_x(&holes[b]).total_cmp(&max_x(&holes[a])));
    for hi in order {
        let h = &holes[hi];
        let base = bases[hi];
        let (mi, m) = h
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.x.total_cmp(&b.1.x))
            .map(|(i, p)| (i, *p))
            .unwrap();
        // Bridge to the nearest polygon vertex the hole's rightmost point
        // can see: the segment crosses no polygon or hole edge.
        let crosses = |a: Vec2, b: Vec2, c: Vec2, d: Vec2| {
            let s1 = (b - a).perp_dot(c - a);
            let s2 = (b - a).perp_dot(d - a);
            let s3 = (d - c).perp_dot(a - c);
            let s4 = (d - c).perp_dot(b - c);
            s1 * s2 < 0.0 && s3 * s4 < 0.0
        };
        let np = poly.len();
        let mut order_j: Vec<usize> = (0..np).collect();
        order_j.sort_by(|&x, &y| {
            all[poly[x]]
                .distance_squared(m)
                .total_cmp(&all[poly[y]].distance_squared(m))
        });
        let visible = |j: usize| {
            let p = all[poly[j]];
            let clear_poly = (0..np).all(|e| {
                let (a, b) = (all[poly[e]], all[poly[(e + 1) % np]]);
                a == p || b == p || !crosses(m, p, a, b)
            });
            let clear_hole = (0..h.len()).all(|e| {
                let (a, b) = (h[e], h[(e + 1) % h.len()]);
                a == m || b == m || !crosses(m, p, a, b)
            });
            clear_poly && clear_hole
        };
        let Some(pick) = order_j.into_iter().find(|&j| visible(j)) else {
            continue;
        };
        // Splice: ... outline[pick], hole[mi..] , hole[..=mi], outline[pick] ...
        let mut ins: Vec<usize> = Vec::new();
        for s in 0..=h.len() {
            ins.push(base + (mi + s) % h.len());
        }
        ins.push(poly[pick]);
        poly.splice(pick + 1..pick + 1, ins);
    }
    ear_clip(&all, poly)
}

fn in_tri(p: Vec2, a: Vec2, b: Vec2, c: Vec2) -> bool {
    let d1 = (b - a).perp_dot(p - a);
    let d2 = (c - b).perp_dot(p - b);
    let d3 = (a - c).perp_dot(p - c);
    let neg = d1 < -1e-9 || d2 < -1e-9 || d3 < -1e-9;
    let pos = d1 > 1e-9 || d2 > 1e-9 || d3 > 1e-9;
    !(neg && pos)
}

fn ear_clip(pts: &[Vec2], mut poly: Vec<usize>) -> Vec<[u32; 3]> {
    let mut tris = Vec::new();
    let mut guard = 0;
    while poly.len() > 3 && guard < 100_000 {
        guard += 1;
        let n = poly.len();
        let mut clipped = false;
        for i in 0..n {
            let (ia, ib, ic) = (poly[(i + n - 1) % n], poly[i], poly[(i + 1) % n]);
            let (a, b, c) = (pts[ia], pts[ib], pts[ic]);
            if (b - a).perp_dot(c - b) <= 1e-12 {
                continue; // reflex or flat
            }
            // Only reflex vertices can lie inside an ear (earcut's rule);
            // bridge duplicates sitting on a corner don't block it.
            let blocked = (0..n).any(|k| {
                if k == (i + n - 1) % n || k == i || k == (i + 1) % n {
                    return false;
                }
                let p = pts[poly[k]];
                if p == a || p == b || p == c {
                    return false;
                }
                let (pp, pn) = (pts[poly[(k + n - 1) % n]], pts[poly[(k + 1) % n]]);
                (p - pp).perp_dot(pn - p) <= 0.0 && in_tri(p, a, b, c)
            });
            if !blocked {
                tris.push([ia as u32, ib as u32, ic as u32]);
                poly.remove(i);
                clipped = true;
                break;
            }
        }
        if !clipped {
            // Degenerate leftovers: fan them so the cap stays closed.
            for i in 1..poly.len() - 1 {
                tris.push([poly[0] as u32, poly[i] as u32, poly[i + 1] as u32]);
            }
            return tris;
        }
    }
    if poly.len() == 3 {
        tris.push([poly[0] as u32, poly[1] as u32, poly[2] as u32]);
    }
    tris
}

struct Builder {
    m: MeshData,
}

impl Builder {
    fn vert(&mut self, p: Vec3, n: Vec3) -> u32 {
        self.m.positions.push(p.to_array());
        self.m.normals.push(n.normalize_or(Vec3::Z).to_array());
        (self.m.positions.len() - 1) as u32
    }
}

/// A closed outline (any orientation) with holes, extruded from
/// w = -thickness/2 to +thickness/2, edges rounded by `edge_radius`.
pub fn prism(outline: &[Vec2], holes: &[Vec<Vec2>], thickness: f32, edge_radius: f32) -> MeshData {
    let h = thickness * 0.5;
    let r = edge_radius.clamp(0.0, h * 0.95);
    let mut outer = outline.to_vec();
    if signed_area(&outer) < 0.0 {
        outer.reverse();
    }
    let holes: Vec<Vec<Vec2>> = holes
        .iter()
        .map(|hl| {
            let mut hl = hl.clone();
            if signed_area(&hl) > 0.0 {
                hl.reverse();
            }
            hl
        })
        .collect();
    let mut b = Builder {
        m: MeshData::default(),
    };
    // Profile of the edge: (inset, w, normal-out weight, normal-w weight),
    // from the bottom face round the side to the top face.
    let band = if r > 0.0 {
        ((r / 0.004).ceil() as usize).clamp(2, 5)
    } else {
        0
    };
    let mut prof: Vec<(f32, f32, f32, f32)> = Vec::new();
    for k in (0..=band).rev() {
        let a = std::f32::consts::FRAC_PI_2 * k as f32 / band.max(1) as f32;
        if r > 0.0 {
            prof.push((
                r * (1.0 - a.cos()),
                -(h - r) - r * a.sin(),
                a.cos(),
                -a.sin(),
            ));
        }
    }
    if r == 0.0 {
        prof.push((0.0, -h, 1.0, 0.0));
    }
    for k in 0..=band {
        let a = std::f32::consts::FRAC_PI_2 * k as f32 / band.max(1) as f32;
        if r > 0.0 {
            prof.push((r * (1.0 - a.cos()), (h - r) + r * a.sin(), a.cos(), a.sin()));
        }
    }
    if r == 0.0 {
        prof.push((0.0, h, 1.0, 0.0));
    }
    // Side walls (outer and hole loops).
    let mut cap_loops: Vec<Vec<Vec2>> = Vec::new();
    for lp in std::iter::once(&outer).chain(holes.iter()) {
        let e = entries(lp);
        let rows: Vec<Vec<u32>> = prof
            .iter()
            .map(|&(inset, w, no, nw)| {
                e.iter()
                    .map(|en| {
                        let p = en.pos - en.miter * inset;
                        b.vert(
                            Vec3::new(p.x, p.y, w),
                            Vec3::new(en.n.x * no, en.n.y * no, nw),
                        )
                    })
                    .collect()
            })
            .collect();
        for rw in 0..rows.len() - 1 {
            for j in 0..e.len() {
                let j2 = (j + 1) % e.len();
                if e[j2].crease {
                    continue;
                }
                let (a, bb, c, d) = (rows[rw][j], rows[rw][j2], rows[rw + 1][j2], rows[rw + 1][j]);
                b.m.indices.extend([a, bb, c, a, c, d]);
            }
        }
        // Cap outline: the loop inset by the edge radius.
        cap_loops.push(
            lp.iter()
                .enumerate()
                .map(|(i, p)| {
                    let en = e.iter().find(|en| en.pos == lp[i]).unwrap();
                    *p - en.miter * r
                })
                .collect(),
        );
    }
    let tris = triangulate(&cap_loops[0], &cap_loops[1..]);
    let flat: Vec<Vec2> = cap_loops.iter().flatten().copied().collect();
    for (w, up) in [(h, true), (-h, false)] {
        let base = b.m.positions.len() as u32;
        for p in &flat {
            b.vert(
                Vec3::new(p.x, p.y, w),
                Vec3::new(0.0, 0.0, if up { 1.0 } else { -1.0 }),
            );
        }
        for t in &tris {
            if up {
                b.m.indices.extend([base + t[0], base + t[1], base + t[2]]);
            } else {
                b.m.indices.extend([base + t[0], base + t[2], base + t[1]]);
            }
        }
    }
    b.m
}

/// A bent plate: the open curve `path` (u-v) thickened to `thickness`
/// (centred on the curve) and run across `width` along w.
pub fn plate(path: &[Vec2], thickness: f32, width: f32, edge_radius: f32) -> MeshData {
    let n = path.len();
    if n < 2 {
        return MeshData::default();
    }
    let normal_at = |i: usize| {
        let d = if i == 0 {
            path[1] - path[0]
        } else if i == n - 1 {
            path[n - 1] - path[n - 2]
        } else {
            (path[i] - path[i - 1]).normalize_or_zero()
                + (path[i + 1] - path[i]).normalize_or_zero()
        }
        .normalize_or(Vec2::X);
        Vec2::new(-d.y, d.x)
    };
    let t = thickness * 0.5;
    let mut outline: Vec<Vec2> = (0..n).map(|i| path[i] - normal_at(i) * t).collect();
    outline.extend((0..n).rev().map(|i| path[i] + normal_at(i) * t));
    prism(&outline, &[], width, edge_radius)
}

/// A solid through outline `sections` at positions w (ascending), each
/// with the same number of points after smoothing, closed by flat caps.
#[allow(clippy::needless_range_loop)]
pub fn loft(sections: &[(f32, Vec<Vec2>)]) -> MeshData {
    let mut b = Builder {
        m: MeshData::default(),
    };
    if sections.len() < 2 {
        return b.m;
    }
    let mut secs: Vec<(f32, Vec<Vec2>)> = sections.to_vec();
    if signed_area(&secs[0].1) < 0.0 {
        for s in &mut secs {
            s.1.reverse();
        }
    }
    let m = secs[0].1.len();
    let s_n = secs.len();
    let pos = |i: usize, j: usize| {
        let p = secs[i].1[j % m];
        Vec3::new(p.x, p.y, secs[i].0)
    };
    // Creases from the first section's corners.
    let e0 = entries(&secs[0].1);
    let crease_at: Vec<bool> = (0..m)
        .map(|j| e0.iter().filter(|e| e.pos == secs[0].1[j]).count() > 1)
        .collect();
    let quad_n = |i: usize, j: usize| {
        let (a, bb, c) = (pos(i, j), pos(i, j + 1), pos(i + 1, j));
        (bb - a).cross(c - a).normalize_or_zero()
    };
    // Vertex normals per (section, point, side-of-crease).
    let mut grid: Vec<Vec<[u32; 2]>> = vec![vec![[0; 2]; m]; s_n];
    for i in 0..s_n {
        for j in 0..m {
            let rows: Vec<usize> = [i.checked_sub(1), (i + 1 < s_n).then_some(i)]
                .into_iter()
                .flatten()
                .collect();
            let left: Vec3 = rows.iter().map(|&r| quad_n(r, (j + m - 1) % m)).sum();
            let right: Vec3 = rows.iter().map(|&r| quad_n(r, j)).sum();
            if crease_at[j] {
                let a = b.vert(pos(i, j), left);
                let c = b.vert(pos(i, j), right);
                grid[i][j] = [a, c];
            } else {
                let v = b.vert(pos(i, j), left + right);
                grid[i][j] = [v, v];
            }
        }
    }
    for i in 0..s_n - 1 {
        for j in 0..m {
            let j2 = (j + 1) % m;
            let (a, bb, c, d) = (
                grid[i][j][1],
                grid[i][j2][0],
                grid[i + 1][j2][0],
                grid[i + 1][j][1],
            );
            b.m.indices.extend([a, bb, c, a, c, d]);
        }
    }
    let tris = triangulate(&secs[0].1, &[]);
    for (i, up) in [(0usize, false), (s_n - 1, true)] {
        let base = b.m.positions.len() as u32;
        let nz = if up { 1.0 } else { -1.0 };
        for j in 0..m {
            b.vert(pos(i, j), Vec3::new(0.0, 0.0, nz));
        }
        for t in &tris {
            if up {
                b.m.indices.extend([base + t[0], base + t[1], base + t[2]]);
            } else {
                b.m.indices.extend([base + t[0], base + t[2], base + t[1]]);
            }
        }
    }
    b.m
}

/// Resample a closed smoothed outline to exactly `count` points, starting
/// at its first point (for loft sections).
pub fn resample(points: &[Vec2], count: usize) -> Vec<Vec2> {
    let n = points.len();
    let mut cum = vec![0.0f32];
    for i in 0..n {
        let d = points[i].distance(points[(i + 1) % n]);
        cum.push(cum[i] + d);
    }
    let total = cum[n];
    (0..count)
        .map(|k| {
            let s = total * k as f32 / count as f32;
            let i = cum
                .partition_point(|&c| c <= s)
                .saturating_sub(1)
                .min(n - 1);
            let t = ((s - cum[i]) / (cum[i + 1] - cum[i]).max(1e-9)).clamp(0.0, 1.0);
            points[i].lerp(points[(i + 1) % n], t)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn closed(m: &MeshData) -> bool {
        // Every edge (by position) is used by exactly two triangles.
        let key = |i: u32| m.positions[i as usize].map(|v| (v * 1e5).round() as i64);
        let mut edges: std::collections::HashMap<([i64; 3], [i64; 3]), i32> = Default::default();
        for t in m.indices.chunks_exact(3) {
            for k in 0..3 {
                let (a, b) = (key(t[k]), key(t[(k + 1) % 3]));
                if a == b {
                    continue;
                }
                *edges
                    .entry(if a < b { (a, b) } else { (b, a) })
                    .or_default() += 1;
            }
        }
        edges.values().all(|&c| c == 2)
    }

    fn volume(m: &MeshData) -> f32 {
        m.indices
            .chunks_exact(3)
            .map(|t| {
                let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(m.positions[t[k] as usize]));
                a.dot(b.cross(c)) / 6.0
            })
            .sum()
    }

    #[test]
    fn spline_is_smooth_but_keeps_marked_corners() {
        let sq = [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y];
        let s = spline(&sq, true, 0.05);
        assert!(s.len() > 40);
        let max_turn = |s: &[Vec2]| {
            (0..s.len())
                .map(|i| {
                    let (a, b, c) = (s[(i + s.len() - 1) % s.len()], s[i], s[(i + 1) % s.len()]);
                    (b - a).angle_to(c - b).abs()
                })
                .fold(0.0f32, f32::max)
        };
        assert!(max_turn(&s) < 0.5, "turn {}", max_turn(&s));
        let sharp = [
            Vec2::ZERO,
            Vec2::ZERO,
            Vec2::X,
            Vec2::X,
            Vec2::ONE,
            Vec2::ONE,
            Vec2::Y,
            Vec2::Y,
        ];
        let s = spline(&sharp, true, 0.05);
        assert!(max_turn(&s) > 1.4);
    }

    #[test]
    fn prisms_with_holes_and_rounded_edges_are_closed_solids() {
        let outline = spline(
            &[
                Vec2::new(0.0, 0.0),
                Vec2::new(0.4, 0.0),
                Vec2::new(0.5, 0.3),
                Vec2::new(0.1, 0.4),
            ],
            true,
            0.02,
        );
        let hole: Vec<Vec2> = (0..24)
            .map(|k| {
                let a = std::f32::consts::TAU * k as f32 / 24.0;
                Vec2::new(0.25 + 0.05 * a.cos(), 0.2 + 0.05 * a.sin())
            })
            .collect();
        let m = prism(&outline, &[hole], 0.05, 0.008);
        assert!(closed(&m));
        let v = volume(&m);
        assert!(v > 0.0, "inside out: {v}");
        // The curve bulges past its control quad (0.145 m²); less the hole.
        assert!(v > 0.006 && v < 0.011, "{v}");
    }

    #[test]
    fn bent_plates_and_lofts_are_closed_solids() {
        let arc: Vec<Vec2> = spline(
            &[
                Vec2::new(0.0, 0.0),
                Vec2::new(0.3, -0.4),
                Vec2::new(0.8, -0.3),
                Vec2::new(1.0, 0.1),
            ],
            false,
            0.02,
        );
        let m = plate(&arc, 0.02, 1.0, 0.004);
        assert!(closed(&m));
        assert!(volume(&m) > 0.0);
        let sq = |s: f32| {
            vec![
                Vec2::new(-s, -s),
                Vec2::new(s, -s),
                Vec2::new(s, s),
                Vec2::new(-s, s),
            ]
        };
        let m = loft(&[(0.0, sq(0.2)), (1.0, sq(0.1))]);
        assert!(closed(&m));
        let v = volume(&m);
        // Frustum of squares 0.4 and 0.2 over 1 m: (0.16 + 0.04 + 0.08) / 3.
        assert!((v - 0.0933).abs() < 0.002, "{v}");
    }
}

#[cfg(test)]
mod hole_tests {
    use super::*;
    #[test]
    /// Two pin holes in one ear: the caps cover the plate less both holes,
    /// with no flipped or overlapping triangles.
    fn ear_caps_cover_exactly_the_plate() {
        let p = |v: &[(f32, f32)]| v.iter().map(|&(x, y)| Vec2::new(x, y)).collect::<Vec<_>>();
        let ear = spline(
            &p(&[
                (-0.34, 0.955),
                (-0.34, 0.955),
                (-0.31, 1.12),
                (-0.27, 1.27),
                (-0.18, 1.29),
                (-0.12, 1.2),
                (-0.08, 1.25),
                (-0.02, 1.25),
                (0.01, 1.15),
                (-0.02, 0.955),
                (-0.02, 0.955),
            ]),
            true,
            0.015,
        );
        let circle = |c: Vec2, r: f32| -> Vec<Vec2> {
            spline(
                &(0..10)
                    .map(|k| c + r * Vec2::from_angle(std::f32::consts::TAU * k as f32 / 10.0))
                    .collect::<Vec<_>>(),
                true,
                0.015,
            )
        };
        let mut outer = ear.clone();
        if signed_area(&outer) < 0.0 {
            outer.reverse();
        }
        let mut holes = vec![
            circle(Vec2::new(-0.22, 1.2), 0.045),
            circle(Vec2::new(-0.045, 1.17), 0.04),
        ];
        for h in &mut holes {
            if signed_area(h) > 0.0 {
                h.reverse();
            }
        }
        let tris = triangulate(&outer, &holes);
        let all: Vec<Vec2> = outer
            .iter()
            .chain(holes.iter().flatten())
            .copied()
            .collect();
        let (mut pos, mut neg) = (0.0, 0.0);
        for t in &tris {
            let a = (all[t[1] as usize] - all[t[0] as usize])
                .perp_dot(all[t[2] as usize] - all[t[0] as usize])
                * 0.5;
            if a > 0.0 {
                pos += a
            } else {
                neg += a
            }
        }
        let want = signed_area(&outer) + holes.iter().map(|h| signed_area(h)).sum::<f32>();
        assert!((pos - want).abs() < 1e-4 && neg > -1e-5);
    }
}
