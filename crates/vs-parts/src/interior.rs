//! Operator's cab interior: suspension seat with stitched upholstery
//! panels, armrest consoles with two-axis joysticks, travel levers with
//! pedals, safety lock lever, display monitor, floor mat and trim.
//!
//! Human-sized (not scaled with the machine). Joysticks, levers and the
//! safety lever are real joints so the game can drive them from input.

use vs_kernel::{Kernel, ShapeId, Transform};
use vs_scene::Joint;

use crate::builder::{
    ball, block, block_at, side_prism, soften, tube, BuildResult, Ctx, NodeBuilder,
};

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

/// A box of `size` with its centre at `c`, pitched by `pitch` about Y
/// (positive leans its top backward, toward -X) and turned by `yaw`.
fn tilted<K: Kernel>(
    k: &mut K,
    c: [f64; 3],
    size: [f64; 3],
    pitch: f64,
    yaw: f64,
) -> BuildResult<ShapeId> {
    let s = k.make_box(size)?;
    let s = k.transform(
        s,
        &Transform::translation([-size[0] / 2.0, -size[1] / 2.0, -size[2] / 2.0]),
    )?;
    let s = k.transform(s, &Transform::rotation([0.0, 1.0, 0.0], -pitch))?;
    let s = if yaw != 0.0 {
        k.transform(s, &Transform::rotation([0.0, 0.0, 1.0], yaw))?
    } else {
        s
    };
    Ok(k.transform(s, &Transform::translation(c))?)
}

fn cushion<K: Kernel>(
    k: &mut K,
    c: [f64; 3],
    size: [f64; 3],
    pitch: f64,
    r: f64,
) -> BuildResult<ShapeId> {
    let b = tilted(k, c, size, pitch, 0.0)?;
    Ok(soften(k, b, r))
}

/// Joystick parts in the stick's own frame (pivot at the origin, +Z up).
fn joystick<K: Kernel>(
    k: &mut K,
    nb: &mut NodeBuilder,
    m: &InteriorMaterials,
    side: f64,
) -> BuildResult<()> {
    // Rubber boot: stacked rings tapering up.
    for (i, (r, h)) in [
        (0.034, 0.012),
        (0.03, 0.012),
        (0.026, 0.012),
        (0.021, 0.012),
    ]
    .iter()
    .enumerate()
    {
        // Starts 2 cm above the pivot so it clears the bezel at full tilt.
        let z = 0.02 + i as f64 * 0.011;
        nb.add(m.rubber, tube(k, [0.0, 0.0, z], [0.0, 0.0, z + h], *r)?);
    }
    nb.add(m.metal, tube(k, [0.0, 0.0, 0.04], [0.0, 0.0, 0.1], 0.008)?);
    // Grip: leaned forward, thumb side toward the seat.
    let grip = tilted(k, [0.008, 0.0, 0.15], [0.048, 0.042, 0.11], -0.17, 0.0)?;
    nb.add(m.plastic, soften(k, grip, 0.018));
    // Top rocker and buttons.
    nb.add(
        m.rubber,
        tube(k, [0.014, 0.0, 0.205], [0.014, 0.0, 0.212], 0.014)?,
    );
    for (dx, dy) in [(-0.006, 0.012), (0.006, 0.012)] {
        nb.add(
            m.metal,
            tube(
                k,
                [0.01 + dx, -side * dy, 0.2],
                [0.01 + dx, -side * dy, 0.206],
                0.005,
            )?,
        );
    }
    // Trigger on the front.
    nb.add(
        m.rubber,
        block_at(k, [0.035, 0.0, 0.16], [0.012, 0.016, 0.03], 0.0)?,
    );
    Ok(())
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
    let mut nb = NodeBuilder::new("cab_interior", Some(parent), [0.0, 0.0, 0.0], Joint::Fixed);
    let k = &mut *ctx.k;

    // ---- Floor mat and trim ------------------------------------------------
    nb.add(
        m.floor,
        block(k, [x0 + 0.06, y0 + 0.05, z0], [l - 0.16, w - 0.1, 0.012])?,
    );
    // Rear wall trim with two air vents.
    nb.add(
        m.plastic,
        block(k, [x0 + 0.032, y0 + 0.03, z0], [0.02, w - 0.06, 0.95])?,
    );
    for vy in [sy - 0.22, sy + 0.22] {
        nb.add(
            m.rubber,
            block_at(k, [x0 + 0.054, vy, z0 + 0.82], [0.006, 0.16, 0.07], 0.0)?,
        );
        for i in 0..4 {
            nb.add(
                m.plastic,
                block_at(
                    k,
                    [x0 + 0.058, vy, z0 + 0.795 + i as f64 * 0.017],
                    [0.008, 0.15, 0.006],
                    0.0,
                )?,
            );
        }
    }
    // Headliner under the roof.
    nb.add(
        m.plastic,
        block(
            k,
            [x0 + 0.06, y0 + 0.06, z0 + h - 0.16],
            [l * 0.7, w - 0.12, 0.012],
        )?,
    );

    // ---- Seat ------------------------------------------------------------------
    // Suspension: base, scissor bellows, slide rails.
    nb.add(
        m.metal,
        block_at(k, [sx, sy, z0 + 0.03], [0.4, 0.36, 0.04], 0.0)?,
    );
    nb.add(
        m.rubber,
        tube(k, [sx, sy, z0 + 0.05], [sx, sy, z0 + 0.22], 0.16)?,
    );
    for dy in [-0.15, 0.15] {
        nb.add(
            m.metal,
            block_at(k, [sx, sy + dy, z0 + 0.235], [0.46, 0.03, 0.025], 0.0)?,
        );
    }
    // Seat pan shell.
    let pan = block_at(k, [sx + 0.01, sy, z0 + 0.28], [0.5, 0.5, 0.07], 0.0)?;
    nb.add(m.plastic, soften(k, pan, 0.02));
    // Cushion: centre panel between two raised side bolsters, front roll.
    let ct = z0 + 0.315;
    nb.add(
        m.seat,
        cushion(
            k,
            [sx + 0.02, sy, ct + 0.045],
            [0.4, 0.29, 0.09],
            0.0,
            0.025,
        )?,
    );
    for dy in [-0.19, 0.19] {
        nb.add(
            m.seat,
            cushion(
                k,
                [sx + 0.01, sy + dy, ct + 0.06],
                [0.44, 0.095, 0.12],
                0.0,
                0.03,
            )?,
        );
    }
    nb.add(
        m.seat,
        cushion(k, [sx + 0.235, sy, ct + 0.05], [0.07, 0.29, 0.1], 0.0, 0.03)?,
    );
    // Backrest, leaned back 14 degrees: centre panel, bolsters, lumbar roll.
    let lean: f64 = 0.24;
    let bx = sx - 0.2;
    let bz = ct + 0.36;
    let off = |dz: f64| bx - dz * lean.sin();
    nb.add(
        m.plastic,
        cushion(k, [off(0.0) - 0.06, sy, bz], [0.05, 0.48, 0.6], lean, 0.02)?,
    );
    nb.add(
        m.seat,
        cushion(k, [off(0.0), sy, bz], [0.08, 0.3, 0.56], lean, 0.025)?,
    );
    for dy in [-0.19, 0.19] {
        nb.add(
            m.seat,
            cushion(
                k,
                [off(0.0) + 0.012, sy + dy, bz],
                [0.1, 0.095, 0.58],
                lean,
                0.03,
            )?,
        );
    }
    nb.add(
        m.seat,
        cushion(
            k,
            [off(-0.17) + 0.03, sy, bz - 0.17],
            [0.05, 0.28, 0.1],
            lean,
            0.02,
        )?,
    );
    // Headrest on two posts.
    let hz = bz + 0.38;
    for dy in [-0.07, 0.07] {
        nb.add(
            m.chrome,
            tube(
                k,
                [off(0.29) - 0.01, sy + dy, bz + 0.27],
                [off(0.33) - 0.01, sy + dy, hz - 0.05],
                0.007,
            )?,
        );
    }
    nb.add(
        m.seat,
        cushion(k, [off(0.38), sy, hz], [0.08, 0.27, 0.17], lean, 0.03)?,
    );

    // ---- Armrest consoles -----------------------------------------------------
    let console_top = z0 + 0.62;
    let mut pivots = Vec::new();
    for side in [-1.0f64, 1.0] {
        let cy = sy + side * 0.37;
        let profile = [
            [sx - 0.25, z0 + 0.3],
            [sx + 0.36, z0 + 0.3],
            [sx + 0.4, console_top - 0.05],
            [sx + 0.33, console_top],
            [sx - 0.25, console_top],
        ];
        let c = side_prism(k, &profile, cy - 0.08, 0.16)?;
        nb.add(m.plastic, soften(k, c, 0.012));
        // Padded armrest on the rear part.
        nb.add(
            m.seat,
            cushion(
                k,
                [sx - 0.07, cy, console_top + 0.035],
                [0.3, 0.115, 0.06],
                0.0,
                0.02,
            )?,
        );
        // Joystick bezel and a small switch panel.
        let px = sx + 0.24;
        nb.add(
            m.rubber,
            tube(
                k,
                [px, cy, console_top - 0.005],
                [px, cy, console_top + 0.006],
                0.045,
            )?,
        );
        for i in 0..3 {
            nb.add(
                m.metal,
                tube(
                    k,
                    [sx + 0.12 + i as f64 * 0.03, cy - side * 0.045, console_top],
                    [
                        sx + 0.12 + i as f64 * 0.03,
                        cy - side * 0.045,
                        console_top + 0.008,
                    ],
                    0.008,
                )?,
            );
        }
        pivots.push((side, [px, cy, console_top + 0.006]));
    }
    // ---- Monitor on the front right pillar ---------------------------------------
    let mon = [x0 + l - 0.14, y0 + 0.16, z0 + 1.0];
    let dir = (mon[1] - sy).atan2(mon[0] - sx);
    nb.add(
        m.metal,
        tube(
            k,
            [x0 + l - 0.06, y0 + 0.06, z0 + 0.92],
            [mon[0], mon[1], mon[2] - 0.06],
            0.012,
        )?,
    );
    nb.add(m.metal, ball(k, [mon[0], mon[1], mon[2] - 0.06], 0.018)?);
    let housing = block_at(k, mon, [0.035, 0.24, 0.17], dir)?;
    nb.add(m.plastic, soften(k, housing, 0.008));
    let (s, c) = dir.sin_cos();
    let face = -0.0185;
    nb.add(
        m.screen,
        block_at(
            k,
            [mon[0] + c * face, mon[1] + s * face, mon[2]],
            [0.003, 0.215, 0.145],
            dir,
        )?,
    );
    // Keypad under the screen.
    nb.add(
        m.plastic,
        block_at(
            k,
            [
                mon[0] + c * (face + 0.004),
                mon[1] + s * (face + 0.004),
                mon[2] - 0.1,
            ],
            [0.02, 0.2, 0.03],
            dir,
        )?,
    );
    ctx.push(nb)?;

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
        joystick(&mut *ctx.k, &mut stick, m, side)?;
        ctx.push(stick)?;
    }
    // Travel levers with their pedals, side by side in front of the seat.
    for (side, name) in [(1.0f64, "left"), (-1.0, "right")] {
        let px = x0 + l - 0.3;
        let py = sy + side * 0.1;
        let mut lever = NodeBuilder::new(
            &format!("travel_lever_{name}"),
            Some(parent),
            [px, py, z0 + 0.12],
            Joint::Revolute {
                axis: [0.0, 1.0, 0.0],
                min: -0.3,
                max: 0.3,
                default: 0.0,
            },
        );
        let k = &mut *ctx.k;
        lever.add(m.metal, tube(k, [0.0, 0.0, 0.0], [-0.06, 0.0, 0.6], 0.011)?);
        let grip = tube(k, [-0.06, 0.0, 0.56], [-0.075, 0.0, 0.7], 0.017)?;
        lever.add(m.rubber, grip);
        lever.add(m.rubber, ball(k, [-0.075, 0.0, 0.7], 0.017)?);
        // Pedal: a ribbed plate leaning back, on the lever's hinge.
        lever.add(
            m.metal,
            block_at(k, [0.06, 0.0, 0.0], [0.06, 0.03, 0.03], 0.0)?,
        );
        let pedal = tilted(k, [0.1, 0.0, 0.045], [0.2, 0.09, 0.014], -0.6, 0.0)?;
        lever.add(m.rubber, pedal);
        for i in 0..5 {
            let t = -0.08 + i as f64 * 0.04;
            let rib = tilted(
                k,
                [0.1 + t * 0.6f64.cos(), 0.0, 0.054 + t * 0.6f64.sin()],
                [0.008, 0.08, 0.006],
                -0.6,
                0.0,
            )?;
            lever.add(m.rubber, rib);
        }
        ctx.push(lever)?;
    }
    // Hinge pivot block on the floor for the levers.
    // Safety lock lever on the front of the left console (door side).
    let mut lock = NodeBuilder::new(
        "safety_lever",
        Some(parent),
        [sx + 0.36, sy + 0.37 + 0.09, z0 + 0.42],
        Joint::Revolute {
            axis: [0.0, 1.0, 0.0],
            min: 0.0,
            max: 1.1,
            default: 0.0,
        },
    );
    let k = &mut *ctx.k;
    lock.add(
        m.metal,
        tube(k, [0.0, 0.0, 0.0], [-0.02, 0.0, 0.22], 0.009)?,
    );
    lock.add(m.rubber, ball(k, [-0.02, 0.0, 0.24], 0.022)?);
    ctx.push(lock)?;
    Ok(())
}
