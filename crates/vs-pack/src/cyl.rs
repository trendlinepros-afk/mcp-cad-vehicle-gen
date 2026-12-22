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
    ca.iter()
        .take_while(|n| Some(**n) != common)
        .chain(cb.iter().take_while(|n| Some(**n) != common))
        .copied()
        .filter(|&n| matches!(scene.nodes[n].joint, Joint::Revolute { .. }))
        .collect()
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
    let p = |v: [f64; 3]| Vec3::new(v[0] as f32, v[1] as f32, v[2] as f32);
    let mut out = Vec::new();
    for combo in 0..total.max(1) {
        let mut k = combo;
        for &(d, min, max) in ranges.iter().take(2) {
            pose[d] = min + (max - min) * (k % (steps + 1)) as f32 / steps as f32;
            k /= steps + 1;
        }
        let w: Vec<Mat4> = scene.world_transforms(&pose);
        let pa = w[a].transform_point3(p(c.from_point));
        let pb = w[b].transform_point3(p(c.to_point));
        // Arm: the hinge pin's distance from the cylinder's line, in the
        // plane the hinge turns in.
        let arm = ranges
            .first()
            .map(|&(d, ..)| {
                let pin = w[d].transform_point3(Vec3::ZERO);
                let axis = match scene.nodes[d].joint {
                    Joint::Revolute { axis, .. } => w[d.min(scene.nodes.len() - 1)]
                        .transform_vector3(Vec3::from(axis))
                        .normalize_or_zero(),
                    _ => Vec3::Y,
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
    let mut out = Vec::new();
    for c in &m.cylinders {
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
