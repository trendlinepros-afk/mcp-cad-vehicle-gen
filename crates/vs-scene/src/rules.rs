//! Hard build rules every machine must pass before it can be saved by
//! Claude, baked or exported:
//!
//! 1. **No clipping.** No part may pass through another part, at rest or
//!    anywhere in its range of motion (each joint is checked at its limits).
//!    The only overlaps allowed are the real-life ones:
//!    - a child on a joint may overlap its parent only around the joint's
//!      pin (the pin passes through both),
//!    - a child on a fixed joint is welded or bolted to its parent,
//!    - pairs declared as contacts: `pin` (a pin through both, at a point),
//!      `slides` (a piston rod in its barrel), `meshes` (interlocking track
//!      links, rollers on the chain, gears).
//! 2. **Everything attaches.** Every solid piece must touch the machine,
//!    directly or through other pieces, the way it is fastened in real life:
//!    nothing floats, no light without a bracket, no door without a hinge
//!    that reaches the frame.

use std::collections::{HashMap, HashSet};

use glam::{Mat4, Vec3};
use serde::{Deserialize, Serialize};

use crate::{Joint, Scene};

/// A declared real-life overlap between two parts (by node name; every
/// node with that name, e.g. all "shoe"s).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Contact {
    pub a: String,
    pub b: String,
    #[serde(flatten)]
    pub kind: ContactKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ContactKind {
    /// A pin through both parts at `point` (in part `a`'s frame): overlap
    /// allowed within `radius` of it.
    Pin { point: [f32; 3], radius: f32 },
    /// One slides inside the other (piston rod in barrel, telescoping boom).
    Slides,
    /// They mesh or roll on each other (track links, rollers on the chain,
    /// gears).
    Meshes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Rule {
    NoClipping,
    MustAttach,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Violation {
    pub rule: Rule,
    /// Part(s) involved.
    pub part: String,
    pub other: Option<String>,
    /// Where (world, default pose unless `pose` says otherwise).
    pub at: [f32; 3],
    /// The joint setting it happens at ("rest" or "boom = max").
    pub pose: String,
    pub message: String,
}

#[derive(Debug, Clone, Copy)]
pub struct Options {
    /// Gap (m) below which two pieces count as touching (attached).
    pub touch: f32,
    /// Overlap points per pair needed to report clipping (filters numeric
    /// noise on exactly touching faces).
    pub min_points: usize,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            touch: 0.003,
            min_points: 2,
        }
    }
}

fn aabb_of(scene: &Scene, node: usize) -> Option<(Vec3, Vec3)> {
    let mut it = scene.nodes[node]
        .surfaces
        .iter()
        .flat_map(|s| s.mesh.positions.iter())
        .map(|p| Vec3::from(*p));
    let first = it.next()?;
    Some(it.fold((first, first), |(a, b), p| (a.min(p), b.max(p))))
}

fn world_box(local: (Vec3, Vec3), m: &Mat4) -> (Vec3, Vec3) {
    let (a, b) = local;
    let mut lo = Vec3::splat(f32::MAX);
    let mut hi = Vec3::splat(f32::MIN);
    for i in 0..8 {
        let c = Vec3::new(
            if i & 1 == 0 { a.x } else { b.x },
            if i & 2 == 0 { a.y } else { b.y },
            if i & 4 == 0 { a.z } else { b.z },
        );
        let w = m.transform_point3(c);
        lo = lo.min(w);
        hi = hi.max(w);
    }
    (lo, hi)
}

fn overlaps(a: (Vec3, Vec3), b: (Vec3, Vec3), pad: f32) -> bool {
    (a.0 - Vec3::splat(pad)).cmple(b.1).all() && (b.0 - Vec3::splat(pad)).cmple(a.1).all()
}

/// Zones (world) where a pair may overlap: (point, optional axis, radius).
type Zone = (Vec3, Option<Vec3>, f32);

fn joint_zone(
    scene: &Scene,
    world: &[Mat4],
    child: usize,
    local_box: (Vec3, Vec3),
) -> Option<Zone> {
    let n = &scene.nodes[child];
    let parent = n.parent?;
    // Pin size: proportional to the child's smallest extent, within reason.
    let ext = local_box.1 - local_box.0;
    let r = (ext.min_element() * 0.6).clamp(0.015, 0.35);
    let origin = world[child].transform_point3(Vec3::ZERO);
    let axis = match &n.joint {
        Joint::Fixed => return None,
        Joint::Revolute { axis, .. } | Joint::Spin { axis, .. } => Some(
            world[parent]
                .transform_vector3(Vec3::from(*axis))
                .normalize_or_zero(),
        ),
        Joint::Aim { .. } => Some(world[child].transform_vector3(Vec3::Y)),
        Joint::AimY { .. } | Joint::Reach { .. } => Some(world[parent].transform_vector3(Vec3::Y)),
        Joint::Drive { .. } | Joint::OnPath { .. } => None,
    };
    Some((origin, axis, r))
}

fn in_zone(p: Vec3, z: &Zone) -> bool {
    let d = p - z.0;
    match z.1 {
        Some(axis) if axis != Vec3::ZERO => (d - axis * d.dot(axis)).length() <= z.2,
        _ => d.length() <= z.2,
    }
}

fn pose_label(scene: &Scene, changed: Option<(usize, &str)>) -> String {
    match changed {
        None => "rest".into(),
        Some((j, end)) => format!("{} = {end}", scene.nodes[j].name),
    }
}

/// A pose to check, and which joint was moved to its "min"/"max" end.
pub type Pose<'a> = (Vec<f32>, Option<(usize, &'a str)>);

/// Per-node solids for fast inside tests (object space).
struct Solids {
    bvh: Vec<Option<crate::bvh::Bvh>>,
    verts: Vec<Vec<Vec3>>,
}

impl Solids {
    fn new(scene: &Scene) -> Self {
        let mut bvh = Vec::new();
        let mut verts = Vec::new();
        for n in &scene.nodes {
            let tris: Vec<[Vec3; 3]> = n
                .surfaces
                .iter()
                .filter(|s| {
                    scene
                        .materials
                        .get(s.material)
                        .is_none_or(|m| m.opacity >= 0.9)
                })
                .flat_map(|s| {
                    s.mesh
                        .indices
                        .chunks_exact(3)
                        .map(|t| [0, 1, 2].map(|k| Vec3::from(s.mesh.positions[t[k] as usize])))
                })
                .collect();
            let mut v: Vec<Vec3> = n
                .surfaces
                .iter()
                .filter(|s| {
                    scene
                        .materials
                        .get(s.material)
                        .is_none_or(|m| m.opacity >= 0.9)
                })
                .flat_map(|s| s.mesh.positions.iter().map(|p| Vec3::from(*p)))
                .collect();
            v.sort_by(|a, b| {
                a.x.total_cmp(&b.x)
                    .then(a.y.total_cmp(&b.y))
                    .then(a.z.total_cmp(&b.z))
            });
            v.dedup_by(|a, b| a.distance_squared(*b) < 1e-12);
            bvh.push(if tris.is_empty() {
                None
            } else {
                Some(crate::bvh::Bvh::new(tris))
            });
            verts.push(v);
        }
        Self { bvh, verts }
    }

    /// Points of `a` inside `b` (world), at most `cap`.
    fn inside(
        &self,
        world: &[Mat4],
        local: &[Option<(Vec3, Vec3)>],
        a: usize,
        b: usize,
        cap: usize,
    ) -> Vec<Vec3> {
        let Some(bvh) = &self.bvh[b] else {
            return Vec::new();
        };
        let Some((lo, hi)) = local[b] else {
            return Vec::new();
        };
        let to_b = world[b].inverse() * world[a];
        let mut out = Vec::new();
        for v in &self.verts[a] {
            let q = to_b.transform_point3(*v);
            if q.cmplt(lo).any() || q.cmpgt(hi).any() {
                continue;
            }
            if bvh.inside(q) {
                out.push(world[a].transform_point3(*v));
                if out.len() >= cap {
                    break;
                }
            }
        }
        out
    }
}

/// Clipping in the given poses (each with what was moved, for the report).
pub fn clipping_in_poses(scene: &Scene, poses: &[Pose], opts: &Options) -> Vec<Violation> {
    clipping_with(scene, poses, opts, &Solids::new(scene))
}

/// As `clipping_in_poses`, with the solids built once by the caller (they
/// depend only on the geometry, not the pose or joint limits).
fn clipping_with(scene: &Scene, poses: &[Pose], opts: &Options, solids: &Solids) -> Vec<Violation> {
    let rest = scene.default_pose();
    let n = scene.nodes.len();
    let local: Vec<Option<(Vec3, Vec3)>> = (0..n).map(|i| aabb_of(scene, i)).collect();
    // Declared contacts for a pair, with the node whose frame a pin's
    // point is given in (the contact's `a`).
    let by_name = |a: usize, b: usize| -> Vec<(&ContactKind, usize)> {
        let (na, nb) = (&scene.nodes[a].name, &scene.nodes[b].name);
        scene
            .contacts
            .iter()
            .filter_map(|c| {
                if &c.a == na && &c.b == nb {
                    Some((&c.kind, a))
                } else if &c.a == nb && &c.b == na {
                    Some((&c.kind, b))
                } else {
                    None
                }
            })
            .collect()
    };
    let rest_world = scene.world_transforms(&rest);
    let mut out: Vec<Violation> = Vec::new();
    let mut reported: HashMap<(usize, usize), ()> = HashMap::new();
    for (pose, label) in poses {
        let world = scene.world_transforms(pose);
        let boxes: Vec<Option<(Vec3, Vec3)>> = (0..n)
            .map(|i| local[i].map(|b| world_box(b, &world[i])))
            .collect();
        for a in 0..n {
            let Some(ba) = boxes[a] else { continue };
            for b in a + 1..n {
                let Some(bb) = boxes[b] else { continue };
                if !overlaps(ba, bb, 0.0) || reported.contains_key(&(a, b)) {
                    continue;
                }
                // Away from rest, only pairs that moved relative to each other.
                if label.is_some() {
                    let rel = world[a].inverse() * world[b];
                    let rel0 = rest_world[a].inverse() * rest_world[b];
                    if rel.abs_diff_eq(rel0, 1e-5) {
                        continue;
                    }
                }
                let (pa, pb) = (scene.nodes[a].parent, scene.nodes[b].parent);
                let mut zones: Vec<Zone> = Vec::new();
                // Parent and child: welded (fixed) or pinned at the joint.
                for (child, par) in [(b, pb == Some(a)), (a, pa == Some(b))] {
                    if !par {
                        continue;
                    }
                    match joint_zone(scene, &world, child, local[child].unwrap()) {
                        None if matches!(scene.nodes[child].joint, Joint::Fixed) => {
                            zones.push((Vec3::ZERO, None, f32::INFINITY));
                        }
                        Some(z) => zones.push(z),
                        None => {}
                    }
                }
                let kinds = by_name(a, b);
                if kinds
                    .iter()
                    .any(|(k, _)| matches!(k, ContactKind::Slides | ContactKind::Meshes))
                {
                    continue;
                }
                for (k, owner) in kinds {
                    if let ContactKind::Pin { point, radius } = k {
                        zones.push((
                            world[owner].transform_point3(Vec3::from(*point)),
                            None,
                            *radius,
                        ));
                    }
                }
                if zones.iter().any(|z| z.2.is_infinite()) {
                    continue;
                }
                let mut pts = solids.inside(&world, &local, a, b, 400);
                let flush_b = pts.len();
                pts.extend(solids.inside(&world, &local, b, a, 400));
                // Points lying on the other part's surface are faces bolted
                // flat together (touching, not clipping).
                let mut kept = Vec::new();
                for (i, p) in pts.iter().enumerate() {
                    if zones.iter().any(|z| in_zone(*p, z)) {
                        continue;
                    }
                    let other = if i < flush_b { b } else { a };
                    if depth_below_surface(scene, &world, other, *p) > 0.0015 {
                        kept.push(*p);
                    }
                    if kept.len() >= opts.min_points.max(4) {
                        break;
                    }
                }
                let pts = kept;
                if pts.len() >= opts.min_points {
                    reported.insert((a, b), ());
                    out.push(Violation {
                        rule: Rule::NoClipping,
                        part: scene.nodes[a].name.clone(),
                        other: Some(scene.nodes[b].name.clone()),
                        at: pts[0].to_array(),
                        pose: pose_label(scene, *label),
                        message: format!(
                            "{} passes through {} ({} points){}",
                            scene.nodes[a].name,
                            scene.nodes[b].name,
                            pts.len(),
                            match label {
                                None => String::new(),
                                Some(_) => format!(" when {}", pose_label(scene, *label)),
                            }
                        ),
                    });
                }
            }
        }
    }
    out
}

/// Rule 1: no clipping: at rest, through each joint's travel in steps
/// (so a part that only touches halfway is caught), and with joints that
/// carry one another moved together (a stick folding while the boom
/// lifts); hoses and every other piece included.
pub fn check_clipping(scene: &Scene, opts: &Options) -> Vec<Violation> {
    clipping_in_poses(scene, &sweep_poses(scene).as_poses(), opts)
}

/// Joints that carry one another moved together (boom and stick, swing
/// and boom): where an arm reaches the rest of the machine (a bucket onto
/// its own tracks or cab) or a part that follows both (a cylinder). Real
/// machines leave these to the operator, so they are warnings, not
/// refusals; the game shows them passing through. One per pair.
pub fn combination_clashes(scene: &Scene, opts: &Options) -> Vec<Violation> {
    let sweep = sweep_poses(scene);
    let solids = Solids::new(scene);
    let single = clipping_with(scene, &sweep.as_poses(), opts, &solids);
    let mut out: Vec<Violation> = Vec::new();
    for (pose, root, _inner, label) in &sweep.combos {
        for v in clipping_with(
            scene,
            &[(pose.clone(), Some((*root, label.as_str())))],
            opts,
            &solids,
        ) {
            let same = |w: &Violation| {
                (w.part == v.part && w.other == v.other)
                    || (Some(&w.part) == v.other.as_ref() && w.other.as_ref() == Some(&v.part))
            };
            if !single.iter().any(same) && !out.iter().any(same) {
                out.push(v);
            }
        }
    }
    out
}

/// The poses `check_clipping` looks at (owned, with their labels).
pub struct Sweep {
    rest: Vec<f32>,
    labels: Vec<(Vec<f32>, usize, String)>,
    /// Two joints moved together: (pose, outer joint's node, inner
    /// joint's node, label).
    pub combos: Vec<(Vec<f32>, usize, usize, String)>,
}

impl Sweep {
    pub fn as_poses(&self) -> Vec<Pose<'_>> {
        let mut poses: Vec<Pose> = vec![(self.rest.clone(), None)];
        poses.extend(
            self.labels
                .iter()
                .map(|(p, n, l)| (p.clone(), Some((*n, l.as_str())))),
        );
        poses
    }

    pub fn len(&self) -> usize {
        self.labels.len() + self.combos.len() + 1
    }

    pub fn is_empty(&self) -> bool {
        false
    }
}

pub fn sweep_poses(scene: &Scene) -> Sweep {
    let rest = scene.default_pose();
    let joints = scene.joints();
    let range = |j: &crate::JointInfo| match scene.nodes[j.node].joint {
        Joint::Drive { .. } => (j.default - 0.07, j.default + 0.13),
        _ => (j.min, j.max),
    };
    let unit = |j: &crate::JointInfo, v: f32| match j.kind {
        crate::JointKind::Angle => format!("{:.0}°", v.to_degrees()),
        crate::JointKind::Distance => format!("{:.0} mm", v * 1000.0),
    };
    let mut labels: Vec<(Vec<f32>, usize, String)> = Vec::new();
    const STEPS: usize = 8;
    for j in &joints {
        let (lo, hi) = range(j);
        for k in 0..=STEPS {
            let v = lo + (hi - lo) * k as f32 / STEPS as f32;
            let mut p = rest.clone();
            p[j.node] = v;
            let end = match k {
                0 => "min".to_string(),
                STEPS => "max".to_string(),
                _ => unit(j, v),
            };
            labels.push((p, j.node, end));
        }
    }
    // Joints that carry one another (ancestor and descendant), on a grid.
    let carries = |a: usize, b: usize| {
        let mut x = scene.nodes[b].parent;
        while let Some(p) = x {
            if p == a {
                return true;
            }
            x = scene.nodes[p].parent;
        }
        false
    };
    let moving: Vec<&crate::JointInfo> = joints
        .iter()
        .filter(|j| !matches!(scene.nodes[j.node].joint, Joint::Drive { .. }))
        .collect();
    let mut combos = Vec::new();
    const GRID: usize = 4;
    for a in &moving {
        for b in &moving {
            if !carries(a.node, b.node) {
                continue;
            }
            let ((alo, ahi), (blo, bhi)) = (range(a), range(b));
            for i in 0..=GRID {
                for k in 0..=GRID {
                    let va = alo + (ahi - alo) * i as f32 / GRID as f32;
                    let vb = blo + (bhi - blo) * k as f32 / GRID as f32;
                    if (va - rest[a.node]).abs() < 1e-4 || (vb - rest[b.node]).abs() < 1e-4 {
                        continue; // one joint alone: in the sweep above
                    }
                    let mut p = rest.clone();
                    p[a.node] = va;
                    p[b.node] = vb;
                    combos.push((
                        p,
                        a.node,
                        b.node,
                        format!(
                            "{} with {} = {}",
                            unit(a, va),
                            scene.nodes[b.node].name,
                            unit(b, vb)
                        ),
                    ));
                }
            }
        }
    }
    Sweep {
        rest,
        labels,
        combos,
    }
}

/// Real machines stop each joint before parts meet (cylinder stroke, end
/// stops). Narrow every joint's range to where it is clear of clipping,
/// keeping a small margin. Returns what was changed (for the report).
pub fn fit_joint_limits(scene: &mut Scene, opts: &Options) -> Vec<String> {
    let mut changes = Vec::new();
    let solids = Solids::new(scene);
    for j in scene.joints() {
        if !matches!(scene.nodes[j.node].joint, Joint::Revolute { .. }) {
            continue;
        }
        for upper in [false, true] {
            let end = if upper { j.max } else { j.min };
            let clear = |s: &Scene, v: f32| {
                let mut p = s.default_pose();
                p[j.node] = v;
                clipping_with(s, &[(p, Some((j.node, "probe")))], opts, &solids).is_empty()
            };
            if (end - j.default).abs() < 1e-4 {
                continue;
            }
            // Walk out from rest in steps (parts can meet halfway and part
            // again before the stop); stop at the first clash.
            const STEPS: usize = 16;
            let first_bad = (1..=STEPS)
                .map(|k| j.default + (end - j.default) * k as f32 / STEPS as f32)
                .find(|v| !clear(scene, *v));
            let Some(first_bad) = first_bad else {
                continue;
            };
            let (mut ok, mut bad) = (first_bad - (end - j.default) / STEPS as f32, first_bad);
            for _ in 0..8 {
                let mid = (ok + bad) * 0.5;
                if clear(scene, mid) {
                    ok = mid;
                } else {
                    bad = mid;
                }
            }
            // A little margin back toward the rest angle.
            let limit = ok - (ok - j.default) * 0.03;
            if let Joint::Revolute { min, max, .. } = &mut scene.nodes[j.node].joint {
                if upper {
                    *max = limit;
                } else {
                    *min = limit;
                }
            }
            changes.push(format!(
                "{} {} limited to {:.0} deg (was {:.0}) so parts don't meet",
                scene.nodes[j.node].name,
                if upper { "max" } else { "min" },
                limit.to_degrees(),
                end.to_degrees()
            ));
        }
    }
    changes
}

/// What a joint meets just past its fitted limit, on the way to the angle
/// `wanted` (radians) that was asked for: "boom meets canopy".
pub fn what_stops(scene: &Scene, node: usize, wanted: f32, opts: &Options) -> Option<String> {
    let Joint::Revolute { min, max, .. } = scene.nodes[node].joint else {
        return None;
    };
    let from = if (wanted - min).abs() < (wanted - max).abs() {
        min
    } else {
        max
    };
    if (wanted - from).abs() < 0.5f32.to_radians() {
        return None;
    }
    // Open the joint's own range so the probe pose isn't clamped back.
    let mut open = scene.clone();
    if let Joint::Revolute { min, max, .. } = &mut open.nodes[node].joint {
        *min = min.min(wanted);
        *max = max.max(wanted);
    }
    let solids = Solids::new(&open);
    let step = (wanted - from).signum() * 3f32.to_radians().min((wanted - from).abs());
    let mut p = open.default_pose();
    p[node] = from + step;
    clipping_with(&open, &[(p, Some((node, "probe")))], opts, &solids)
        .first()
        .map(|v| match &v.other {
            Some(o) => format!("{} meets {}", v.part, o),
            None => v.part.clone(),
        })
}

/// How far `p` (inside node `node`) is from that node's surface (m).
fn depth_below_surface(scene: &Scene, world: &[Mat4], node: usize, p: Vec3) -> f32 {
    let q = world[node].inverse().transform_point3(p);
    let mut best = f32::MAX;
    for s in &scene.nodes[node].surfaces {
        let pos = &s.mesh.positions;
        for t in s.mesh.indices.chunks_exact(3) {
            let (a, b, c) = (
                Vec3::from(pos[t[0] as usize]),
                Vec3::from(pos[t[1] as usize]),
                Vec3::from(pos[t[2] as usize]),
            );
            // Cheap reject: triangle box farther than the best so far.
            let lo = a.min(b).min(c) - Vec3::splat(best.min(1.0));
            let hi = a.max(b).max(c) + Vec3::splat(best.min(1.0));
            if q.cmplt(lo).any() || q.cmpgt(hi).any() {
                continue;
            }
            best = best.min(point_triangle(q, a, b, c));
            if best < 1e-4 {
                return best;
            }
        }
    }
    best
}

/// Closest distance from `p` to triangle (a, b, c).
pub(crate) fn point_triangle(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> f32 {
    let ab = b - a;
    let ac = c - a;
    let ap = p - a;
    let d1 = ab.dot(ap);
    let d2 = ac.dot(ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return ap.length();
    }
    let bp = p - b;
    let d3 = ab.dot(bp);
    let d4 = ac.dot(bp);
    if d3 >= 0.0 && d4 <= d3 {
        return bp.length();
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return (p - (a + ab * v)).length();
    }
    let cp = p - c;
    let d5 = ab.dot(cp);
    let d6 = ac.dot(cp);
    if d6 >= 0.0 && d5 <= d6 {
        return cp.length();
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return (p - (a + ac * w)).length();
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return (p - (b + (c - b) * w)).length();
    }
    let denom = 1.0 / (va + vb + vc);
    let v = vb * denom;
    let w = vc * denom;
    (p - (a + ab * v + ac * w)).length()
}

fn find(parent: &mut [usize], mut x: usize) -> usize {
    while parent[x] != x {
        parent[x] = parent[parent[x]];
        x = parent[x];
    }
    x
}

/// Rule 2: every solid piece is attached to the machine.
#[allow(clippy::needless_range_loop)] // union-find over parallel arrays
pub fn check_attachment(scene: &Scene, opts: &Options) -> Vec<Violation> {
    let pose = scene.default_pose();
    let world = scene.world_transforms(&pose);
    // Pieces: connected parts of each node's mesh (all its surfaces).
    struct Piece {
        node: usize,
        tris: Vec<[Vec3; 3]>,
        verts: Vec<Vec3>,
        lo: Vec3,
        hi: Vec3,
    }
    let mut pieces: Vec<Piece> = Vec::new();
    for (ni, node) in scene.nodes.iter().enumerate() {
        let mut pos: Vec<Vec3> = Vec::new();
        let mut tris: Vec<[usize; 3]> = Vec::new();
        let mut weld: HashMap<[i64; 3], usize> = HashMap::new();
        for s in &node.surfaces {
            let ids: Vec<usize> = s
                .mesh
                .positions
                .iter()
                .map(|p| {
                    let w = world[ni].transform_point3(Vec3::from(*p));
                    let k = w.to_array().map(|v| (v as f64 * 2e4).round() as i64);
                    *weld.entry(k).or_insert_with(|| {
                        pos.push(w);
                        pos.len() - 1
                    })
                })
                .collect();
            for t in s.mesh.indices.chunks_exact(3) {
                tris.push([ids[t[0] as usize], ids[t[1] as usize], ids[t[2] as usize]]);
            }
        }
        let mut uf: Vec<usize> = (0..pos.len()).collect();
        for t in &tris {
            let r = find(&mut uf, t[0]);
            for &v in &t[1..] {
                let q = find(&mut uf, v);
                if q != r {
                    uf[q] = r;
                }
            }
        }
        let mut groups: HashMap<usize, Piece> = HashMap::new();
        for t in &tris {
            let r = find(&mut uf, t[0]);
            let tri = [pos[t[0]], pos[t[1]], pos[t[2]]];
            let p = groups.entry(r).or_insert_with(|| Piece {
                node: ni,
                tris: Vec::new(),
                verts: Vec::new(),
                lo: Vec3::splat(f32::MAX),
                hi: Vec3::splat(f32::MIN),
            });
            for v in tri {
                p.lo = p.lo.min(v);
                p.hi = p.hi.max(v);
            }
            p.tris.push(tri);
        }
        for (i, p) in pos.iter().enumerate() {
            let r = find(&mut uf, i);
            if let Some(g) = groups.get_mut(&r) {
                g.verts.push(*p);
            }
        }
        let mut gs: Vec<Piece> = groups.into_values().collect();
        gs.sort_by(|a, b| a.lo.x.total_cmp(&b.lo.x).then(a.lo.y.total_cmp(&b.lo.y)));
        pieces.extend(gs);
    }
    let np = pieces.len();
    if np < 2 {
        return Vec::new();
    }
    // Triangle grid for proximity queries.
    let cell = 0.05f32;
    let key = |p: Vec3| {
        (
            (p.x / cell).floor() as i32,
            (p.y / cell).floor() as i32,
            (p.z / cell).floor() as i32,
        )
    };
    let mut grid: HashMap<(i32, i32, i32), Vec<(u32, u32)>> = HashMap::new();
    for (pi, p) in pieces.iter().enumerate() {
        for (ti, t) in p.tris.iter().enumerate() {
            let lo = t[0].min(t[1]).min(t[2]) - Vec3::splat(opts.touch);
            let hi = t[0].max(t[1]).max(t[2]) + Vec3::splat(opts.touch);
            let (a, b) = (key(lo), key(hi));
            if ((b.0 - a.0 + 1) as i64) * ((b.1 - a.1 + 1) as i64) * ((b.2 - a.2 + 1) as i64)
                > 20_000
            {
                continue; // degenerate giant triangle: skip in the grid
            }
            for x in a.0..=b.0 {
                for y in a.1..=b.1 {
                    for z in a.2..=b.2 {
                        grid.entry((x, y, z))
                            .or_default()
                            .push((pi as u32, ti as u32));
                    }
                }
            }
        }
    }
    let mut uf: Vec<usize> = (0..np).collect();
    // Touching: a vertex of one piece within `touch` of another's surface.
    for (pi, p) in pieces.iter().enumerate() {
        for v in &p.verts {
            if let Some(list) = grid.get(&key(*v)) {
                for &(qi, ti) in list {
                    let qi = qi as usize;
                    if qi == pi || find(&mut uf, qi) == find(&mut uf, pi) {
                        continue;
                    }
                    let t = &pieces[qi].tris[ti as usize];
                    if point_triangle(*v, t[0], t[1], t[2]) <= opts.touch {
                        let (r1, r2) = (find(&mut uf, pi), find(&mut uf, qi));
                        uf[r1] = r2;
                    }
                }
            }
        }
    }
    // Sunk inside another piece entirely (a pin hidden in a boss).
    let inside = |p: Vec3, piece: &Piece| -> bool {
        let d = Vec3::new(0.5773, 0.6123, 0.5401).normalize();
        let mut crossings = 0;
        for t in &piece.tris {
            let (e1, e2) = (t[1] - t[0], t[2] - t[0]);
            let h = d.cross(e2);
            let det = e1.dot(h);
            if det.abs() < 1e-12 {
                continue;
            }
            let f = 1.0 / det;
            let s = p - t[0];
            let u = f * s.dot(h);
            if !(0.0..=1.0).contains(&u) {
                continue;
            }
            let q = s.cross(e1);
            let v = f * d.dot(q);
            if v < 0.0 || u + v > 1.0 {
                continue;
            }
            if f * e2.dot(q) > 1e-7 {
                crossings += 1;
            }
        }
        crossings % 2 == 1
    };
    for pi in 0..np {
        for qi in 0..np {
            if pi == qi || find(&mut uf, pi) == find(&mut uf, qi) {
                continue;
            }
            let (p, q) = (&pieces[pi], &pieces[qi]);
            if !overlaps((p.lo, p.hi), (q.lo, q.hi), 0.0) {
                continue;
            }
            // Sample vertices spread over the piece (overlapping solids
            // whose surfaces cross have some vertices inside each other).
            let step = (p.verts.len() / 24).max(1);
            if p.verts
                .iter()
                .step_by(step)
                .any(|v| v.cmpge(q.lo).all() && v.cmple(q.hi).all() && inside(*v, q))
            {
                let (r1, r2) = (find(&mut uf, pi), find(&mut uf, qi));
                uf[r1] = r2;
            }
        }
    }
    // Surfaces that cross: an edge of one piece passing through a face of
    // the other (welded plates, interlocking links).
    let seg_hits = |a: Vec3, b: Vec3, t: &[Vec3; 3]| -> bool {
        let d = b - a;
        let (e1, e2) = (t[1] - t[0], t[2] - t[0]);
        let h = d.cross(e2);
        let det = e1.dot(h);
        if det.abs() < 1e-12 {
            return false;
        }
        let f = 1.0 / det;
        let s = a - t[0];
        let u = f * s.dot(h);
        if !(0.0..=1.0).contains(&u) {
            return false;
        }
        let q = s.cross(e1);
        let v = f * d.dot(q);
        if v < 0.0 || u + v > 1.0 {
            return false;
        }
        let tt = f * e2.dot(q);
        (0.0..=1.0).contains(&tt)
    };
    for pi in 0..np {
        for qi in pi + 1..np {
            if find(&mut uf, pi) == find(&mut uf, qi) {
                continue;
            }
            let (p, q) = (&pieces[pi], &pieces[qi]);
            if !overlaps((p.lo, p.hi), (q.lo, q.hi), 0.0) {
                continue;
            }
            let lo = p.lo.max(q.lo) - Vec3::splat(opts.touch);
            let hi = p.hi.min(q.hi) + Vec3::splat(opts.touch);
            let near = |t: &[Vec3; 3]| {
                let (a, b) = (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]));
                a.cmple(hi).all() && b.cmpge(lo).all()
            };
            let pt: Vec<&[Vec3; 3]> = p.tris.iter().filter(|t| near(t)).collect();
            let qt: Vec<&[Vec3; 3]> = q.tris.iter().filter(|t| near(t)).collect();
            if pt.len() * qt.len() > 4_000_000 {
                continue;
            }
            let crossed = pt
                .iter()
                .any(|a| (0..3).any(|k| qt.iter().any(|b| seg_hits(a[k], a[(k + 1) % 3], b))))
                || qt
                    .iter()
                    .any(|a| (0..3).any(|k| pt.iter().any(|b| seg_hits(a[k], a[(k + 1) % 3], b))));
            if crossed {
                let (r1, r2) = (find(&mut uf, pi), find(&mut uf, qi));
                uf[r1] = r2;
            }
        }
    }
    // Hoses attach the parts at their two ends.
    for h in &scene.hoses {
        let ends = [
            (
                h.a.node,
                world[h.a.node].transform_point3(Vec3::from(h.a.point)),
            ),
            (
                h.b.node,
                world[h.b.node].transform_point3(Vec3::from(h.b.point)),
            ),
        ];
        let near: Vec<usize> = ends
            .iter()
            .filter_map(|(node, at)| {
                (0..np)
                    .filter(|&i| pieces[i].node == *node)
                    .min_by(|&i, &j| {
                        let di = pieces[i]
                            .verts
                            .iter()
                            .map(|v| v.distance_squared(*at))
                            .fold(f32::MAX, f32::min);
                        let dj = pieces[j]
                            .verts
                            .iter()
                            .map(|v| v.distance_squared(*at))
                            .fold(f32::MAX, f32::min);
                        di.total_cmp(&dj)
                    })
            })
            .collect();
        if near.len() == 2 {
            let (r1, r2) = (find(&mut uf, near[0]), find(&mut uf, near[1]));
            uf[r1] = r2;
        }
    }
    // The machine is the group that joins the most parts (between equals,
    // the one with most of the first part, the frame); the rest float. Not
    // the one with most triangles: one loose tyre can have more than a
    // plain frame with its axles.
    let first = pieces.iter().map(|p| p.node).min().unwrap_or(0);
    let mut size: HashMap<usize, (HashSet<usize>, usize, usize)> = HashMap::new();
    for (i, p) in pieces.iter().enumerate() {
        let g = size.entry(find(&mut uf, i)).or_default();
        g.0.insert(p.node);
        g.1 += if p.node == first { p.tris.len() } else { 0 };
        g.2 += p.tris.len();
    }
    let main = size
        .iter()
        .max_by_key(|(r, g)| (g.0.len(), g.1, g.2, **r))
        .map(|(r, _)| *r)
        .unwrap_or(0);
    if std::env::var("VS_RULES_DEBUG").is_ok() {
        let mut groups: HashMap<usize, (Vec<String>, Vec3, Vec3)> = HashMap::new();
        for i in 0..np {
            let r = find(&mut uf, i);
            let name = &scene.nodes[pieces[i].node].name;
            let g = groups
                .entry(r)
                .or_insert((Vec::new(), pieces[i].lo, pieces[i].hi));
            g.1 = g.1.min(pieces[i].lo);
            g.2 = g.2.max(pieces[i].hi);
            if !g.0.contains(name) {
                g.0.push(name.clone());
            }
        }
        for (r, g) in &groups {
            eprintln!(
                "group {} tris: {:?} box {:.3?}..{:.3?}",
                size[r].2,
                &g.0[..g.0.len().min(6)],
                g.1,
                g.2
            );
        }
    }
    let mut out = Vec::new();
    // Each floating piece: its size, where, and the gap to the nearest
    // piece of the machine (which part that is).
    let main_idx: Vec<usize> = (0..np).filter(|&i| find(&mut uf, i) == main).collect();
    let gap_of = |p: &Piece| -> Option<(f32, usize)> {
        let mut best: Option<(f32, usize)> = None;
        let step = (p.verts.len() / 300).max(1);
        for &m in &main_idx {
            let q = &pieces[m];
            // Box gap first: skip what can't beat the best so far.
            let d = (q.lo - p.hi).max(p.lo - q.hi).max(Vec3::ZERO).length();
            if best.is_some_and(|b| d >= b.0) || d > 2.0 {
                continue;
            }
            for v in p.verts.iter().step_by(step) {
                for tri in &q.tris {
                    let dd = point_triangle(*v, tri[0], tri[1], tri[2]);
                    if dd.is_finite() && best.is_none_or(|b| dd < b.0) {
                        best = Some((dd, q.node));
                    }
                }
            }
        }
        best
    };
    let mut per_node: HashMap<usize, Vec<String>> = HashMap::new();
    let mut at_of: HashMap<usize, Vec3> = HashMap::new();
    for i in 0..np {
        if find(&mut uf, i) == main {
            continue;
        }
        let p = &pieces[i];
        let size = (p.hi - p.lo) * 1000.0;
        let c = (p.lo + p.hi) * 0.5;
        at_of.entry(p.node).or_insert(c);
        let gap = match gap_of(p) {
            Some((d, n)) => format!("{:.1} mm from `{}`", d * 1000.0, scene.nodes[n].name),
            None => "far from everything".into(),
        };
        per_node.entry(p.node).or_default().push(format!(
            "{:.0}x{:.0}x{:.0} mm piece at ({:.2}, {:.2}, {:.2}), {gap}",
            size.x, size.y, size.z, c.x, c.y, c.z
        ));
    }
    let mut nodes: Vec<_> = per_node.into_iter().collect();
    nodes.sort_by_key(|(n, _)| *n);
    for (node, list) in nodes {
        let count = list.len();
        let shown: Vec<String> = list.into_iter().take(4).collect();
        out.push(Violation {
            rule: Rule::MustAttach,
            part: scene.nodes[node].name.clone(),
            other: None,
            at: at_of[&node].to_array(),
            pose: "rest".into(),
            message: format!(
                "{count} piece(s) of {} float free ({}{}): attach them to the machine the way the real part is fastened (bracket, bolt, weld, hinge pin)",
                scene.nodes[node].name,
                shown.join("; "),
                if count > 4 { "; ..." } else { "" }
            ),
        });
    }
    out
}

/// Rule 1 inside one part: the pieces welded or bolted into a part may be
/// seated into each other (a post into a deck, a boss into a plate), but no
/// piece may pass *through* another (enter one face and come out another,
/// like a pipe through a lug), except short round pins, bolts and shafts,
/// whose bores are implied. Faces of different materials lying in the same
/// plane (they flicker) are caught too.
#[allow(clippy::needless_range_loop)]
pub fn check_within_parts(scene: &Scene, opts: &Options) -> Vec<Violation> {
    struct Piece {
        verts: Vec<Vec3>,
        tris: Vec<[usize; 3]>,
        material: usize,
        lo: Vec3,
        hi: Vec3,
    }
    let pose = scene.default_pose();
    let world = scene.world_transforms(&pose);
    let mut out = Vec::new();
    for (ni, node) in scene.nodes.iter().enumerate() {
        // Pieces: connected parts of the node's mesh (welded by position).
        let mut pos: Vec<Vec3> = Vec::new();
        let mut tri_mat: Vec<([usize; 3], usize)> = Vec::new();
        let mut weld: HashMap<[i64; 3], usize> = HashMap::new();
        for s in &node.surfaces {
            if scene
                .materials
                .get(s.material)
                .is_some_and(|m| m.opacity < 0.9)
            {
                continue;
            }
            let ids: Vec<usize> = s
                .mesh
                .positions
                .iter()
                .map(|p| {
                    let k = p.map(|v| (v as f64 * 2e4).round() as i64);
                    *weld.entry(k).or_insert_with(|| {
                        pos.push(Vec3::from(*p));
                        pos.len() - 1
                    })
                })
                .collect();
            for t in s.mesh.indices.chunks_exact(3) {
                let t = [ids[t[0] as usize], ids[t[1] as usize], ids[t[2] as usize]];
                // A strip of no width would put four triangles on its edge
                // and tear the shell apart there.
                if t[0] != t[1] && t[1] != t[2] && t[2] != t[0] {
                    tri_mat.push((t, s.material));
                }
            }
        }
        if tri_mat.len() < 2 {
            continue;
        }
        // Pieces are closed shells: triangles joined through edges that
        // exactly two triangles share. Boxes that only touch along an edge or
        // at a corner (four triangles on the edge) stay separate shells.
        let mut edge_tris: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
        for (ti, (t, _)) in tri_mat.iter().enumerate() {
            for k in 0..3 {
                let (u, v) = (t[k], t[(k + 1) % 3]);
                if u != v {
                    edge_tris.entry((u.min(v), u.max(v))).or_default().push(ti);
                }
            }
        }
        let mut uf: Vec<usize> = (0..tri_mat.len()).collect();
        for tris in edge_tris.values() {
            if let [x, y] = tris[..] {
                let (r1, r2) = (find(&mut uf, x), find(&mut uf, y));
                if r1 != r2 {
                    uf[r1] = r2;
                }
            }
        }
        let mut groups: HashMap<usize, (Vec<[usize; 3]>, usize)> = HashMap::new();
        for (ti, (t, m)) in tri_mat.iter().enumerate() {
            let r = find(&mut uf, ti);
            let g = groups.entry(r).or_insert((Vec::new(), *m));
            g.0.push(*t);
        }
        let mut pieces: Vec<Piece> = groups
            .into_values()
            .map(|(tris, material)| {
                let mut map: HashMap<usize, usize> = HashMap::new();
                let mut verts = Vec::new();
                let tris: Vec<[usize; 3]> = tris
                    .iter()
                    .map(|t| {
                        t.map(|v| {
                            *map.entry(v).or_insert_with(|| {
                                verts.push(pos[v]);
                                verts.len() - 1
                            })
                        })
                    })
                    .collect();
                let lo = verts.iter().fold(Vec3::splat(f32::MAX), |a, b| a.min(*b));
                let hi = verts.iter().fold(Vec3::splat(f32::MIN), |a, b| a.max(*b));
                Piece {
                    verts,
                    tris,
                    material,
                    lo,
                    hi,
                }
            })
            .collect();
        if pieces.len() < 2 {
            continue;
        }
        pieces.sort_by(|a, b| a.lo.x.total_cmp(&b.lo.x));
        let bvhs: Vec<std::cell::OnceCell<crate::bvh::Bvh>> = (0..pieces.len())
            .map(|_| std::cell::OnceCell::new())
            .collect();
        let bvh_of = |i: usize| -> &crate::bvh::Bvh {
            bvhs[i].get_or_init(|| {
                let p = &pieces[i];
                crate::bvh::Bvh::new(p.tris.iter().map(|t| t.map(|v| p.verts[v])).collect())
            })
        };
        let volume = |p: &Piece| (p.hi - p.lo).max(Vec3::splat(1e-4)).element_product();
        let (mut reported, mut reported_flush) = (0, 0);
        for i in 0..pieces.len() {
            for j in i + 1..pieces.len() {
                if pieces[j].lo.x > pieces[i].hi.x {
                    break;
                }
                if !overlaps(
                    (pieces[i].lo, pieces[i].hi),
                    (pieces[j].lo, pieces[j].hi),
                    -0.0005,
                ) {
                    continue;
                }
                // Does the smaller pass through the larger?
                let (ai, bi) = if volume(&pieces[i]) <= volume(&pieces[j]) {
                    (i, j)
                } else {
                    (j, i)
                };
                let (a, b) = (&pieces[ai], &pieces[bi]);
                let bb = bvh_of(bi);
                // Sample a's whole surface on a grid over each triangle (about
                // every 2 cm), samples linked to their grid neighbours and
                // shared between triangles, so regions connect across faces.
                let mut nodes: Vec<Vec3> = Vec::new();
                let mut links: Vec<(usize, usize)> = Vec::new();
                let mut ids: HashMap<[i64; 3], usize> = HashMap::new();
                let mut id_of = |p: Vec3, nodes: &mut Vec<Vec3>| -> usize {
                    let k = p.to_array().map(|v| (v as f64 * 1e4).round() as i64);
                    *ids.entry(k).or_insert_with(|| {
                        nodes.push(p);
                        nodes.len() - 1
                    })
                };
                for t in &a.tris {
                    let [p0, p1, p2] = t.map(|v| a.verts[v]);
                    let longest = p0.distance(p1).max(p1.distance(p2)).max(p2.distance(p0));
                    let n = ((longest / 0.02).ceil() as usize).clamp(1, 40);
                    let mut row_prev: Vec<usize> = Vec::new();
                    for i in 0..=n {
                        let mut row = Vec::with_capacity(n - i + 1);
                        for j in 0..=n - i {
                            let (u, v) = (i as f32 / n as f32, j as f32 / n as f32);
                            row.push(id_of(p0 + (p1 - p0) * u + (p2 - p0) * v, &mut nodes));
                        }
                        for j in 0..row.len() {
                            if j + 1 < row.len() {
                                links.push((row[j], row[j + 1]));
                            }
                            if !row_prev.is_empty() {
                                links.push((row[j], row_prev[j]));
                                links.push((row[j], row_prev[j + 1]));
                            }
                        }
                        row_prev = row;
                    }
                }
                #[derive(Clone, Copy, PartialEq)]
                enum Where {
                    Inside,
                    Surface,
                    Outside,
                }
                let mut any_inside = false;
                let class: Vec<Where> = nodes
                    .iter()
                    .map(|p| {
                        if p.cmplt(b.lo - Vec3::splat(0.002)).any()
                            || p.cmpgt(b.hi + Vec3::splat(0.002)).any()
                        {
                            return Where::Outside;
                        }
                        if bb.nearest_within(*p, 0.001).is_some() {
                            return Where::Surface;
                        }
                        if bb.inside(*p) {
                            any_inside = true;
                            Where::Inside
                        } else {
                            Where::Outside
                        }
                    })
                    .collect();
                {
                    // Coplanar faces of different materials (they flicker),
                    // whether the piece sits on b or is inlaid flush into it.
                    if a.material != b.material {
                        let flush = a
                            .tris
                            .iter()
                            .filter(|t| {
                                let c = (a.verts[t[0]] + a.verts[t[1]] + a.verts[t[2]]) / 3.0;
                                let n = (a.verts[t[1]] - a.verts[t[0]])
                                    .cross(a.verts[t[2]] - a.verts[t[0]]);
                                let area = n.length() * 0.5;
                                area > 1e-4
                                    && bb.nearest_within(c, 0.0002).is_some_and(|(_, bn)| {
                                        bn.dot(n.normalize_or_zero()) > 0.995
                                    })
                            })
                            .count();
                        if flush >= 2 && std::env::var_os("VS_RULES_DEBUG").is_some() {
                            eprintln!(
                                "flush {flush}: a lo {:.3?} hi {:.3?} | b lo {:.3?} hi {:.3?}",
                                a.lo, a.hi, b.lo, b.hi
                            );
                        }
                        if flush >= 2 && reported_flush < 20 {
                            reported_flush += 1;
                            let at = world[ni].transform_point3((a.lo + a.hi) * 0.5);
                            out.push(Violation {
                                rule: Rule::NoClipping,
                                part: node.name.clone(),
                                other: None,
                                at: at.to_array(),
                                pose: "rest".into(),
                                message: format!(
                                    "within {}: a {} piece ({}) has faces in the same plane as a {} piece's (they flicker); set one slightly proud or recessed",
                                    node.name,
                                    scene.materials.get(a.material).map(|m| m.name.as_str()).unwrap_or("?"),
                                    dims(a.lo, a.hi),
                                    scene.materials.get(b.material).map(|m| m.name.as_str()).unwrap_or("?"),
                                ),
                            });
                        }
                    }
                }
                if !any_inside {
                    continue;
                }
                // Outside regions of a, connected through outside samples.
                let mut ou: Vec<usize> = (0..nodes.len()).collect();
                for &(u, v) in &links {
                    if class[u] == Where::Outside && class[v] == Where::Outside {
                        let (r1, r2) = (find(&mut ou, u), find(&mut ou, v));
                        if r1 != r2 {
                            ou[r1] = r2;
                        }
                    }
                }
                let mut roots: Vec<usize> = (0..nodes.len())
                    .filter(|&k| class[k] == Where::Outside)
                    .map(|k| find(&mut ou, k))
                    .collect();
                roots.sort_unstable();
                roots.dedup();
                // Ignore tiny outside slivers (a few samples at a rounded edge).
                let mut sizes: HashMap<usize, usize> = HashMap::new();
                for k in 0..nodes.len() {
                    if class[k] == Where::Outside {
                        *sizes.entry(find(&mut ou, k)).or_insert(0) += 1;
                    }
                }
                // A region counts when it stands clear of b by more than the
                // touch tolerance (not a sliver along a shared corner).
                let mut clear: HashMap<usize, bool> = HashMap::new();
                for k in 0..nodes.len() {
                    if class[k] == Where::Outside {
                        let r = find(&mut ou, k);
                        let c = clear.entry(r).or_insert(false);
                        if !*c && bb.nearest_within(nodes[k], opts.touch).is_none() {
                            *c = true;
                        }
                    }
                }
                sizes.retain(|r, n| *n >= 3 && clear.get(r).copied().unwrap_or(false));
                let big = sizes.len();
                if big < 2 || pin_through(&a.verts, &b.verts, b.lo, b.hi) {
                    continue;
                }
                if std::env::var_os("VS_RULES_DEBUG").is_some() {
                    for (r, n) in &sizes {
                        let pts: Vec<Vec3> = (0..nodes.len())
                            .filter(|&k| class[k] == Where::Outside && find(&mut ou, k) == *r)
                            .map(|k| nodes[k])
                            .collect();
                        let lo = pts.iter().fold(Vec3::splat(f32::MAX), |a, b| a.min(*b));
                        let hi = pts.iter().fold(Vec3::splat(f32::MIN), |a, b| a.max(*b));
                        eprintln!("   region {n} samples lo {lo:.3?} hi {hi:.3?}");
                    }
                    eprintln!(
                        "within {}: a {} verts lo {:.3?} hi {:.3?} | b {} verts lo {:.3?} hi {:.3?}",
                        node.name,
                        a.verts.len(),
                        a.lo,
                        a.hi,
                        b.verts.len(),
                        b.lo,
                        b.hi
                    );
                }
                if reported < 20 {
                    reported += 1;
                    let inside_at = nodes
                        .iter()
                        .zip(&class)
                        .find(|(_, c)| **c == Where::Inside)
                        .map(|(p, _)| *p)
                        .unwrap_or(a.lo);
                    out.push(Violation {
                        rule: Rule::NoClipping,
                        part: node.name.clone(),
                        other: None,
                        at: world[ni].transform_point3(inside_at).to_array(),
                        pose: "rest".into(),
                        message: format!(
                            "within {}: a {} piece ({}) passes through a {} piece ({}) (goes in one side and out the other); route it around, end it where it's fixed, or make it a separate part",
                            node.name,
                            scene.materials.get(a.material).map(|m| m.name.as_str()).unwrap_or("?"),
                            dims(a.lo, a.hi),
                            scene.materials.get(b.material).map(|m| m.name.as_str()).unwrap_or("?"),
                            dims(b.lo, b.hi),
                        ),
                    });
                }
            }
        }
    }
    out
}

fn dims(lo: Vec3, hi: Vec3) -> String {
    let d = hi - lo;
    format!("{:.2} x {:.2} x {:.2} m", d.x, d.y, d.z)
}

/// A short, straight, round rod (pin, bolt, shaft): allowed through lugs.
fn round_rod(verts: &[Vec3]) -> Option<(Vec3, Vec3, f32)> {
    if verts.len() < 8 {
        return None;
    }
    let n = verts.len() as f32;
    let c = verts.iter().fold(Vec3::ZERO, |a, b| a + *b) / n;
    let cov = |v: Vec3| {
        verts.iter().fold(Vec3::ZERO, |acc, p| {
            let d = *p - c;
            acc + d * d.dot(v)
        })
    };
    // The axis of a rod is its longest direction; of a disc or boss, its
    // shortest. Power iteration finds both.
    let mut long = Vec3::new(0.577, 0.571, 0.583);
    for _ in 0..32 {
        long = cov(long).normalize_or(Vec3::X);
    }
    let big = cov(long).length() * 1.01 + 1e-9;
    let mut short = Vec3::new(0.583, -0.577, 0.571);
    for _ in 0..64 {
        short = (short * big - cov(short)).normalize_or(Vec3::Z);
    }
    [long, short].into_iter().find_map(|axis| {
        let (mut tmin, mut tmax) = (f32::MAX, f32::MIN);
        let radii: Vec<f32> = verts
            .iter()
            .map(|p| {
                let d = *p - c;
                let t = d.dot(axis);
                tmin = tmin.min(t);
                tmax = tmax.max(t);
                (d - axis * t).length()
            })
            .collect();
        // The wall: the largest radius, held by most vertices.
        let rmax = radii.iter().cloned().fold(0.0f32, f32::max);
        if rmax < 1e-4 {
            return None;
        }
        let wall: Vec<usize> = (0..verts.len())
            .filter(|&k| (radii[k] - rmax).abs() < rmax * 0.08)
            .collect();
        let on_wall = wall.len() as f32 / n;
        // Round: the wall goes all the way around the axis.
        let (u, v) = axis.any_orthonormal_pair();
        let mut sectors = 0u8;
        for &k in &wall {
            let d = verts[k] - c;
            let a = d.dot(v).atan2(d.dot(u));
            let s = (((a + std::f32::consts::PI) / std::f32::consts::TAU * 8.0) as usize).min(7);
            sectors |= 1 << s;
        }
        if sectors != 0xff {
            return None;
        }
        // Pins up to 14 diameters long (a boom pin is about 10); longer
        // rods are lines or bars and must not pass through.
        (on_wall > 0.6 && (tmax - tmin) / rmax <= 28.0).then_some((axis, c, rmax))
    })
}

/// A pin, bolt or shaft legitimately through `b`: a short round rod (see
/// [`round_rod`]) through a plate or a part's side walls (b is not longest
/// along the rod), or through a round boss on the same axis. A shaft run
/// along a handle's length and out of its end is not a pin.
fn pin_through(a: &[Vec3], b: &[Vec3], b_lo: Vec3, b_hi: Vec3) -> bool {
    let Some((axis, c, _)) = round_rod(a) else {
        return false;
    };
    if let Some((bx, bc, br)) = round_rod(b) {
        let off = (bc - c) - axis * (bc - c).dot(axis);
        if bx.dot(axis).abs() > 0.98 && off.length() < 0.25 * br {
            return true;
        }
    }
    // b's extent along the rod against its other extents (from its box).
    let ext = b_hi - b_lo;
    let along = ext.dot(axis.abs());
    let largest = ext.max_element();
    along < 0.95 * largest
}

/// All the rules.
pub fn check(scene: &Scene, opts: &Options) -> Vec<Violation> {
    let mut v = check_attachment(scene, opts);
    v.extend(check_clipping(scene, opts));
    v.extend(check_within_parts(scene, opts));
    v.extend(check_hoses(scene));
    v
}

/// Hoses across joints: at every joint angle the hose passes through
/// nothing. (Its first and last bit is inside its own fitting.) One report
/// per hose and part.
pub fn check_hoses(scene: &Scene) -> Vec<Violation> {
    let mut out = Vec::new();
    if scene.hoses.is_empty() {
        return out;
    }
    let solids = Solids::new(scene);
    let local: Vec<_> = (0..scene.nodes.len()).map(|i| aabb_of(scene, i)).collect();
    let sweep = sweep_poses(scene);
    let mut seen: HashMap<(usize, usize), ()> = HashMap::new();
    for (pose, label) in &sweep.as_poses() {
        let world = scene.world_transforms(pose);
        let back: Vec<Mat4> = world.iter().map(|m| m.inverse()).collect();
        for (hi, h) in scene.hoses.iter().enumerate() {
            let pts = scene.hose_curve(h, &world, 32);
            let ends = [pts[0], pts[32]];
            let clear = 8.0 * h.radius;
            for (n, bvh) in solids.bvh.iter().enumerate() {
                let (Some(bvh), Some((lo, hi_))) = (bvh, local[n]) else {
                    continue;
                };
                if seen.contains_key(&(hi, n)) {
                    continue;
                }
                let hit = pts.windows(2).find(|w| {
                    let own = |p: Vec3| {
                        (n == h.a.node && p.distance(ends[0]) < clear)
                            || (n == h.b.node && p.distance(ends[1]) < clear)
                    };
                    if own(w[0]) || own(w[1]) {
                        return false;
                    }
                    let (a, b) = (
                        back[n].transform_point3(w[0]),
                        back[n].transform_point3(w[1]),
                    );
                    if a.max(b).cmplt(lo).any() || a.min(b).cmpgt(hi_).any() {
                        return false;
                    }
                    let l = a.distance(b);
                    l > 1e-6 && bvh.occluded(a, (b - a) / l, l)
                });
                if let Some(w) = hit {
                    seen.insert((hi, n), ());
                    out.push(Violation {
                        rule: Rule::NoClipping,
                        part: h.name.clone(),
                        other: Some(scene.nodes[n].name.clone()),
                        at: w[0].to_array(),
                        pose: pose_label(scene, *label),
                        message: format!(
                            "hose `{}` passes through {}{}: move its ends or turn their dir so the loop swings clear",
                            h.name,
                            scene.nodes[n].name,
                            match label {
                                None => String::new(),
                                Some(_) => format!(" when {}", pose_label(scene, *label)),
                            }
                        ),
                    });
                }
            }
        }
    }
    out
}

/// Violations as a short report for people and for Claude.
pub fn report(v: &[Violation]) -> String {
    if v.is_empty() {
        return "All build rules pass: no clipping, every part attached.".into();
    }
    let mut s = format!("{} build rule violation(s) (hard rules: no clipping, every part attached like the real machine):\n", v.len());
    let all = std::env::var_os("VS_RULES_DEBUG").is_some();
    for x in v.iter().take(if all { v.len() } else { 30 }) {
        s.push_str(&format!(
            "- [{}] {} at ({:.2}, {:.2}, {:.2})\n",
            match x.rule {
                Rule::NoClipping => "clipping",
                Rule::MustAttach => "floating",
            },
            x.message,
            x.at[0],
            x.at[1],
            x.at[2]
        ));
    }
    if v.len() > 30 {
        s.push_str(&format!("... and {} more\n", v.len() - 30));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Finish, Layers, Material, MeshData, Node, Surface};

    fn cube(c: [f32; 3], h: f32) -> MeshData {
        let mut m = MeshData::default();
        let faces: [([f32; 3], [f32; 3], [f32; 3]); 6] = [
            ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
            ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
            ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
            ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
            ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
            ([0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]),
        ];
        let c = Vec3::from(c);
        for (n, u, v) in faces {
            let (n, u, v) = (Vec3::from(n), Vec3::from(u), Vec3::from(v));
            let base = m.positions.len() as u32;
            for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                m.positions.push((c + (n + u * a + v * b) * h).to_array());
                m.normals.push(n.to_array());
            }
            m.indices
                .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
        m
    }

    fn scene(parts: Vec<(&str, Option<usize>, Joint, MeshData)>) -> Scene {
        Scene {
            nodes: parts
                .into_iter()
                .map(|(name, parent, joint, mesh)| Node {
                    name: name.into(),
                    parent,
                    origin: [0.0; 3],
                    joint,
                    surfaces: vec![Surface {
                        material: 0,
                        mesh,
                        texture_size: 0,
                    }],
                })
                .collect(),
            materials: vec![Material {
                name: "m".into(),
                base_color: [1.0; 3],
                roughness: 0.5,
                metallic: 0.0,
                wear: 0.0,
                opacity: 1.0,
                finish: Finish::Paint,
                layers: Layers::default(),
                emissive: 0.0,
            }],
            paths: vec![],
            hoses: vec![],
            condition: 0.0,
            textured: false,
            contacts: vec![],
            rubs: vec![],
        }
    }

    fn boxm(c: [f32; 3], h: [f32; 3]) -> MeshData {
        let mut m = cube([0.0; 3], 1.0);
        for p in &mut m.positions {
            *p = [c[0] + p[0] * h[0], c[1] + p[1] * h[1], c[2] + p[2] * h[2]];
        }
        m
    }

    fn rod(a: [f32; 3], b: [f32; 3], r: f32) -> MeshData {
        // 16-sided closed cylinder.
        let (a, b) = (Vec3::from(a), Vec3::from(b));
        let axis = (b - a).normalize();
        let (u, v) = axis.any_orthonormal_pair();
        let mut m = MeshData::default();
        let n = 16;
        for end in [a, b] {
            for k in 0..n {
                let t = std::f32::consts::TAU * k as f32 / n as f32;
                let d = u * t.cos() + v * t.sin();
                m.positions.push((end + d * r).to_array());
                m.normals.push(d.to_array());
            }
        }
        for k in 0..n as u32 {
            let k2 = (k + 1) % n as u32;
            m.indices
                .extend([k, k2, n as u32 + k2, k, n as u32 + k2, n as u32 + k]);
        }
        for (end, base) in [(a, 0u32), (b, n as u32)] {
            let c = m.positions.len() as u32;
            m.positions.push(end.to_array());
            m.normals.push(axis.to_array());
            for k in 0..n as u32 {
                let k2 = (k + 1) % n as u32;
                if base == 0 {
                    m.indices.extend([c, base + k2, base + k]);
                } else {
                    m.indices.extend([c, base + k, base + k2]);
                }
            }
        }
        m
    }

    fn one_part(pieces: Vec<(usize, MeshData)>) -> Scene {
        let mut s = scene(vec![("part", None, Joint::Fixed, MeshData::default())]);
        s.materials.push(s.materials[0].clone());
        s.materials[1].name = "other".into();
        s.nodes[0].surfaces = pieces
            .into_iter()
            .map(|(material, mesh)| Surface {
                material,
                mesh,
                texture_size: 0,
            })
            .collect();
        s
    }

    #[test]
    fn pieces_passing_through_each_other_in_one_part_are_caught() {
        let plate = boxm([0.0, 0.0, 0.0], [0.5, 0.02, 0.5]);
        // A long pipe through the plate: caught.
        let s = one_part(vec![
            (0, plate.clone()),
            (0, rod([0.0, -1.0, 0.0], [0.0, 1.0, 0.0], 0.02)),
        ]);
        let v = check_within_parts(&s, &Options::default());
        assert_eq!(v.len(), 1, "{v:?}");
        assert!(v[0].message.contains("passes through"));
        // A post seated into the plate from one side: fine.
        let s = one_part(vec![
            (0, plate.clone()),
            (0, rod([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 0.02)),
        ]);
        assert!(check_within_parts(&s, &Options::default()).is_empty());
        // A short pin through it (a pin in its bore): fine.
        let s = one_part(vec![
            (0, plate.clone()),
            (0, rod([0.0, -0.1, 0.0], [0.0, 0.1, 0.0], 0.02)),
        ]);
        assert!(check_within_parts(&s, &Options::default()).is_empty());
        // A shaft run up a grip and out of its top: caught, short as it is.
        let grip = boxm([0.0, 0.0, 0.0], [0.025, 0.025, 0.06]);
        let s = one_part(vec![
            (0, grip),
            (1, rod([0.0, 0.0, -0.1], [0.0, 0.0, 0.075], 0.006)),
        ]);
        assert_eq!(check_within_parts(&s, &Options::default()).len(), 1);
        // A boss flush with both faces: fine.
        let s = one_part(vec![
            (0, plate.clone()),
            (0, rod([0.0, -0.02, 0.0], [0.0, 0.02, 0.0], 0.06)),
        ]);
        assert!(check_within_parts(&s, &Options::default()).is_empty());
    }

    #[test]
    fn flickering_coplanar_faces_are_caught() {
        // A thin plate of another material lying exactly on the big plate's face.
        let s = one_part(vec![
            (0, boxm([0.0, 0.0, 0.0], [0.5, 0.5, 0.05])),
            (1, boxm([0.0, 0.0, 0.03], [0.2, 0.2, 0.02])),
        ]);
        let v = check_within_parts(&s, &Options::default());
        assert!(v.iter().any(|x| x.message.contains("same plane")), "{v:?}");
    }

    #[test]
    fn floating_parts_are_caught() {
        // Base, a box resting on it, and a box hovering 5 cm above.
        let s = scene(vec![
            ("base", None, Joint::Fixed, cube([0.0, 0.0, 0.0], 0.5)),
            ("on_top", Some(0), Joint::Fixed, cube([0.0, 0.0, 0.7], 0.2)),
            (
                "hovering",
                Some(0),
                Joint::Fixed,
                cube([0.0, 0.0, 1.25], 0.1),
            ),
        ]);
        let v = check_attachment(&s, &Options::default());
        assert_eq!(v.len(), 1, "{v:?}");
        assert_eq!(v[0].part, "hovering");
        // Which piece, and how far it is from what.
        let m = &v[0].message;
        assert!(m.contains("200x200x200 mm piece"), "{m}");
        assert!(m.contains("250.0 mm from `on_top`"), "{m}");
    }

    /// A loose wheel has far more triangles than the plain frame it belongs
    /// to: the wheel floats, not the frame and its axles.
    #[test]
    fn a_loose_wheel_is_what_floats() {
        let mut wheel = cube([2.0, 0.0, 0.0], 0.3);
        // The same surface in many more triangles, one of them without area.
        for _ in 0..20 {
            wheel.indices.extend(cube([0.0; 3], 1.0).indices);
        }
        wheel.indices.extend([0, 0, 1]);
        let s = scene(vec![
            ("frame", None, Joint::Fixed, cube([0.0, 0.0, 0.0], 0.5)),
            ("axle", Some(0), Joint::Fixed, cube([0.0, 0.0, 0.6], 0.2)),
            ("wheel", Some(1), Joint::Fixed, wheel),
        ]);
        let v = check_attachment(&s, &Options::default());
        assert_eq!(v.len(), 1, "{v:?}");
        assert_eq!(v[0].part, "wheel");
        assert!(!v[0].message.contains("NaN"), "{}", v[0].message);
    }

    #[test]
    fn clipping_between_unrelated_parts_is_caught_and_declared_contacts_allowed() {
        let mut s = scene(vec![
            ("base", None, Joint::Fixed, cube([0.0, 0.0, 0.0], 0.5)),
            ("arm", None, Joint::Fixed, cube([0.6, 0.0, 0.0], 0.3)),
        ]);
        let v = check_clipping(&s, &Options::default());
        assert_eq!(v.len(), 1, "{v:?}");
        assert_eq!(v[0].rule, Rule::NoClipping);
        s.contacts.push(Contact {
            a: "arm".into(),
            b: "base".into(),
            kind: ContactKind::Slides,
        });
        assert!(check_clipping(&s, &Options::default()).is_empty());
    }

    /// A boom and a hose: they only meet halfway through the boom's travel
    /// (clear at both stops), and the sweep catches it.
    fn boom_and_hose() -> Scene {
        let mut arm = MeshData::default();
        for x in [0.3, 0.6, 0.9, 1.2] {
            let c = cube([x, 0.0, 0.0], 0.1);
            let base = arm.positions.len() as u32;
            arm.positions.extend(c.positions);
            arm.normals.extend(c.normals);
            arm.indices.extend(c.indices.iter().map(|i| i + base));
        }
        scene(vec![
            ("base", None, Joint::Fixed, cube([0.0, 0.0, -2.0], 0.3)),
            (
                "boom",
                Some(0),
                Joint::Revolute {
                    axis: [0.0, 1.0, 0.0],
                    min: -1.0,
                    max: 1.0,
                    default: -1.0,
                },
                arm,
            ),
            ("hose", Some(0), Joint::Fixed, cube([1.0, 0.0, 0.0], 0.06)),
        ])
    }

    #[test]
    fn a_hose_the_boom_only_meets_halfway_is_caught() {
        let s = boom_and_hose();
        // Clear at rest and at both stops...
        let mut ends: Vec<Pose> = vec![(s.default_pose(), None)];
        for (v, end) in [(-1.0, "min"), (1.0, "max")] {
            let mut p = s.default_pose();
            p[1] = v;
            ends.push((p, Some((1, end))));
        }
        assert!(clipping_in_poses(&s, &ends, &Options::default()).is_empty());
        // ...but not on the way.
        let v = check_clipping(&s, &Options::default());
        assert!(
            v.iter()
                .any(|v| v.message.contains("hose") && v.message.contains("boom")),
            "{v:?}"
        );
    }

    #[test]
    fn joints_carried_by_others_are_checked_together() {
        // A stick on the boom: each alone at any angle is clear of a post,
        // but boom down with the stick folded hits it.
        let s = boom_and_hose();
        let sweep = sweep_poses(&s);
        assert!(sweep.len() > 9, "steps through the travel");
        let mut s2 = s.clone();
        s2.nodes.truncate(2);
        s2.nodes.push(Node {
            name: "stick".into(),
            parent: Some(1),
            origin: [1.3, 0.0, 0.0],
            joint: Joint::Revolute {
                axis: [0.0, 1.0, 0.0],
                min: 0.0,
                max: 1.5,
                default: 0.0,
            },
            surfaces: vec![Surface {
                material: 0,
                mesh: cube([0.5, 0.0, 0.0], 0.08),
                texture_size: 0,
            }],
        });
        let combos = sweep_poses(&s2).len() - 1 - 2 * 9;
        assert!(combos >= 16, "{combos} combined poses");
    }

    #[test]
    fn hinged_child_may_only_overlap_at_its_pin() {
        // A lid hinged on a box: overlapping near the hinge is fine; a lid
        // that sinks deep into the box when opened is not.
        let lid = cube([0.4, 0.0, 0.0], 0.08);
        let mut s = scene(vec![
            ("box", None, Joint::Fixed, cube([0.0, 0.0, -0.6], 0.5)),
            (
                "lid",
                Some(0),
                Joint::Revolute {
                    axis: [0.0, 1.0, 0.0],
                    min: -1.4,
                    max: 0.0,
                    default: 0.0,
                },
                lid,
            ),
        ]);
        assert!(check_clipping(&s, &Options::default()).is_empty());
        // Turning the other way swings the lid's far end down into the box.
        if let Joint::Revolute { max, .. } = &mut s.nodes[1].joint {
            *max = 1.4;
        }
        let v = check_clipping(&s, &Options::default());
        assert!(!v.is_empty() && v[0].pose.starts_with("lid = "), "{v:?}");
    }
}
