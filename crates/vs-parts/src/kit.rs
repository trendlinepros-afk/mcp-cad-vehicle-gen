//! Workshop helpers shared by the newer ready-made pieces: plates cut from
//! an outline, square tube, turned parts, moulded lofts, bolt circles and
//! welds, each added to a piece under a role. Every edge is broken: nothing
//! here makes a knife-sharp solid.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Mat3, Quat, Vec2, Vec3};
use vs_scene::MeshData;

use crate::generators::{self as g, BoltStyle, Out, WeldBead};
use crate::profile;
use crate::smooth::{self, place};

pub(crate) fn v2(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

pub(crate) fn v3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Is `v` within `lo..=hi`? The message names the setting.
pub(crate) fn within(what: &str, v: f64, lo: f64, hi: f64) -> Result<(), String> {
    if v.is_finite() && v >= lo - 1e-9 && v <= hi + 1e-9 {
        Ok(())
    } else {
        Err(format!("{what} must be {lo:.3} to {hi:.3} (got {v})"))
    }
}

pub(crate) fn count(what: &str, v: usize, lo: usize, hi: usize) -> Result<(), String> {
    if (lo..=hi).contains(&v) {
        Ok(())
    } else {
        Err(format!("{what} must be {lo} to {hi} (got {v})"))
    }
}

/// Anchors as the pieces hand them out.
pub(crate) fn named(a: Vec<(&'static str, Vec3)>) -> Vec<(&'static str, [f64; 3])> {
    a.into_iter()
        .map(|(n, p)| (n, p.to_array().map(|v| (v as f64 * 1e5).round() / 1e5)))
        .collect()
}

pub(crate) fn sorted(a: f32, b: f32) -> (f32, f32) {
    (a.min(b), a.max(b))
}

/// Edge radius for a plate of thickness `t`.
fn edge(t: f32) -> f32 {
    (0.16 * t).clamp(0.0008, 0.004)
}

/// How wide a strip of this outline's area and length would be: a long
/// thin outline's own thickness, about the size of a stubby one.
fn girth(ol: &[Vec2]) -> f32 {
    let n = ol.len();
    let (mut a, mut l) = (0.0, 0.0);
    for i in 0..n {
        let (p, q) = (ol[i], ol[(i + 1) % n]);
        a += 0.5 * p.perp_dot(q);
        l += p.distance(q);
    }
    2.0 * a.abs() / l.max(1e-6)
}

/// A plate standing in the XZ plane (outline in x, z) from y0 to y1.
pub(crate) fn side(o: &mut Out, role: &str, ol: &[Vec2], holes: &[Vec<Vec2>], y: (f32, f32)) {
    let (y0, y1) = sorted(y.0, y.1);
    let t = y1 - y0;
    o.add(
        role,
        place(
            profile::prism(ol, holes, t, edge(t).min(0.17 * girth(ol))),
            Quat::from_rotation_x(FRAC_PI_2),
            Vec3::Y * 0.5 * (y0 + y1),
        ),
    );
}

/// A plate lying flat (outline in x, y) from z0 to z1.
pub(crate) fn flat(o: &mut Out, role: &str, ol: &[Vec2], holes: &[Vec<Vec2>], z: (f32, f32)) {
    let (z0, z1) = sorted(z.0, z.1);
    let t = z1 - z0;
    o.add(
        role,
        g::at(
            profile::prism(ol, holes, t, edge(t).min(0.17 * girth(ol))),
            Vec3::Z * 0.5 * (z0 + z1),
        ),
    );
}

/// A plate standing across the machine (outline in y, z) from x0 to x1.
pub(crate) fn across(o: &mut Out, role: &str, ol: &[Vec2], holes: &[Vec<Vec2>], x: (f32, f32)) {
    let (x0, x1) = sorted(x.0, x.1);
    let t = x1 - x0;
    let q = Quat::from_mat3(&Mat3::from_cols(Vec3::Y, Vec3::Z, Vec3::X));
    o.add(
        role,
        place(
            profile::prism(ol, holes, t, edge(t).min(0.17 * girth(ol))),
            q,
            Vec3::X * 0.5 * (x0 + x1),
        ),
    );
}

/// A rectangle's outline with corners rounded by `r`.
pub(crate) fn rect(x0: f32, x1: f32, y0: f32, y1: f32, r: f32) -> Vec<Vec2> {
    let p = [v2(x0, y0), v2(x1, y0), v2(x1, y1), v2(x0, y1)];
    rounded(&p, r)
}

/// An outline with every corner rounded by up to `r`.
pub(crate) fn rounded(p: &[Vec2], r: f32) -> Vec<Vec2> {
    if r <= 0.0 {
        return p.to_vec();
    }
    g::round_poly(p, r, 5)
}

pub(crate) fn circle(c: Vec2, r: f32, n: usize) -> Vec<Vec2> {
    (0..n)
        .map(|k| c + Vec2::from_angle(TAU * k as f32 / n as f32) * r)
        .collect()
}

/// The outline round a set of circles (their convex hull), as a cast or
/// flame-cut lug is drawn.
pub(crate) fn lug(circles: &[(Vec2, f32)]) -> Vec<Vec2> {
    let mut p: Vec<Vec2> = circles
        .iter()
        .flat_map(|(c, r)| {
            let n = if *r > 1e-4 { 28 } else { 1 };
            circle(*c, *r, n)
        })
        .collect();
    p.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let turn = |a: Vec2, b: Vec2, c: Vec2| (b - a).perp_dot(c - a);
    let half = |it: &mut dyn Iterator<Item = Vec2>| {
        let mut h: Vec<Vec2> = Vec::new();
        for q in it {
            while h.len() >= 2 && turn(h[h.len() - 2], h[h.len() - 1], q) <= 1e-9 {
                h.pop();
            }
            h.push(q);
        }
        h.pop();
        h
    };
    let mut h = half(&mut p.iter().copied());
    h.extend(half(&mut p.iter().rev().copied()));
    h
}

/// A band of thickness `t` to the left of a path (bent plate, seen from
/// its edge), as an outline.
pub(crate) fn band(path: &[Vec2], t: f32) -> Vec<Vec2> {
    let n = path.len();
    let off = |i: usize| {
        let d0 = (path[i] - path[i.saturating_sub(1)]).normalize_or_zero();
        let d1 = (path[(i + 1).min(n - 1)] - path[i]).normalize_or_zero();
        let d = (d0 + d1).normalize_or(d1 + d0 + Vec2::X * 1e-6);
        let k = (1.0 / d.dot(if d1 == Vec2::ZERO { d0 } else { d1 }).max(0.5)).min(2.0);
        path[i] + d.perp() * t * k
    };
    let mut out = path.to_vec();
    out.extend((0..n).rev().map(off));
    out
}

/// The orientation whose Z runs along `d`, with Y as near up as it goes.
pub(crate) fn along(d: Vec3) -> Quat {
    let z = d.normalize_or(Vec3::X);
    let up = if z.z.abs() > 0.99 { Vec3::X } else { Vec3::Z };
    let x = up.cross(z).normalize_or(Vec3::Y);
    Quat::from_mat3(&Mat3::from_cols(x, z.cross(x), z))
}

/// Square tube or bar from `a` to `b`: `w` wide, `h` high, corners rolled.
pub(crate) fn beam(o: &mut Out, role: &str, a: Vec3, b: Vec3, w: f32, h: f32) {
    let l = a.distance(b);
    let r = (0.14 * w.min(h)).clamp(0.001, 0.02);
    let ol = rect(-0.5 * w, 0.5 * w, -0.5 * h, 0.5 * h, r);
    let m = profile::prism(&ol, &[], l, edge(0.3 * w.min(h)).min(0.4 * r));
    o.add(role, place(m, along(b - a), 0.5 * (a + b)));
}

/// A rolled channel (C section) from `a` to `b`: web `h` high, flanges `w`
/// wide toward `open` (+1: to the left of the run), plate `t`.
pub(crate) fn channel(
    o: &mut Out,
    role: &str,
    a: Vec3,
    b: Vec3,
    (w, h, t): (f32, f32, f32),
    open: f32,
) {
    let q = along(b - a);
    let l = a.distance(b);
    let ol = [
        v2(0.0, -0.5 * h),
        v2(w, -0.5 * h),
        v2(w, -0.5 * h + t),
        v2(t, -0.5 * h + t),
        v2(t, 0.5 * h - t),
        v2(w, 0.5 * h - t),
        v2(w, 0.5 * h),
        v2(0.0, 0.5 * h),
    ];
    // (Local X points left of the run.)
    let ol: Vec<Vec2> = ol.iter().map(|p| v2(p.x * open, p.y)).collect();
    let m = profile::prism(&rounded(&ol, 0.6 * t), &[], l, edge(t));
    o.add(role, place(m, q, 0.5 * (a + b)));
}

/// A turned part: profile of (radius, distance along `axis`) from `at`.
pub(crate) fn turned(o: &mut Out, role: &str, at: Vec3, axis: Vec3, prof: &[(f32, f32)]) {
    let r = prof.iter().fold(0.0f32, |m, p| m.max(p.0));
    let mut p = prof.to_vec();
    if p.first().is_some_and(|a| a.1 > p[p.len() - 1].1) {
        p.reverse();
    }
    o.add(
        role,
        place(
            g::lathe(&p, round(r)),
            Quat::from_rotation_arc(Vec3::Z, axis.normalize_or(Vec3::Z)),
            at,
        ),
    );
}

/// Segments for a round part of radius `r`: smooth at arm's length.
pub(crate) fn round(r: f32) -> usize {
    ((r / 0.0009).sqrt() * 2.2) as usize / 4 * 4 + 12
}

/// A plain round bar or boss from `a` along `axis` for `l`, edges broken.
pub(crate) fn boss(o: &mut Out, role: &str, a: Vec3, axis: Vec3, r: f32, l: f32) {
    // (Shallow enough that the rules still see a round pin.)
    let c = (0.07 * r).min(0.2 * l).clamp(0.0005, 0.006);
    turned(
        o,
        role,
        a,
        axis,
        &[
            (0.0, 0.0),
            (r - c, 0.0),
            (r, c),
            (r, l - c),
            (r - c, l),
            (0.0, l),
        ],
    );
}

/// A hub, collar or pipe flange: a ring between two radii, edges broken.
pub(crate) fn collar(o: &mut Out, role: &str, a: Vec3, axis: Vec3, r: (f32, f32), l: f32) {
    o.add(
        role,
        place(
            g::ring(r.0, r.1, 0.0, l, round(r.1).min(56)),
            Quat::from_rotation_arc(Vec3::Z, axis.normalize_or(Vec3::Z)),
            a,
        ),
    );
}

/// Bent round bar or tube, corners bent to `bend`.
pub(crate) fn rod(o: &mut Out, role: &str, path: &[Vec3], r: f32, bend: f32) {
    let p = if path.len() > 2 && bend > 0.0 {
        crate::pieces_body::bend_path(path, bend)
    } else {
        path.to_vec()
    };
    o.add(
        role,
        crate::pieces_body::tube(&p, r, (round(r) / 2).max(10)),
    );
}

/// An open pipe along a path, its bore showing at both ends.
pub(crate) fn pipe(o: &mut Out, role: &str, path: &[Vec3], ro: f32, ri: f32, bend: f32) {
    let p = if path.len() > 2 && bend > 0.0 {
        crate::pieces_body::bend_path(path, bend)
    } else {
        path.to_vec()
    };
    o.add(role, g::hollow_sweep(&p, ro, ri, round(ro).clamp(14, 32)));
}

/// A hose between two points with fittings, leaving along `da` and
/// arriving against `db` with its slack in between.
pub(crate) fn hose(o: &mut Out, a: (Vec3, Vec3), b: (Vec3, Vec3), d: f32, reach: f32) {
    let (da, db) = (a.1.normalize_or(Vec3::X), b.1.normalize_or(Vec3::X));
    let (c0, c1) = (a.0 + da * reach, b.0 + db * reach);
    let n = 28;
    let path: Vec<Vec3> = (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let s = 1.0 - t;
            a.0 * (s * s * s) + c0 * (3.0 * s * s * t) + c1 * (3.0 * s * t * t) + b.0 * (t * t * t)
        })
        .collect();
    o.add("hose", g::sweep_r(&path, &vec![0.5 * d; path.len()], 10));
    for (p, dir) in [(a.0, da), (b.0, db)] {
        turned(
            o,
            "fitting",
            p - dir * 0.004,
            dir,
            &[
                (0.0, 0.0),
                (0.72 * d, 0.0),
                (0.78 * d, 0.1 * d),
                (0.78 * d, 0.9 * d),
                (0.62 * d, 1.0 * d),
                (0.62 * d, 2.2 * d),
                (0.5 * d, 2.35 * d),
                (0.0, 2.35 * d),
            ],
        );
    }
}

/// One hex bolt with its washer on a face at `p` facing `n`.
pub(crate) fn bolt(o: &mut Out, role: &str, p: Vec3, n: Vec3, d: f32) {
    let q = Quat::from_rotation_arc(Vec3::Z, n.normalize_or(Vec3::Z));
    for (_, m) in g::fastener(d, BoltStyle::Hex, true) {
        o.add(role, place(m, q, p));
    }
}

/// `n` bolts on a circle about `axis` at `c`, on the face it points at.
pub(crate) fn bolt_circle(o: &mut Out, role: &str, c: Vec3, axis: Vec3, r: f32, n: usize, d: f32) {
    let q = Quat::from_rotation_arc(Vec3::Z, axis.normalize_or(Vec3::Z));
    for k in 0..n {
        let a = Vec2::from_angle(TAU * (k as f32 + 0.5) / n as f32) * r;
        bolt(o, role, c + q * a.extend(0.0), axis, d);
    }
}

/// A weld bead along a path, painted over with the plates it joins.
pub(crate) fn weld(o: &mut Out, role: &str, pts: &[Vec3], size: f32) {
    let w = WeldBead {
        points: pts.iter().map(|p| p.to_array().map(|v| v as f64)).collect(),
        size: size as f64,
    };
    let mut one = Out::default();
    g::weld_bead(&w, &mut one);
    for (_, m) in one.0 {
        o.add(role, m);
    }
}

/// A hinge pin along Y between the outer faces y0 and y1: flanged ends
/// with a keeper plate bolted beside each.
pub(crate) fn pin(o: &mut Out, c: Vec3, y: (f32, f32), d: f32) {
    let (y0, y1) = sorted(y.0, y.1);
    let e = 0.12 * d;
    boss(
        o,
        "pin",
        v3(c.x, y0 - e, c.z),
        Vec3::Y,
        0.5 * d,
        y1 - y0 + 2.0 * e,
    );
    for (yy, s) in [(y1, 1.0f32), (y0, -1.0)] {
        let p = v3(c.x, yy + s * (e - 0.002), c.z);
        let l = 0.62 * d;
        let ol = rounded(
            &[
                v2(c.x - l, c.z - 0.2 * d),
                v2(c.x + l, c.z - 0.2 * d),
                v2(c.x + l, c.z + 0.2 * d),
                v2(c.x - l, c.z + 0.2 * d),
            ],
            0.12 * d,
        );
        side(o, "keeper", &ol, &[], (p.y, p.y + s * 0.13 * d));
        bolt(o, "bolt", p + Vec3::Y * s * 0.13 * d, Vec3::Y * s, 0.2 * d);
    }
}

/// One station of a moulded loft: where along X, the section's middle
/// (y, z), its width and height, corner radius.
#[derive(Clone, Copy)]
pub(crate) struct Station {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
    pub h: f32,
    pub r: f32,
}

pub(crate) fn st(x: f32, y: f32, z: f32, w: f32, h: f32, r: f32) -> Station {
    Station { x, y, z, w, h, r }
}

/// A moulded or cast body through rounded-rectangle stations along X, its
/// ends rounded off by `cap`, shaded smooth all over.
pub(crate) fn moulded(o: &mut Out, role: &str, stations: &[Station], cap: f32) {
    o.add(role, moulded_mesh(stations, cap));
}

pub(crate) fn moulded_mesh(stations: &[Station], cap: f32) -> MeshData {
    let per = 6usize;
    let ring = |s: &Station, inset: f32| -> Vec<Vec3> {
        let (hw, hh) = (
            (0.5 * s.w - inset).max(0.001),
            (0.5 * s.h - inset).max(0.001),
        );
        let r = (s.r - inset).clamp(0.0008, hw.min(hh));
        let mut p = Vec::new();
        for (k, (sy, sz)) in [(1.0f32, 1.0f32), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)]
            .into_iter()
            .enumerate()
        {
            for i in 0..=per {
                let a = FRAC_PI_2 * (k as f32 + i as f32 / per as f32);
                p.push(v3(
                    s.x,
                    s.y + sy * (hw - r) + r * a.cos(),
                    s.z + sz * (hh - r) + r * a.sin(),
                ));
            }
        }
        p
    };
    let (first, last) = (stations[0], stations[stations.len() - 1]);
    let steps = 4;
    // The end bands run from the inset face out to the full section.
    let mut all: Vec<Vec<Vec3>> = Vec::new();
    for i in 0..=steps {
        let a = FRAC_PI_2 * i as f32 / steps as f32;
        let mut rg = ring(&first, cap * (1.0 - a.sin()));
        for p in &mut rg {
            p.x = first.x + cap * (1.0 - a.cos());
        }
        all.push(rg);
    }
    for s in &stations[1..stations.len() - 1] {
        all.push(ring(s, 0.0));
    }
    for i in (0..=steps).rev() {
        let a = FRAC_PI_2 * i as f32 / steps as f32;
        let mut rg = ring(&last, cap * (1.0 - a.sin()));
        for p in &mut rg {
            p.x = last.x - cap * (1.0 - a.cos());
        }
        all.push(rg);
    }
    let m = all[0].len();
    let mut mesh = MeshData::default();
    for rg in &all {
        for p in rg {
            mesh.positions.push(p.to_array());
        }
    }
    for i in 0..all.len() - 1 {
        for k in 0..m {
            let k2 = (k + 1) % m;
            let (a, b) = ((i * m + k) as u32, (i * m + k2) as u32);
            let (c, d) = (a + m as u32, b + m as u32);
            mesh.indices.extend([a, b, d, a, d, c]);
        }
    }
    for (i, flip) in [(0usize, true), (all.len() - 1, false)] {
        let c = mesh.positions.len() as u32;
        let mid = all[i].iter().sum::<Vec3>() / m as f32;
        mesh.positions.push(mid.to_array());
        for k in 0..m {
            let (a, b) = ((i * m + k) as u32, (i * m + (k + 1) % m) as u32);
            mesh.indices
                .extend(if flip { [c, b, a] } else { [c, a, b] });
        }
    }
    mesh.normals = vec![[0.0; 3]; mesh.positions.len()];
    smooth::smooth_normals(&mut mesh);
    mesh
}

/// A slack chain of real links from `a` to `b`, sagging by `sag`.
pub(crate) fn chain(o: &mut Out, role: &str, a: Vec3, b: Vec3, sag: f32, wire: f32) {
    let inner = 6.2 * wire;
    let at = |t: f32| a.lerp(b, t) - Vec3::Z * sag * 4.0 * t * (1.0 - t);
    let mut pts = vec![a];
    for i in 1..=600 {
        let q = at(i as f32 / 600.0);
        if q.distance(pts[pts.len() - 1]) >= inner - 0.13 * wire {
            pts.push(q);
        }
    }
    let half = 2.1 * wire;
    for (i, w) in pts.windows(2).enumerate() {
        let t = (w[1] - w[0]).normalize_or(Vec3::X);
        let u = t.cross(Vec3::Z).normalize_or(Vec3::Y);
        let v = (u + u.cross(t) * if i % 2 == 0 { -1.0 } else { 1.0 }).normalize();
        let c = 0.5 * (w[0] + w[1]);
        let l = 0.5 * inner + wire - half;
        let mut ring = Vec::new();
        for s in [1.0f32, -1.0] {
            for k in 0..=4 {
                let (sn, cs) = (PI * (k as f32 / 4.0 - 0.5)).sin_cos();
                ring.push(c + (t * (l + half * cs) + v * half * sn) * s);
            }
        }
        o.add(role, smooth::sweep(&ring, true, wire, 6));
    }
}

/// Everything in `f` drawn once per side, the right side mirrored.
pub(crate) fn both_sides(o: &mut Out, f: impl Fn(&mut Out)) {
    let mut one = Out::default();
    f(&mut one);
    for (role, m) in one.0 {
        let mut r = m.clone();
        for p in &mut r.positions {
            p[1] = -p[1];
        }
        for n in &mut r.normals {
            n[1] = -n[1];
        }
        for t in r.indices.chunks_exact_mut(3) {
            t.swap(1, 2);
        }
        o.add(&role, m);
        o.add(&role, r);
    }
}

/// Put a group built in its own frame where it belongs.
pub(crate) fn set(o: &mut Out, one: Out, q: Quat, p: Vec3) {
    for (role, m) in one.0 {
        o.add(&role, place(m, q, p));
    }
}

/// A closed solid through rings of points (same count each), its ends
/// capped, shaded smooth except over edges sharper than 34 degrees.
pub(crate) fn skin(rings: &[Vec<Vec3>]) -> MeshData {
    let m = rings[0].len();
    let mut mesh = MeshData::default();
    for r in rings {
        mesh.positions.extend(r.iter().map(|p| p.to_array()));
    }
    for i in 0..rings.len() - 1 {
        for k in 0..m {
            let k2 = (k + 1) % m;
            let (a, b) = ((i * m + k) as u32, (i * m + k2) as u32);
            let (c, d) = (a + m as u32, b + m as u32);
            mesh.indices.extend([a, b, d, a, d, c]);
        }
    }
    for (i, flip) in [(0usize, true), (rings.len() - 1, false)] {
        // Flatten the ring onto its own plane to cut the cap.
        let r = &rings[i];
        let mid = r.iter().sum::<Vec3>() / m as f32;
        let n = (0..m)
            .map(|k| (r[k] - mid).cross(r[(k + 1) % m] - mid))
            .sum::<Vec3>()
            .normalize_or(Vec3::Y);
        let u = n.any_orthonormal_vector();
        let v = n.cross(u);
        let flat: Vec<Vec2> = r
            .iter()
            .map(|p| v2((*p - mid).dot(u), (*p - mid).dot(v)))
            .collect();
        for t in profile::triangulate(&flat, &[]) {
            let t = t.map(|q| q + (i * m) as u32);
            mesh.indices
                .extend(if flip { [t[0], t[2], t[1]] } else { t });
        }
    }
    mesh.normals = vec![[0.0; 3]; mesh.positions.len()];
    crate::pieces_under::auto_smooth(crate::pieces_under::outward(mesh), 34.0)
}

/// A louvred opening in a wall: dark behind, a pressed rim, slats set at a
/// slant. `n` is the way the wall faces.
pub(crate) fn vent(
    o: &mut Out,
    (rim, dark): (&str, &str),
    p: Vec3,
    n: Vec3,
    (w, h): (f32, f32),
    slats: usize,
) {
    let mut one = Out::default();
    let f = (0.06 * w.min(h)).clamp(0.008, 0.03);
    let (hw, hh) = (0.5 * w, 0.5 * h);
    flat(
        &mut one,
        dark,
        &rect(-hw - 0.4 * f, hw + 0.4 * f, -hh - 0.4 * f, hh + 0.4 * f, f),
        &[],
        (-0.004, 0.0016),
    );
    flat(
        &mut one,
        rim,
        &rect(-hw - f, hw + f, -hh - f, hh + f, 1.4 * f),
        &[rect(-hw, hw, -hh, hh, 0.8 * f)],
        (0.0008, 0.013),
    );
    let pitch = h / slats as f32;
    let deep = (0.92 * pitch).min(0.05);
    for k in 0..slats {
        let y = -hh + (k as f32 + 0.5) * pitch;
        let m = profile::prism(
            &rect(-hw - 0.3 * f, hw + 0.3 * f, -0.5 * deep, 0.5 * deep, 0.0),
            &[],
            0.0026,
            0.0008,
        );
        let a = (0.005 / (0.5 * deep)).min(0.75).asin();
        one.add(rim, place(m, Quat::from_rotation_x(-a), v3(0.0, y, 0.0073)));
    }
    set(o, one, along(n), p);
}

/// A panel door standing just proud of a wall in its own shadow gap, with
/// two hinges on one edge and a latch at the other.
pub(crate) fn door(
    o: &mut Out,
    (paint, dark, metal): (&str, &str, &str),
    p: Vec3,
    n: Vec3,
    (w, h): (f32, f32),
    hinge: f32,
) {
    let mut one = Out::default();
    let (hw, hh) = (0.5 * w, 0.5 * h);
    let r = (0.09 * w.min(h)).clamp(0.01, 0.045);
    let gp = 0.007;
    flat(
        &mut one,
        dark,
        &rect(-hw - gp, hw + gp, -hh - gp, hh + gp, r + gp),
        &[],
        (-0.004, 0.0014),
    );
    flat(
        &mut one,
        paint,
        &rect(-hw, hw, -hh, hh, r),
        &[],
        (-0.002, 0.0115),
    );
    for y in [-0.62 * hh, 0.62 * hh] {
        boss(
            &mut one,
            metal,
            v3(hinge * (hw + 0.5 * gp), y - 0.035, 0.012),
            Vec3::Y,
            0.0085,
            0.07,
        );
    }
    // A flush slam latch with its lock.
    let x = -hinge * (hw - 0.055);
    flat(
        &mut one,
        dark,
        &rect(x - 0.024, x + 0.024, -0.045, 0.045, 0.01),
        &[],
        (0.009, 0.0145),
    );
    flat(
        &mut one,
        metal,
        &rect(x - 0.015, x + 0.015, -0.012, 0.036, 0.005),
        &[],
        (0.0135, 0.018),
    );
    boss(
        &mut one,
        metal,
        v3(x, -0.028, 0.0135),
        Vec3::Z,
        0.0075,
        0.0045,
    );
    set(o, one, along(n), p);
}

/// Two cheeks round a machine cylinder's eye (barrel or rod end of a
/// cylinder of radius `r`), standing on the `foot` points; the cylinder
/// brings its own pin.
pub(crate) fn cyl_lug(o: &mut Out, role: &str, p: Vec3, r: f32, foot: &[Vec2]) {
    let mut c = vec![(v2(p.x, p.z), 1.12 * r)];
    c.extend(foot.iter().map(|q| (*q, 0.0)));
    let ol = lug(&c);
    for s in [-1.0f32, 1.0] {
        side(o, role, &ol, &[], (p.y + s * 0.92 * r, p.y + s * 1.36 * r));
        collar(
            o,
            role,
            v3(p.x, p.y + s * 1.34 * r, p.z),
            Vec3::Y * s,
            (0.4 * r, 0.8 * r),
            0.16 * r,
        );
    }
}

/// A round lamp in a housing facing `n`: housing, bezel, domed lens.
pub(crate) fn lamp(o: &mut Out, (body, lens): (&str, &str), p: Vec3, n: Vec3, r: f32) {
    let mut one = Out::default();
    turned(
        &mut one,
        body,
        Vec3::ZERO,
        Vec3::Z,
        &[
            (0.0, -0.55 * r),
            (0.7 * r, -0.5 * r),
            (1.08 * r, 0.0),
            (1.1 * r, 0.2 * r),
            (1.02 * r, 0.24 * r),
            (0.96 * r, 0.12 * r),
            (0.0, 0.1 * r),
        ],
    );
    turned(
        &mut one,
        lens,
        Vec3::ZERO,
        Vec3::Z,
        &[
            (0.0, 0.095 * r),
            (0.965 * r, 0.115 * r),
            (0.93 * r, 0.2 * r),
            (0.6 * r, 0.28 * r),
            (0.0, 0.31 * r),
        ],
    );
    set(o, one, along(n), p);
}

/// A handrail of real tube: both ends turned in and standing on round feet
/// against what it is fixed to. `pts` runs along the rail; `inward` points
/// from the rail to the wall, `off` away.
pub(crate) fn rail(o: &mut Out, role: &str, pts: &[Vec3], inward: Vec3, off: f32, r: f32) {
    let d = inward.normalize_or(-Vec3::Z);
    let mut p = vec![pts[0] + d * (off + 0.002)];
    p.extend_from_slice(pts);
    p.push(pts[pts.len() - 1] + d * (off + 0.002));
    rod(o, role, &p, r, 2.6 * r);
    for e in [pts[0], pts[pts.len() - 1]] {
        boss(o, role, e + d * (off + 0.0015), -d, 2.0 * r, 0.007);
    }
}
