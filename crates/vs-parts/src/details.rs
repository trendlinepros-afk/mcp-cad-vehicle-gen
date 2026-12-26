//! Reusable detail parts: handrails, steps, mirrors, lights, louvres, panel
//! seams, hydraulic cylinders. Human-scale parts (rails, steps, mirrors)
//! keep real-world sizes whatever the machine class.

use vs_kernel::Kernel;
use vs_scene::{Anchor, Hose, Joint};

use crate::builder::{ball, block, block_at, tube, BuildResult, Ctx, NodeBuilder};

/// Standard handrail: 42 mm tube, posts at every point, top rail at 1.0 m
/// and a knee rail at 0.5 m.
pub fn handrail<K: Kernel>(
    k: &mut K,
    nb: &mut NodeBuilder,
    material: usize,
    points: &[[f64; 3]],
) -> BuildResult<()> {
    const R: f64 = 0.021;
    for p in points {
        // Posts are welded into the deck: they start a little inside it.
        nb.add(
            material,
            tube(k, [p[0], p[1], p[2] - 0.1], [p[0], p[1], p[2] + 1.0], R)?,
        );
        nb.add(material, ball(k, [p[0], p[1], p[2] + 1.0], R * 1.15)?);
    }
    // Rails are welded between the posts: each run ends just inside the
    // posts' walls (never through a post, never welded into one long tube).
    for w in points.windows(2) {
        let d = [w[1][0] - w[0][0], w[1][1] - w[0][1], w[1][2] - w[0][2]];
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if len < 4.0 * R {
            continue;
        }
        let e = 0.5 * R / len;
        for h in [1.0, 0.5] {
            nb.add(
                material,
                tube(
                    k,
                    [
                        w[0][0] + d[0] * e,
                        w[0][1] + d[1] * e,
                        w[0][2] + d[2] * e + h,
                    ],
                    [
                        w[1][0] - d[0] * e,
                        w[1][1] - d[1] * e,
                        w[1][2] - d[2] * e + h,
                    ],
                    R,
                )?,
            );
        }
    }
    Ok(())
}

/// A step plate (anti-slip pattern as raised ribs) centred at `c`.
pub fn step<K: Kernel>(
    k: &mut K,
    nb: &mut NodeBuilder,
    material: usize,
    c: [f64; 3],
    width: f64,
    depth: f64,
) -> BuildResult<()> {
    nb.add(material, block_at(k, c, [depth, width, 0.012], 0.0)?);
    let ribs = (width / 0.06).floor().max(2.0) as usize;
    for i in 0..ribs {
        let y = c[1] - width / 2.0 + width * (i as f64 + 0.5) / ribs as f64;
        nb.add(
            material,
            block_at(k, [c[0], y, c[2] + 0.009], [depth * 0.9, 0.012, 0.006], 0.0)?,
        );
    }
    Ok(())
}

/// Rear-view mirror on a two-piece arm. `mount` is on the machine (a
/// pillar or a handrail post top): a clamp collar sits there, the arm runs
/// out sideways to an elbow, then up to a ball joint at `joint`, from which
/// the housing hangs. The glass faces along -X of the housing turned by
/// `yaw` (toward the operator); the arm never crosses it.
#[allow(clippy::too_many_arguments)]
pub fn mirror<K: Kernel>(
    k: &mut K,
    nb: &mut NodeBuilder,
    arm_material: usize,
    housing_material: usize,
    glass_material: usize,
    mount: [f64; 3],
    joint: [f64; 3],
    yaw: f64,
) -> BuildResult<()> {
    const R: f64 = 0.016;
    // Clamp collar with a bolt boss. Off-centre on the mount by 7 mm so its
    // ends never share a plane with a post top or rail at a round height.
    nb.add(
        arm_material,
        tube(
            k,
            [mount[0], mount[1], mount[2] - 0.057],
            [mount[0], mount[1], mount[2] + 0.043],
            0.032,
        )?,
    );
    let (w, h, d) = (0.24, 0.34, 0.06);
    let centre = [joint[0], joint[1], joint[2] - 0.035 - h / 2.0];
    // The arm rises behind the housing (the side away from the glass), so it
    // never crosses the operator's view of the mirror.
    let (sy, cy) = yaw.sin_cos();
    let back = d / 2.0 + 0.045;
    let riser = [joint[0] + cy * back, joint[1] + sy * back];
    let start = [
        mount[0],
        mount[1] + (riser[1] - mount[1]).signum() * 0.03,
        mount[2] + 0.02,
    ];
    let elbow = [riser[0], riser[1], mount[2] + 0.02];
    let top = [riser[0], riser[1], joint[2]];
    nb.add(arm_material, tube(k, start, elbow, R)?);
    nb.add(arm_material, ball(k, elbow, R * 1.4)?);
    nb.add(arm_material, tube(k, elbow, top, R)?);
    nb.add(arm_material, ball(k, top, R * 1.4)?);
    nb.add(arm_material, tube(k, top, joint, R)?);
    nb.add(arm_material, ball(k, joint, 0.024)?);
    // Stem from the ball into the top of the housing.
    nb.add(
        arm_material,
        tube(
            k,
            joint,
            [centre[0], centre[1], centre[2] + h / 2.0 - 0.005],
            0.012,
        )?,
    );
    // Moulded shell: generous radius, back bowed out like a real housing.
    {
        use crate::smooth::{place, rounded, Soft};
        let rot = glam::Quat::from_rotation_z(yaw as f32)
            * glam::Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let at = glam::Vec3::new(centre[0] as f32, centre[1] as f32, centre[2] as f32);
        // Local z (the crowned face) points along +X of the housing: its back.
        nb.add_mesh(
            housing_material,
            place(
                rounded(
                    [h as f32, w as f32, d as f32],
                    Soft {
                        radius: 0.022,
                        crown: 0.012,
                        bulge: 0.0,
                        step: 0.04,
                    },
                ),
                rot,
                at,
            ),
        );
    }
    // Glass set into the rear face, inside a thin bezel.
    let (s, c) = (sy, cy);
    let off = -d / 2.0 - 0.001;
    nb.add(
        glass_material,
        block_at(
            k,
            [centre[0] + c * off, centre[1] + s * off, centre[2]],
            [0.004, w - 0.04, h - 0.04],
            yaw,
        )?,
    );
    Ok(())
}

/// LED work light aimed along `yaw`: a moulded housing with cooling fins on
/// the back, a recessed lens behind a bezel, held by a U bracket on a stem
/// that ends in a mounting plate at `mount` (a point on the machine's
/// surface), so it never floats.
#[allow(clippy::too_many_arguments)]
pub fn work_light<K: Kernel>(
    _k: &mut K,
    nb: &mut NodeBuilder,
    housing_material: usize,
    lens_material: usize,
    c: [f64; 3],
    yaw: f64,
    size: f64,
    mount: [f64; 3],
) -> BuildResult<()> {
    use crate::smooth::{place, rounded, sweep, Soft};
    use glam::{Quat, Vec3};
    let s = size as f32;
    let rot = Quat::from_rotation_z(yaw as f32);
    let at = Vec3::new(c[0] as f32, c[1] as f32, c[2] as f32);
    let p = |x: f32, y: f32, z: f32| at + rot * Vec3::new(x, y, z);
    let (d, w, h) = (s * 0.45, s, s * 0.72);
    nb.add_mesh(
        housing_material,
        place(rounded([d, w, h], Soft::round(s * 0.11)), rot, at),
    );
    // Fins on the back.
    for i in 0..6 {
        let z = -h * 0.36 + h * 0.72 * i as f32 / 5.0;
        nb.add_mesh(
            housing_material,
            place(
                rounded([s * 0.12, w * 0.86, s * 0.035], Soft::round(s * 0.012)),
                rot,
                p(-d * 0.5 - s * 0.04, 0.0, z),
            ),
        );
    }
    // Bezel ring and lens.
    nb.add_mesh(
        housing_material,
        place(
            rounded([s * 0.04, w * 0.96, h * 0.92], Soft::round(s * 0.09)),
            rot,
            p(d * 0.5, 0.0, 0.0),
        ),
    );
    nb.add_mesh(
        lens_material,
        place(
            rounded([s * 0.02, w * 0.84, h * 0.76], Soft::round(s * 0.07)),
            rot,
            p(d * 0.5 + s * 0.012, 0.0, 0.0),
        ),
    );
    // U bracket round the housing's underside, then a stem to the mount.
    let yoke = -h * 0.5 - s * 0.08;
    for y in [-w * 0.5 - s * 0.03, w * 0.5 + s * 0.03] {
        nb.add_mesh(
            housing_material,
            sweep(
                &[p(0.0, y, 0.0), p(0.0, y, yoke), p(0.0, 0.0, yoke)],
                false,
                s * 0.03,
                10,
            ),
        );
    }
    let m = Vec3::new(mount[0] as f32, mount[1] as f32, mount[2] as f32);
    let foot = p(0.0, 0.0, yoke);
    nb.add_mesh(housing_material, sweep(&[foot, m], false, s * 0.04, 12));
    nb.add_mesh(
        housing_material,
        place(
            rounded([s * 0.36, s * 0.36, s * 0.36], Soft::round(s * 0.06)),
            rot,
            m,
        ),
    );
    Ok(())
}

/// Grille of `count` parallel bars along X over an area (x0..x1, y0..y1) at height z.
#[allow(clippy::too_many_arguments)]
pub fn louvres<K: Kernel>(
    k: &mut K,
    nb: &mut NodeBuilder,
    frame_material: usize,
    slot_material: usize,
    x: [f64; 2],
    y: [f64; 2],
    z: f64,
    count: usize,
) -> BuildResult<()> {
    // Dark recess, then bars across it.
    nb.add(
        slot_material,
        block(k, [x[0], y[0], z], [x[1] - x[0], y[1] - y[0], 0.01])?,
    );
    // Bars stand in the recess, inset from its ends and 2 mm off its floor:
    // no face shares a plane with the recess (that would flicker).
    let pitch = (y[1] - y[0]) / count as f64;
    for i in 0..count {
        let yc = y[0] + pitch * (i as f64 + 0.5);
        nb.add(
            frame_material,
            block(
                k,
                [x[0] + 0.003, yc - pitch * 0.18, z + 0.002],
                [x[1] - x[0] - 0.006, pitch * 0.36, 0.028],
            )?,
        );
    }
    Ok(())
}

/// Vertical louvres on a side face at y (facing ±Y), spanning x and z.
#[allow(clippy::too_many_arguments)]
pub fn side_louvres<K: Kernel>(
    k: &mut K,
    nb: &mut NodeBuilder,
    frame_material: usize,
    slot_material: usize,
    x: [f64; 2],
    z: [f64; 2],
    y: f64,
    outward: f64,
    count: usize,
) -> BuildResult<()> {
    let t = 0.01;
    nb.add(
        slot_material,
        block(
            k,
            [x[0], y + if outward > 0.0 { 0.0 } else { -t }, z[0]],
            [x[1] - x[0], t, z[1] - z[0]],
        )?,
    );
    let pitch = (z[1] - z[0]) / count as f64;
    for i in 0..count {
        let zc = z[0] + pitch * (i as f64 + 0.5);
        // 2 mm off the recess's back face and inset from its ends.
        let y0 = if outward > 0.0 { y + 0.002 } else { y - 0.027 };
        nb.add(
            frame_material,
            block(
                k,
                [x[0] + 0.003, y0, zc - pitch * 0.2],
                [x[1] - x[0] - 0.006, 0.025, pitch * 0.4],
            )?,
        );
    }
    Ok(())
}

/// A dark panel seam (door gap) on a side face at y: a thin strip from
/// (x, z0) to (x, z1), standing proud by 2 mm.
pub fn seam_vertical<K: Kernel>(
    k: &mut K,
    nb: &mut NodeBuilder,
    material: usize,
    x: f64,
    y: f64,
    outward: f64,
    z: [f64; 2],
) -> BuildResult<()> {
    let y0 = if outward > 0.0 { y } else { y - 0.003 };
    nb.add(
        material,
        block(k, [x - 0.004, y0, z[0]], [0.008, 0.003, z[1] - z[0]])?,
    );
    Ok(())
}

pub fn seam_horizontal<K: Kernel>(
    k: &mut K,
    nb: &mut NodeBuilder,
    material: usize,
    z: f64,
    y: f64,
    outward: f64,
    x: [f64; 2],
) -> BuildResult<()> {
    let y0 = if outward > 0.0 { y } else { y - 0.003 };
    nb.add(
        material,
        block(k, [x[0], y0, z - 0.004], [x[1] - x[0], 0.003, 0.008])?,
    );
    Ok(())
}

/// Door handle: a short bar on standoffs on a side face.
pub fn handle<K: Kernel>(
    k: &mut K,
    nb: &mut NodeBuilder,
    material: usize,
    x: f64,
    y: f64,
    outward: f64,
    z: f64,
) -> BuildResult<()> {
    let yo = y + outward * 0.03;
    nb.add(
        material,
        tube(k, [x - 0.08, yo, z], [x + 0.08, yo, z], 0.01)?,
    );
    for dx in [-0.07, 0.07] {
        nb.add(material, tube(k, [x + dx, y, z], [x + dx, yo, z], 0.008)?);
    }
    Ok(())
}

/// A hydraulic cylinder between two bodies.
pub struct CylinderSpec<'a> {
    pub name: &'a str,
    /// Barrel (base) end: node and pin in that node's frame.
    pub a: (usize, [f64; 3]),
    /// Rod end: node and pin.
    pub b: (usize, [f64; 3]),
    /// Joints that change this cylinder's length (sampled over their range).
    pub drivers: Vec<usize>,
    /// Barrel outer radius; rod radius is ~60 % of it.
    pub radius: f64,
    /// Mounted by pins on the barrel's sides instead of a base eye: how far
    /// along the barrel from its closed end, 0-1.
    pub trunnion: Option<f64>,
    pub barrel_material: usize,
    pub rod_material: usize,
    pub fitting_material: usize,
}

pub struct CylinderNodes {
    pub barrel: usize,
    pub rod: usize,
    /// Hose ports on the barrel (node, point, outward direction): base end, head end.
    pub ports: [Anchor; 2],
    pub stroke: (f64, f64),
}

/// Pin distance range over the drivers' joint ranges.
pub fn stroke_range<K: Kernel>(ctx: &Ctx<K>, spec: &CylinderSpec<'_>) -> (f64, f64) {
    let scene = ctx.scene_so_far();
    let mut pose = scene.default_pose();
    let ranges: Vec<(usize, f32, f32)> = spec
        .drivers
        .iter()
        .filter_map(|&d| match scene.nodes[d].joint {
            Joint::Revolute { min, max, .. } => Some((d, min, max)),
            _ => None,
        })
        .collect();
    let steps = 16;
    let total = (steps + 1usize).pow(ranges.len() as u32);
    let (mut lo, mut hi) = (f64::MAX, 0.0f64);
    for combo in 0..total {
        let mut c = combo;
        for &(d, min, max) in &ranges {
            pose[d] = min + (max - min) * (c % (steps + 1)) as f32 / steps as f32;
            c /= steps + 1;
        }
        let w = scene.world_transforms(&pose);
        let pa = w[spec.a.0].transform_point3(spec.a.1.map(|v| v as f32).into());
        let pb = w[spec.b.0].transform_point3(spec.b.1.map(|v| v as f32).into());
        let d = pa.distance(pb) as f64;
        lo = lo.min(d);
        hi = hi.max(d);
    }
    (lo, hi)
}

/// How the barrel and the rod turn to stay on both pins. In the plain case
/// (level pins, both ends in one side plane) about their parent's Y;
/// otherwise freely, the pins along the axis of the hinge being worked and
/// the ports on the side away from it.
fn aims<K: Kernel>(ctx: &Ctx<K>, spec: &CylinderSpec<'_>) -> [Joint; 2] {
    use glam::Vec3;
    let to_f32 = |v: [f64; 3]| v.map(|x| x as f32);
    let scene = ctx.scene_so_far();
    let w = scene.world_transforms(&scene.default_pose());
    let pa = w[spec.a.0].transform_point3(to_f32(spec.a.1).into());
    let pb = w[spec.b.0].transform_point3(to_f32(spec.b.1).into());
    let hinge = spec
        .drivers
        .iter()
        .find_map(|&d| match scene.nodes[d].joint {
            Joint::Revolute { axis, .. } => Some((
                w[d].transform_vector3(Vec3::from(axis)),
                w[d].w_axis.truncate(),
            )),
            _ => None,
        });
    let (axis, at) = hinge.unwrap_or((Vec3::Y, pa));
    let turned = |n: usize| w[n].transform_vector3(Vec3::Y).dot(Vec3::Y) < 0.9999;
    if axis.y.abs() > 0.999
        && (pb - pa).dot(axis).abs() < 1e-4
        && !turned(spec.a.0)
        && !turned(spec.b.0)
    {
        return [
            Joint::AimY {
                target: spec.b.0,
                point: to_f32(spec.b.1),
            },
            Joint::AimY {
                target: spec.a.0,
                point: to_f32(spec.a.1),
            },
        ];
    }
    let mut pin = if axis.y < -0.999 { -axis } else { axis };
    if axis.y.abs() < 0.999 {
        // (+Z of the barrel, where the ports are, is X x pin.)
        let away = 0.5 * (pa + pb) - at;
        if (pb - pa).cross(pin).dot(away) < 0.0 {
            pin = -pin;
        }
    }
    let local = |n: usize, v: Vec3| {
        w[n].inverse()
            .transform_vector3(v)
            .normalize_or(Vec3::Y)
            .to_array()
    };
    [
        Joint::Aim {
            target: spec.b.0,
            point: to_f32(spec.b.1),
            pin: local(spec.a.0, pin),
        },
        Joint::Aim {
            target: spec.a.0,
            point: to_f32(spec.a.1),
            pin: local(spec.b.0, pin),
        },
    ]
}

/// Build barrel and rod nodes that aim at each other's pins.
pub fn hydraulic_cylinder<K: Kernel>(
    ctx: &mut Ctx<K>,
    spec: CylinderSpec<'_>,
) -> BuildResult<CylinderNodes> {
    let (d_min, d_max) = stroke_range(ctx, &spec);
    let [barrel_joint, rod_joint] = aims(ctx, &spec);
    let r = spec.radius;
    let rr = r * 0.6;
    // Barrel reaches almost to the rod eye when fully retracted; the rod
    // covers the rest of the longest stroke plus its overlap inside.
    let ahead = (d_min - rr * 2.2).max(r * 4.0);
    // (A trunnion mount leaves part of the barrel behind the pins.)
    let back = spec
        .trunnion
        .map_or(0.0, |t| ahead * t / (1.0 - t).max(0.2));
    let barrel_len = ahead + back;
    let shift = -back;
    // Fully retracted, the rod's inner end stays inside the barrel (never
    // out through the base cap).
    let rod_len = (d_max - ahead + r * 1.5)
        .clamp(r * 3.0, barrel_len.max(r * 3.0))
        .min(d_min + back - r * 1.6);
    if d_max - rod_len > ahead - 0.4 * r {
        let longest = ahead + (d_min + back - r * 1.6).min(barrel_len) - 0.4 * r;
        return Err(crate::BuildError::Param(format!(
            "cylinder `{}`: its pins are {d_min:.2} m apart at one end of the travel and {d_max:.2} m at the other, but a cylinder that closes to {d_min:.2} m only opens to about {longest:.2} m (the rod would leave the barrel). Move the pins (a base pin further back closes longer), take some travel off the hinge, or {}",
            spec.name,
            match spec.trunnion {
                Some(t) if t < 0.6 => "put the trunnion further along the barrel (0.6)",
                Some(_) => "use a shorter radius",
                None => "hold the barrel at mid-length: \"trunnion\": 0.5 (as a dozer's lift cylinders are)",
            }
        )));
    }
    let to_f32 = |v: [f64; 3]| v.map(|x| x as f32);
    let k = &mut *ctx.k;

    let mut barrel = NodeBuilder::new(
        &format!("{}_barrel", spec.name),
        Some(spec.a.0),
        spec.a.1,
        barrel_joint,
    );
    let bm = spec.barrel_material;
    // Base eye (boss across the pin), base cap, tube, head gland: turned
    // meshes, so they are round at any size.
    let (body, base_pin) = crate::pieces_arm::cylinder_barrel(
        r as f32,
        barrel_len as f32,
        spec.trunnion.map(|_| back as f32),
    );
    barrel.add_mesh(bm, body);
    barrel.add_mesh(spec.fitting_material, base_pin);
    // Ports on top (+Z). The head-end port is piped back along the barrel
    // in a rigid tube, so both hoses connect at the base end like on the
    // real machine.
    let (x_base, x_head) = (shift + r * 2.2, ahead - r * 2.0);
    let x_return = x_base + r * 1.3;
    let top = r * 1.45;
    for x in [x_base, x_head] {
        barrel.add(
            bm,
            block_at(k, [x, 0.0, r * 1.05], [r * 0.9, r * 0.8, r * 0.6], 0.0)?,
        );
    }
    let fm = spec.fitting_material;
    barrel.add(
        fm,
        tube(k, [x_base, 0.0, r * 1.2], [x_base, 0.0, top], r * 0.22)?,
    );
    let pipe_r = r * 0.16;
    let z_pipe = r * 1.3;
    barrel.add(
        fm,
        tube(k, [x_head, 0.0, r * 1.2], [x_head, 0.0, z_pipe], pipe_r)?,
    );
    barrel.add(fm, ball(k, [x_head, 0.0, z_pipe], pipe_r)?);
    barrel.add(
        fm,
        tube(k, [x_head, 0.0, z_pipe], [x_return, 0.0, z_pipe], pipe_r)?,
    );
    barrel.add(fm, ball(k, [x_return, 0.0, z_pipe], pipe_r)?);
    barrel.add(
        fm,
        tube(k, [x_return, 0.0, z_pipe], [x_return, 0.0, top], pipe_r)?,
    );
    // Clamps holding the return pipe.
    let clamps = ((x_head - x_return) / (r * 6.0)).floor() as usize;
    for i in 1..=clamps {
        let x = x_return + (x_head - x_return) * i as f64 / (clamps + 1) as f64;
        if back > 0.0 && x.abs() < 1.5 * r {
            continue; // (the trunnion collar is there)
        }
        barrel.add(
            bm,
            block_at(k, [x, 0.0, r * 1.15], [r * 0.3, r * 0.45, r * 0.35], 0.0)?,
        );
    }
    // Gland nose and wiper seal, a fitting on the base port, a grease
    // nipple on the base eye.
    let (paint, fit) = crate::generators::cylinder_barrel_extras(
        r as f32,
        rr as f32,
        barrel_len as f32,
        (x_base - shift) as f32,
        top as f32,
        spec.trunnion.is_none(),
    );
    let slid = |m| crate::generators::at(m, glam::Vec3::new(shift as f32, 0.0, 0.0));
    barrel.add_mesh(bm, slid(paint));
    barrel.add_mesh(fm, slid(fit));
    let port = |x: f64| [x, 0.0, top];

    let mut rod = NodeBuilder::new(
        &format!("{}_rod", spec.name),
        Some(spec.b.0),
        spec.b.1,
        rod_joint,
    );
    let (eye, rod_pin, shaft) = crate::pieces_arm::cylinder_rod(rr as f32, rod_len as f32);
    rod.add_mesh(bm, eye);
    rod.add_mesh(spec.fitting_material, rod_pin);
    rod.add_mesh(spec.rod_material, shaft);
    let (neck, nipple) = crate::generators::cylinder_rod_extras(rr as f32);
    rod.add_mesh(bm, neck);
    rod.add_mesh(spec.fitting_material, nipple);

    let barrel = ctx.push(barrel)?;
    let rod = ctx.push(rod)?;
    let anchor = |x: f64| Anchor {
        node: barrel,
        point: to_f32(port(x)),
        dir: [0.0, 0.0, 1.0],
    };
    // Each end's eye and cap sit in their mounting lugs on the pin.
    let (a_name, b_name) = (
        ctx.nodes[spec.a.0].name.clone(),
        ctx.nodes[spec.b.0].name.clone(),
    );
    ctx.contact(
        &format!("{}_barrel", spec.name),
        &a_name,
        vs_scene::rules::ContactKind::Pin {
            point: [0.0; 3],
            radius: (r * 2.4) as f32,
        },
    );
    ctx.contact(
        &format!("{}_rod", spec.name),
        &b_name,
        vs_scene::rules::ContactKind::Pin {
            point: [0.0; 3],
            radius: (rr * 2.4) as f32,
        },
    );
    // The rod slides in the barrel: their overlap is real.
    ctx.contact(
        &format!("{}_barrel", spec.name),
        &format!("{}_rod", spec.name),
        vs_scene::rules::ContactKind::Slides,
    );
    Ok(CylinderNodes {
        barrel,
        rod,
        ports: [anchor(x_base), anchor(x_return)],
        stroke: (d_min, d_max),
    })
}

/// Add a hose between two anchors.
pub fn hose(ctx: &mut Vec<Hose>, name: String, a: Anchor, b: Anchor, radius: f32, material: usize) {
    ctx.push(Hose {
        name,
        a,
        b,
        radius,
        material,
        length: 0.0,
    });
}
