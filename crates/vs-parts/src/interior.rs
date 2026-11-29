//! Operator's cab interior: suspension seat with puffy, piped and stitched
//! upholstery, moulded armrest consoles with two-axis joysticks in rubber
//! bellows, travel levers with pedals, safety lock lever, display monitor,
//! floor mat and trim.
//!
//! Human-sized (not scaled with the machine). Soft and moulded parts are
//! generated as smooth meshes (`smooth`), so nothing reads as a box.
//! Joysticks, levers and the safety lever are real joints.

use glam::{Quat, Vec3};
use vs_kernel::Kernel;
use vs_scene::rules::ContactKind;
use vs_scene::Joint;

use crate::builder::{BuildResult, Ctx, NodeBuilder};
use crate::smooth::{bellows, lathe, place, rounded, rounded_rect, sweep, Soft};

/// The cab's inside box, in the parent node's frame: `x` forward, `y`
/// left; `z0` is the top of the floor.
#[derive(Debug, Clone, Copy)]
pub struct CabFrame {
    pub x0: f64,
    pub y0: f64,
    pub z0: f64,
    pub length: f64,
    pub width: f64,
    pub height: f64,
}

/// Material slots used inside the cab.
#[derive(Debug, Clone, Copy)]
pub struct InteriorMaterials {
    pub seat: usize,
    pub plastic: usize,
    pub floor: usize,
    pub screen: usize,
    pub metal: usize,
    pub rubber: usize,
    pub chrome: usize,
}

fn v(p: [f64; 3]) -> Vec3 {
    Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32)
}

/// A soft or moulded block of `size` centred at `at`, turned by `rot`.
fn soft(nb: &mut NodeBuilder, mat: usize, size: [f32; 3], s: Soft, rot: Quat, at: Vec3) {
    nb.add_mesh(mat, place(rounded(size, s), rot, at));
}

/// An upholstered cushion: crowned, bulging, with piping round its face.
/// `size` is (length, width, thickness); the crowned face is local +Z.
fn cushion(
    nb: &mut NodeBuilder,
    m: &InteriorMaterials,
    size: [f32; 3],
    crown: f32,
    rot: Quat,
    at: Vec3,
) {
    let r = (size[2] * 0.42).min(0.04);
    soft(
        nb,
        m.seat,
        size,
        Soft::cushion(r, crown, size[2] * 0.08),
        rot,
        at,
    );
    // Piping welt just inside the rounded edge of the face.
    let ring = rounded_rect(
        size[0] * 0.5 - r * 0.45,
        size[1] * 0.5 - r * 0.45,
        r * 0.9,
        size[2] * 0.5 - r * 0.32,
        6,
    );
    nb.add_mesh(m.seat, place(sweep(&ring, true, 0.0045, 8), rot, at));
}

/// Joystick parts in the stick's own frame (pivot at the origin, +Z up).
fn joystick(nb: &mut NodeBuilder, m: &InteriorMaterials, side: f32) {
    // Rubber bellows boot, clear of the bezel at full tilt.
    nb.add_mesh(
        m.rubber,
        place(
            bellows(0.034, 0.0135, 0.102, 6, 0.0035),
            Quat::IDENTITY,
            Vec3::new(0.0, 0.0, -0.001),
        ),
    );
    let shaft = lathe(&[(0.0, 0.0), (0.008, 0.0), (0.008, 0.06), (0.0, 0.06)], 16);
    nb.add_mesh(
        m.metal,
        place(shaft, Quat::IDENTITY, Vec3::new(0.0, 0.0, 0.05)),
    );
    // Ergonomic grip: swells under the palm, leaned forward.
    let grip = lathe(
        &[
            (0.0, 0.0),
            (0.014, 0.0),
            (0.016, 0.012),
            (0.021, 0.04),
            (0.025, 0.07),
            (0.024, 0.095),
            (0.019, 0.112),
            (0.01, 0.12),
            (0.0, 0.122),
        ],
        28,
    );
    let lean = Quat::from_rotation_y(0.17);
    nb.add_mesh(m.plastic, place(grip, lean, Vec3::new(0.0, 0.0, 0.1)));
    // One push button set flush into the crown of the grip (rubber, not
    // metal), and a trigger on the front.
    let top = lean * Vec3::new(0.0, 0.0, 0.1185) + Vec3::new(0.0, 0.0, 0.1);
    let button = lathe(
        &[
            (0.0, -0.002),
            (0.0062, -0.002),
            (0.0062, 0.0015),
            (0.0045, 0.0028),
            (0.0, 0.0031),
        ],
        20,
    );
    nb.add_mesh(m.rubber, place(button, lean, top));
    let _ = side;
    let trig = rounded([0.014, 0.018, 0.03], Soft::round(0.006));
    nb.add_mesh(m.rubber, place(trig, lean, Vec3::new(0.03, 0.0, 0.165)));
}

/// Add the interior under `parent` (the node the cab belongs to).
pub fn operator_cab<K: Kernel>(
    ctx: &mut Ctx<K>,
    parent: usize,
    f: &CabFrame,
    m: &InteriorMaterials,
) -> BuildResult<()> {
    let (x0, y0, z0, l, w, h) = (f.x0, f.y0, f.z0, f.length, f.width, f.height);
    let sx = x0 + l * 0.42;
    let sy = y0 + w * 0.5;
    let id = Quat::IDENTITY;
    let mut nb = NodeBuilder::new("cab_interior", Some(parent), [0.0, 0.0, 0.0], Joint::Fixed);

    // ---- Floor mat and trim ------------------------------------------------
    let mat_len = l - 0.16;
    soft(
        &mut nb,
        m.floor,
        [mat_len as f32, (w - 0.1) as f32, 0.014],
        Soft::round(0.006),
        id,
        v([x0 + 0.06 + mat_len / 2.0, sy, z0 + 0.007]),
    );
    soft(
        &mut nb,
        m.plastic,
        [0.025, (w - 0.06) as f32, 0.95],
        Soft::round(0.01),
        id,
        v([x0 + 0.045, sy, z0 + 0.475]),
    );
    for vy in [sy - 0.22, sy + 0.22] {
        soft(
            &mut nb,
            m.rubber,
            [0.012, 0.17, 0.08],
            Soft::round(0.005),
            id,
            v([x0 + 0.06, vy, z0 + 0.82]),
        );
        for i in 0..4 {
            soft(
                &mut nb,
                m.plastic,
                [0.012, 0.155, 0.007],
                Soft::round(0.003),
                id,
                v([x0 + 0.066, vy, z0 + 0.795 + i as f64 * 0.017]),
            );
        }
    }
    soft(
        &mut nb,
        m.plastic,
        [(l * 0.7) as f32, (w - 0.12) as f32, 0.016],
        Soft::round(0.007),
        id,
        v([x0 + 0.06 + l * 0.35, sy, z0 + h - 0.024]),
    );

    // ---- Seat ------------------------------------------------------------------
    // Suspension: base plate, bellows, slide rails, seat pan shell.
    soft(
        &mut nb,
        m.metal,
        [0.4, 0.36, 0.04],
        Soft::round(0.01),
        id,
        v([sx, sy, z0 + 0.03]),
    );
    nb.add_mesh(
        m.rubber,
        place(
            bellows(0.155, 0.15, 0.17, 5, 0.012),
            id,
            v([sx, sy, z0 + 0.05]),
        ),
    );
    for dy in [-0.15, 0.15] {
        soft(
            &mut nb,
            m.metal,
            [0.46, 0.03, 0.025],
            Soft::round(0.006),
            id,
            v([sx, sy + dy, z0 + 0.235]),
        );
    }
    soft(
        &mut nb,
        m.plastic,
        [0.5, 0.5, 0.07],
        Soft::round(0.03),
        id,
        v([sx + 0.01, sy, z0 + 0.28]),
    );
    // Cushion: crowned centre between raised, inward-leaning bolsters.
    let ct = (z0 + 0.315) as f32;
    let (sxf, syf) = (sx as f32, sy as f32);
    cushion(
        &mut nb,
        m,
        [0.42, 0.29, 0.085],
        0.014,
        id,
        Vec3::new(sxf + 0.02, syf, ct + 0.045),
    );
    for side in [-1.0f32, 1.0] {
        let tilt = Quat::from_rotation_x(side * 0.18);
        cushion(
            &mut nb,
            m,
            // Ends inside the backrest's bolsters (never out behind them).
            [0.36, 0.1, 0.12],
            0.01,
            tilt,
            Vec3::new(sxf + 0.06, syf + side * 0.19, ct + 0.06),
        );
    }
    // Backrest, leaned back 14 degrees: shell, centre panel, bolsters, lumbar.
    let lean = 0.24f32;
    let back = Quat::from_rotation_y(-lean) * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    let up = Vec3::new(-lean.sin(), 0.0, lean.cos());
    let fwd = Vec3::new(lean.cos(), 0.0, lean.sin());
    let bc = Vec3::new(sxf - 0.2, syf, ct + 0.36);
    nb.add_mesh(
        m.plastic,
        place(
            rounded([0.62, 0.5, 0.05], Soft::round(0.022)),
            back,
            bc - fwd * 0.06,
        ),
    );
    cushion(&mut nb, m, [0.56, 0.3, 0.08], 0.016, back, bc);
    for side in [-1.0f32, 1.0] {
        let turn = Quat::from_axis_angle(up, -side * 0.22);
        cushion(
            &mut nb,
            m,
            [0.58, 0.1, 0.1],
            0.01,
            turn * back,
            bc + Vec3::new(0.0, side * 0.19, 0.0) + fwd * 0.015,
        );
    }
    cushion(
        &mut nb,
        m,
        [0.1, 0.28, 0.05],
        0.008,
        back,
        bc - up * 0.17 + fwd * 0.04,
    );
    // Headrest on two chrome posts.
    let hc = bc + up * 0.38;
    for dy in [-0.07f32, 0.07] {
        let side = Vec3::new(0.0, dy, 0.0);
        let post = [
            bc + up * 0.27 + side - fwd * 0.01,
            hc - up * 0.05 + side - fwd * 0.01,
        ];
        nb.add_mesh(m.chrome, sweep(&post, false, 0.007, 12));
    }
    cushion(&mut nb, m, [0.17, 0.27, 0.08], 0.012, back, hc);

    // ---- Armrest consoles -----------------------------------------------------
    let console_top = z0 + 0.62;
    let mut pivots = Vec::new();
    for side in [-1.0f64, 1.0] {
        let cy = sy + side * 0.37;
        // Moulded console: lower body plus a raised, sloped front pod.
        soft(
            &mut nb,
            m.plastic,
            [0.62, 0.16, 0.3],
            Soft::round(0.035),
            id,
            v([sx + 0.05, cy, z0 + 0.465]),
        );
        // Pedestal down to the floor (consoles bolt to the floor plate).
        soft(
            &mut nb,
            m.plastic,
            [0.28, 0.1, 0.33],
            Soft::round(0.02),
            id,
            // Standing on the mat, seated a few mm into it.
            v([sx + 0.05, cy, z0 + 0.175]),
        );
        let pod = Quat::from_rotation_y(0.12);
        soft(
            &mut nb,
            m.plastic,
            [0.2, 0.15, 0.06],
            Soft::round(0.022),
            pod,
            v([sx + 0.25, cy, console_top - 0.012]),
        );
        // Padded armrest.
        cushion(
            &mut nb,
            m,
            [0.3, 0.115, 0.06],
            0.008,
            id,
            v([sx - 0.07, cy, z0 + 0.615 + 0.026]),
        );
        // Joystick bezel and switches.
        let px = sx + 0.24;
        let bezel = lathe(
            &[
                (0.0, 0.0),
                (0.046, 0.0),
                (0.046, 0.008),
                (0.04, 0.012),
                (0.0, 0.012),
            ],
            32,
        );
        nb.add_mesh(m.rubber, place(bezel, id, v([px, cy, console_top + 0.012])));
        for i in 0..3 {
            let cap = lathe(
                &[
                    (0.0, 0.0),
                    (0.008, 0.0),
                    (0.008, 0.006),
                    (0.006, 0.009),
                    (0.0, 0.0095),
                ],
                14,
            );
            nb.add_mesh(
                m.metal,
                place(
                    cap,
                    id,
                    v([sx + 0.12 + i as f64 * 0.03, cy - side * 0.045, z0 + 0.614]),
                ),
            );
        }
        pivots.push((side, [px, cy, console_top + 0.024]));
    }

    // ---- Monitor on the front right pillar ---------------------------------------
    let mon = v([x0 + l - 0.14, y0 + 0.16, z0 + 1.0]);
    let dir = (mon.y - syf).atan2(mon.x - sxf);
    let turn = Quat::from_rotation_z(dir);
    let arm = [
        // Stalk up from the front of the right-hand console.
        v([sx + 0.05 + 0.29, sy - 0.37, z0 + 0.6]),
        mon - Vec3::new(0.0, 0.0, 0.06),
    ];
    nb.add_mesh(m.metal, sweep(&arm, false, 0.012, 12));
    let knuckle = lathe(
        &[
            (0.0, -0.02),
            (0.016, -0.014),
            (0.02, 0.0),
            (0.016, 0.014),
            (0.0, 0.02),
        ],
        16,
    );
    nb.add_mesh(m.metal, place(knuckle, id, mon - Vec3::new(0.0, 0.0, 0.06)));
    soft(
        &mut nb,
        m.plastic,
        [0.04, 0.245, 0.175],
        Soft::round(0.012),
        turn,
        mon,
    );
    let facing = turn * Vec3::new(-1.0, 0.0, 0.0);
    soft(
        &mut nb,
        m.screen,
        [0.004, 0.212, 0.142],
        Soft::round(0.0015),
        turn,
        mon + facing * 0.0195,
    );
    soft(
        &mut nb,
        m.plastic,
        [0.024, 0.2, 0.032],
        Soft::round(0.008),
        turn,
        mon + facing * 0.004 - Vec3::new(0.0, 0.0, 0.105),
    );
    // Floor brackets carrying the travel levers' pivots.
    for side in [1.0f64, -1.0] {
        soft(
            &mut nb,
            m.metal,
            [0.09, 0.07, 0.15],
            Soft::round(0.01),
            id,
            v([x0 + l - 0.3, sy + side * 0.1, z0 + 0.085]),
        );
    }
    ctx.push(nb)?;
    // Real-life overlaps: joystick gimbals and lever pivots sit in their
    // mounts.
    for n in ["joystick_left_side", "joystick_right_side"] {
        ctx.contact(
            n,
            "cab_interior",
            ContactKind::Pin {
                point: [0.0, 0.0, 0.0],
                radius: 0.07,
            },
        );
    }
    for n in ["travel_lever_left", "travel_lever_right"] {
        ctx.contact(
            n,
            "cab_interior",
            ContactKind::Pin {
                point: [0.0, 0.0, 0.0],
                radius: 0.09,
            },
        );
    }

    // ---- Moving controls ------------------------------------------------------------
    for (side, pivot) in pivots {
        let name = if side > 0.0 { "left" } else { "right" };
        let fwd = NodeBuilder::new(
            &format!("joystick_{name}"),
            Some(parent),
            pivot,
            Joint::Revolute {
                axis: [0.0, 1.0, 0.0],
                min: -0.35,
                max: 0.35,
                default: 0.0,
            },
        );
        let fwd_i = ctx.push(fwd)?;
        let mut stick = NodeBuilder::new(
            &format!("joystick_{name}_side"),
            Some(fwd_i),
            [0.0, 0.0, 0.0],
            Joint::Revolute {
                axis: [1.0, 0.0, 0.0],
                min: -0.35,
                max: 0.35,
                default: 0.0,
            },
        );
        joystick(&mut stick, m, side as f32);
        ctx.push(stick)?;
    }
    // Travel levers with their pedals.
    for (side, name) in [(1.0f64, "left"), (-1.0, "right")] {
        let px = x0 + l - 0.3;
        let py = sy + side * 0.1;
        let mut lever = NodeBuilder::new(
            &format!("travel_lever_{name}"),
            Some(parent),
            [px, py, z0 + 0.12],
            // Travel stops before the pedal reaches the floor.
            Joint::Revolute {
                axis: [0.0, 1.0, 0.0],
                min: -0.18,
                max: 0.18,
                default: 0.0,
            },
        );
        let rod_top = Vec3::new(-0.06, 0.0, 0.58);
        lever.add_mesh(m.metal, sweep(&[Vec3::ZERO, rod_top], false, 0.011, 14));
        let grip = lathe(
            &[
                (0.0, 0.0),
                (0.014, 0.0),
                (0.018, 0.02),
                (0.018, 0.11),
                (0.014, 0.135),
                (0.0, 0.142),
            ],
            24,
        );
        let tilt = Quat::from_rotation_y(-(0.06f32).atan2(0.58));
        lever.add_mesh(
            m.rubber,
            place(grip, tilt, rod_top - Vec3::new(-0.003, 0.0, 0.03)),
        );
        // Pedal on the lever's hinge: a moulded pad with ribs.
        soft(
            &mut lever,
            m.metal,
            [0.09, 0.03, 0.03],
            Soft::round(0.008),
            id,
            Vec3::new(0.035, 0.0, 0.0),
        );
        let pad = Quat::from_rotation_y(0.6);
        soft(
            &mut lever,
            m.rubber,
            [0.2, 0.09, 0.016],
            Soft::round(0.006),
            pad,
            // Resting on the hinge block.
            Vec3::new(0.1, 0.0, -0.01),
        );
        for i in 0..5 {
            let t = -0.08 + i as f32 * 0.04;
            let at = Vec3::new(0.1 + t * 0.6f32.cos(), 0.0, 0.0 - t * 0.6f32.sin());
            soft(
                &mut lever,
                m.rubber,
                [0.008, 0.08, 0.008],
                Soft::round(0.0035),
                pad,
                at,
            );
        }
        ctx.push(lever)?;
    }
    // Safety lock lever on the front of the left console (door side).
    let mut lock = NodeBuilder::new(
        "safety_lever",
        Some(parent),
        // On the console's front face, inboard of the cab wall.
        [sx + 0.05 + 0.31 + 0.022, sy + 0.37 + 0.03, z0 + 0.42],
        Joint::Revolute {
            axis: [0.0, 1.0, 0.0],
            min: 0.0,
            max: 1.1,
            default: 0.0,
        },
    );
    lock.add_mesh(
        m.metal,
        sweep(&[Vec3::ZERO, Vec3::new(-0.02, 0.0, 0.22)], false, 0.009, 12),
    );
    let knob = lathe(
        &[
            (0.0, -0.022),
            (0.016, -0.016),
            (0.022, 0.0),
            (0.016, 0.016),
            (0.0, 0.022),
        ],
        18,
    );
    lock.add_mesh(m.rubber, place(knob, id, Vec3::new(-0.02, 0.0, 0.24)));
    ctx.push(lock)?;
    Ok(())
}
