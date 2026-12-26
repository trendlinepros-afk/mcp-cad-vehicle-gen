//! Real hydraulic cylinders: closed length and stroke from the pin points
//! over the hinges' range, and the checks a real cylinder must pass.

use glam::{Mat4, Vec3};
use vs_parts::custom::{CustomCylinder, CustomMachine};
use vs_scene::{Joint, Scene};

/// Revolute joints on the tree path between two nodes.
fn drivers(scene: &Scene, a: usize, b: usize) -> Vec<usize> {
    let chain = |mut n: usize| {
        let mut v = vec![n];
        while let Some(p) = scene.nodes[n].parent {
            v.push(p);
            n = p;
        }
        v
    };
    let (ca, cb) = (chain(a), chain(b));
    let common = ca.iter().find(|n| cb.contains(n)).copied();
    let path: Vec<usize> = ca
        .iter()
        .take_while(|n| Some(**n) != common)
        .chain(cb.iter().take_while(|n| Some(**n) != common))
        .copied()
        .collect();
    let mut out: Vec<usize> = Vec::new();
    for &n in &path {
        match scene.nodes[n].joint {
            Joint::Revolute { .. } => out.push(n),
            // A linkage bar moves with the hinges between it and the part
            // it follows.
            Joint::Reach { target, .. }
            | Joint::AimY { target, .. }
            | Joint::Aim { target, .. } => {
                if let Some(parent) = scene.nodes[n].parent {
                    out.extend(drivers(scene, parent, target));
                }
            }
            _ => {}
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// The hinged nodes a cylinder turns (through any linkage bars).
pub fn turns(scene: &Scene, c: &CustomCylinder) -> Vec<usize> {
    let at = |name: &str| scene.nodes.iter().position(|n| n.name == name);
    match (at(&c.from), at(&c.to)) {
        (Some(a), Some(b)) => drivers(scene, a, b),
        _ => Vec::new(),
    }
}

/// The pose a pack is written in: hinges at zero.
pub fn rest_pose(scene: &Scene) -> Vec<f32> {
    let mut pose = scene.default_pose();
    for (v, n) in pose.iter_mut().zip(&scene.nodes) {
        if let Joint::Revolute { .. } = n.joint {
            *v = 0.0;
        }
    }
    pose
}

/// Where a cylinder end rides in the game. Packs have no linkages: a bar
/// that follows other parts is drawn with the body it hangs on. So an end
/// pinned to a bar that reaches for another part (a bucket's side links)
/// rides that part instead, at the same place at rest.
pub fn game_end(scene: &Scene, node: usize, point: Vec3) -> (usize, Vec3) {
    match scene.nodes[node].joint {
        Joint::Reach { target, .. } => {
            let w = scene.world_transforms(&rest_pose(scene));
            let world = w[node].transform_point3(point);
            (target, w[target].inverse().transform_point3(world))
        }
        _ => (node, point),
    }
}

/// Does `node` hang on `top` (or is it that node)?
fn under(scene: &Scene, node: usize, top: usize) -> bool {
    let mut at = Some(node);
    while let Some(n) = at {
        if n == top {
            return true;
        }
        at = scene.nodes[n].parent;
    }
    false
}

/// The nearest part up from here that isn't a fixed child.
fn body_of(scene: &Scene, mut node: usize) -> usize {
    while let (Joint::Fixed, Some(p)) = (&scene.nodes[node].joint, scene.nodes[node].parent) {
        node = p;
    }
    node
}

/// One sample of the cylinder over the travel: pin distance, the moment
/// arm about each driving hinge.
struct Sample {
    len: f64,
    arm: f64,
}

fn sweep(scene: &Scene, c: &CustomCylinder) -> Option<Vec<Sample>> {
    let a = scene.nodes.iter().position(|n| n.name == c.from)?;
    let b = scene.nodes.iter().position(|n| n.name == c.to)?;
    let p = |v: [f64; 3]| Vec3::new(v[0] as f32, v[1] as f32, v[2] as f32);
    let (from_point, to_point) = (p(c.from_point), p(c.to_point));
    let ds = drivers(scene, a, b);
    let ranges: Vec<(usize, f32, f32)> = ds
        .iter()
        .filter_map(|&d| match scene.nodes[d].joint {
            Joint::Revolute { min, max, .. } => Some((d, min, max)),
            _ => None,
        })
        .collect();
    let steps = 24usize;
    let total = (steps + 1).pow(ranges.len().min(2) as u32);
    let mut pose = scene.default_pose();
    let mut out = Vec::new();
    for combo in 0..total.max(1) {
        let mut k = combo;
        for &(d, min, max) in ranges.iter().take(2) {
            pose[d] = min + (max - min) * (k % (steps + 1)) as f32 / steps as f32;
            k /= steps + 1;
        }
        let w: Vec<Mat4> = scene.world_transforms(&pose);
        let pa = w[a].transform_point3(from_point);
        let pb = w[b].transform_point3(to_point);
        // Arm: the hinge pin's distance from the cylinder's line, in the
        // plane the hinge turns in.
        // (On a linkage bar it's the bar the cylinder turns.)
        let bar = [b, a]
            .into_iter()
            .find(|&n| matches!(scene.nodes[n].joint, Joint::Reach { .. }));
        let arm = bar
            .or(ranges.first().map(|r| r.0))
            .map(|d| {
                let pin = w[d].transform_point3(Vec3::ZERO);
                let axis = match scene.nodes[d].joint {
                    Joint::Revolute { axis, .. } => w[d.min(scene.nodes.len() - 1)]
                        .transform_vector3(Vec3::from(axis))
                        .normalize_or_zero(),
                    _ => w[d].transform_vector3(Vec3::Y).normalize_or(Vec3::Y),
                };
                let flat = |v: Vec3| v - axis * v.dot(axis);
                let (u, q) = (flat(pb - pa), flat(pin - pa));
                if u.length() < 1e-6 {
                    0.0
                } else {
                    (u.cross(q).length() / u.length()) as f64
                }
            })
            .unwrap_or(1.0);
        out.push(Sample {
            len: pa.distance(pb) as f64,
            arm,
        });
    }
    Some(out)
}

/// A cylinder as the game works it, when one end is pinned to a linkage
/// bar: the end rides the bar's target body, and that body's pin turns
/// only as far as the drawn cylinder reaches without the linkage.
pub struct GameCylinder {
    /// The scene node each end rides in the game.
    pub from: usize,
    pub to: usize,
    pub closed: f64,
    pub stroke: f64,
    /// The hinge node whose range the game must narrow, and to what
    /// (radians).
    pub limits: Option<(usize, f32, f32)>,
    /// How much longer the pack draws the rod's inner end, inside the
    /// barrel, to reach the game's stroke.
    pub rod_longer: f64,
}

/// Where the drawn rod ends inside the barrel, from its eye (the rod's node
/// has its eye at the origin and runs along +X).
pub fn rod_inner_end(scene: &Scene, cylinder: &str) -> Option<f64> {
    let rod = scene
        .nodes
        .iter()
        .find(|n| n.name.strip_suffix("_rod") == Some(cylinder))?;
    rod.surfaces
        .iter()
        .flat_map(|s| &s.mesh.positions)
        .map(|p| p[0] as f64)
        .reduce(f64::max)
}

/// The cylinder's numbers for the game. One whose ends ride ordinary
/// parts is as modelled.
pub fn for_game(scene: &Scene, m: &CustomMachine, c: &CustomCylinder) -> Option<GameCylinder> {
    let a = scene.nodes.iter().position(|n| n.name == c.from)?;
    let b = scene.nodes.iter().position(|n| n.name == c.to)?;
    let p = |v: [f64; 3]| Vec3::new(v[0] as f32, v[1] as f32, v[2] as f32);
    let (ga, pa) = game_end(scene, a, p(c.from_point));
    let (gb, pb) = game_end(scene, b, p(c.to_point));
    let (closed, stroke) = closed_and_stroke(scene, m, c);
    if (ga, gb) == (a, b) {
        return Some(GameCylinder {
            from: a,
            to: b,
            closed,
            stroke,
            limits: None,
            rod_longer: 0.0,
        });
    }
    // The one hinge between the two bodies the ends now ride. With two (a
    // loader's tilt cylinder runs from the front frame past the arms to the
    // bucket's lever) the game needs both ends beside the same pin: the far
    // end rides the part between, at the same place at rest.
    let d = *drivers(scene, ga, gb).last()?;
    let ((ga, pa), (gb, pb)) = if drivers(scene, ga, gb).len() > 1 {
        let mid = body_of(scene, scene.nodes[d].parent?);
        let w = scene.world_transforms(&rest_pose(scene));
        let carry = |n: usize, q: Vec3| (mid, (w[mid].inverse() * w[n]).transform_point3(q));
        if under(scene, gb, d) {
            (carry(ga, pa), (gb, pb))
        } else {
            ((ga, pa), carry(gb, pb))
        }
    } else {
        ((ga, pa), (gb, pb))
    };
    let Joint::Revolute { min, max, .. } = scene.nodes[d].joint else {
        return None;
    };
    let steps = 180usize;
    let angle = |k: usize| min + (max - min) * k as f32 / steps as f32;
    let mut pose = scene.default_pose();
    let lens: Vec<f64> = (0..=steps)
        .map(|k| {
            pose[d] = angle(k);
            let w = scene.world_transforms(&pose);
            w[ga]
                .transform_point3(pa)
                .distance(w[gb].transform_point3(pb)) as f64
        })
        .collect();
    // From the angle the pack is written at (zero) outward, as far as the
    // rod reaches and the length keeps going the same way (no dead centre).
    let k0 =
        (((0f32.clamp(min, max) - min) / (max - min).max(1e-6)) * steps as f32).round() as usize;
    let k0 = k0.clamp(1, steps - 1);
    let rising = lens[k0 + 1] >= lens[k0 - 1];
    // Without the linkage the cylinder has further to go for the same angle:
    // it may, as far as a rod that just fits the closed barrel reaches. (Real
    // rods run the barrel's length; the model draws only what its own stroke
    // needs.)
    let drawn = rod_inner_end(scene, &c.name).unwrap_or(closed);
    let spare = (closed - 2.0 * c.radius - drawn).max(0.0);
    let reach = (closed + stroke + spare).min((1.9 * closed).max(closed + stroke));
    let inside = |l: f64| l >= closed - 1e-3 && l <= reach + 1e-3;
    let way = |x: f64, y: f64| if rising { y >= x } else { y <= x };
    let (mut lo, mut hi) = (k0, k0);
    while lo > 0 && inside(lens[lo - 1]) && way(lens[lo - 1], lens[lo]) {
        lo -= 1;
    }
    while hi < steps && inside(lens[hi + 1]) && way(lens[hi], lens[hi + 1]) {
        hi += 1;
    }
    let (l0, l1) = (lens[lo].min(lens[hi]), lens[lo].max(lens[hi]));
    Some(GameCylinder {
        from: ga,
        to: gb,
        closed: l0,
        stroke: l1 - l0,
        limits: Some((d, angle(lo), angle(hi))),
        rod_longer: (l1 - closed - stroke).max(0.0),
    })
}

/// Pin to pin fully in, and the stroke, over the hinges' range.
pub fn closed_and_stroke(scene: &Scene, _m: &CustomMachine, c: &CustomCylinder) -> (f64, f64) {
    match sweep(scene, c) {
        Some(s) if !s.is_empty() => {
            let lo = s.iter().map(|x| x.len).fold(f64::MAX, f64::min);
            let hi = s.iter().map(|x| x.len).fold(f64::MIN, f64::max);
            (lo, hi - lo)
        }
        _ => (0.0, 0.0),
    }
}

/// Each cylinder's numbers and what's wrong with them, for check_rules.
pub fn report(scene: &Scene, m: &CustomMachine) -> Vec<(String, Vec<String>)> {
    report_with(scene, m, &Default::default())
}

/// The same, with the game block's bore, rod and lever where it gives
/// them (they win over the model's own).
pub fn report_with(
    scene: &Scene,
    m: &CustomMachine,
    game: &std::collections::BTreeMap<String, crate::spec::Cylinder>,
) -> Vec<(String, Vec<String>)> {
    let mut out = Vec::new();
    for c in &m.cylinders {
        let mut c = c.clone();
        if let Some(g) = game.get(&c.name) {
            c.bore = g.bore.or(c.bore);
            c.rod = g.rod.or(c.rod);
            c.lever = g.lever.clone().or(c.lever);
        }
        let c = &c;
        let mut bad = Vec::new();
        let Some(samples) = sweep(scene, c) else {
            continue;
        };
        let (closed, stroke) = closed_and_stroke(scene, m, c);
        let bore = c.bore.unwrap_or(c.radius * 1.6);
        let rod = c.rod.unwrap_or(bore * 0.55);
        if rod >= bore {
            bad.push(format!(
                "rod {:.0} mm is not thinner than the bore {:.0} mm",
                rod * 1000.0,
                bore * 1000.0
            ));
        }
        if stroke > 1.1 * closed {
            bad.push(format!(
                "a {:.0} mm stroke out of a {:.0} mm closed length is longer than real cylinders go (1.1 x at most)",
                stroke * 1000.0,
                closed * 1000.0
            ));
        }
        // Barrel and rod as drawn: the rod must reach full stroke and stay
        // in the barrel.
        let len_along = |name: &str| {
            scene.nodes.iter().find(|n| n.name == name).map(|n| {
                n.surfaces
                    .iter()
                    .flat_map(|s| &s.mesh.positions)
                    .map(|p| p[0] as f64)
                    .fold(0.0f64, f64::max)
            })
        };
        if let (Some(barrel), Some(rodl)) = (
            len_along(&format!("{}_barrel", c.name)),
            len_along(&format!("{}_rod", c.name)),
        ) {
            let longest = closed + stroke;
            let overlap = barrel + rodl - longest;
            if overlap < c.radius * 1.0 {
                bad.push(format!(
                    "fully out ({:.0} mm pin to pin), only {:.0} mm of the rod is left in the barrel: lengthen the closed length or shorten the stroke",
                    longest * 1000.0,
                    overlap.max(0.0) * 1000.0
                ));
            }
            if rodl + barrel < longest - 1e-3 {
                bad.push("barrel and rod together are shorter than the longest pin distance: the rod would leave its barrel".into());
            }
        }
        // Dead centre: the cylinder lines up with the hinge pin and can't turn it.
        let min_arm = samples.iter().map(|s| s.arm).fold(f64::MAX, f64::min);
        if min_arm < (0.03 * closed).max(0.01) {
            bad.push(format!(
                "passes within {:.0} mm of its hinge's pin (dead centre): it can't turn the part there; move a pin point off the line",
                min_arm * 1000.0
            ));
        }
        if c.lever.is_none() {
            bad.push("no lever (boom, stick, bucket, tip, steer, blade, aux1...)".into());
        }
        out.push((
            format!(
                "{}: bore {:.0} mm, rod {:.0} mm, closed {:.0} mm, stroke {:.0} mm",
                c.name,
                bore * 1000.0,
                rod * 1000.0,
                closed * 1000.0,
                stroke * 1000.0
            ),
            bad,
        ));
    }
    out
}
