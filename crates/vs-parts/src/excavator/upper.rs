//! Upper structure on the swing joint: revolving frame, counterweight,
//! engine compartment with hood and grilles, tank/toolbox, cab, handrails,
//! steps, mirrors, lights, exhaust.

use std::f64::consts::PI;

use vs_kernel::Kernel;
use vs_scene::Joint;

use super::{
    Layout, Params, CHROME, DARK, FLOOR, FRAME, GLASS, LENS, MIRROR, PAINT, SCREEN, SEAT, STEEL,
    TREAD, TRIM,
};
use crate::builder::{
    arc, ball, block, block_at, pin_y, post_z, rblock, side_prism, soften, thick_path, top_prism,
    tube, BuildResult, Ctx, NodeBuilder,
};
use crate::details::{
    handle, handrail, louvres, mirror, seam_horizontal, seam_vertical, side_louvres, step,
    work_light,
};

/// Returns the swing node index.
pub(crate) fn build<K: Kernel>(ctx: &mut Ctx<K>, p: &Params, l: &Layout) -> BuildResult<usize> {
    let s = l.s;
    let (hw, deck_h, house_h) = (l.hw, l.deck_h, l.house_h);
    let top = deck_h + house_h;
    let x_eng = l.x_eng;
    let mut up = NodeBuilder::new(
        "swing",
        Some(0),
        [0.0, 0.0, l.swing_z],
        Joint::Revolute {
            axis: [0.0, 0.0, 1.0],
            min: -PI as f32,
            max: PI as f32,
            default: 0.0,
        },
    );
    let k = &mut *ctx.k;

    // ---- Revolving frame ------------------------------------------------
    let deck = block(
        k,
        [l.x_cw - 0.05, -hw * 0.98, 0.0],
        [p.upper_front - l.x_cw + 0.05, hw * 1.96, deck_h],
    )?;
    up.add(PAINT, soften(k, deck, 0.04 * s));
    // Dark skirt line along the frame's lower edge.
    for side in [-1.0, 1.0] {
        let y = side * hw * 0.98;
        seam_horizontal(
            k,
            &mut up,
            FRAME,
            0.04 * s,
            y,
            side,
            [l.x_cw, p.upper_front],
        )?;
    }

    // ---- Counterweight: curved rear seen from above ---------------------
    let half_angle = (hw / p.tail_radius).min(0.999).asin();
    let mut cw = vec![[l.x_cw, -hw]];
    cw.extend(arc(
        [0.0, 0.0],
        p.tail_radius,
        PI + half_angle,
        PI - half_angle,
        24,
    ));
    cw.push([l.x_cw, hw]);
    // A solid casting from below the frame up to the engine hood's level.
    let cw_top = top + 0.2 * s;
    // Its underside stays above the tracks, so the tail clears them at any
    // swing angle.
    let cw_bottom = (-0.3 * s).max(p.track_height + 0.06 * s - l.swing_z);
    let c = top_prism(k, &cw, cw_bottom, cw_top - cw_bottom)?;
    up.add(PAINT, soften(k, c, 0.09 * s));
    // Lifting eyes and a dark lower band.
    for y in [-hw * 0.55, hw * 0.55] {
        up.add(
            STEEL,
            block_at(
                k,
                [l.x_cw - 0.35 * s, y, cw_top + 0.05 * s],
                [0.12 * s, 0.04 * s, 0.1 * s],
                0.0,
            )?,
        );
    }
    let band = top_prism(
        k,
        &arc(
            [0.0, 0.0],
            p.tail_radius + 0.004,
            PI + half_angle * 0.98,
            PI - half_angle * 0.98,
            24,
        )
        .into_iter()
        .chain(arc(
            [0.0, 0.0],
            p.tail_radius - 0.02,
            PI - half_angle * 0.98,
            PI + half_angle * 0.98,
            24,
        ))
        .collect::<Vec<_>>(),
        -0.3 * s,
        0.22 * s,
    )?;
    up.add(FRAME, band);

    // ---- Engine compartment, hood, grilles --------------------------------
    let eng = block(
        k,
        [l.x_cw - 0.02, -hw, deck_h],
        [x_eng - l.x_cw + 0.02, 2.0 * hw, house_h],
    )?;
    up.add(PAINT, soften(k, eng, 0.08 * s));
    let (hx0, hx1) = (l.x_cw + 0.1 * s, x_eng - 0.35 * s);
    let (hy0, hy1) = (-hw + 0.28 * s, hw - 0.3 * s);
    let hood_h = 0.28 * s;
    let hood_profile = [
        [hx0, top - 0.01],
        [hx1, top - 0.01],
        [hx1 - 0.12 * s, top + hood_h],
        [hx0 + 0.12 * s, top + hood_h],
    ];
    let hood = side_prism(k, &hood_profile, hy0, hy1 - hy0)?;
    up.add(PAINT, soften(k, hood, 0.07 * s));
    // Radiator grille on the hood top (rear half) and the left side.
    louvres(
        k,
        &mut up,
        FRAME,
        DARK,
        [hx0 + 0.18 * s, hx0 + (hx1 - hx0) * 0.5],
        [hy0 + 0.1 * s, hy1 - 0.1 * s],
        top + hood_h,
        ((hy1 - hy0) / (0.07 * s)) as usize,
    )?;
    side_louvres(
        k,
        &mut up,
        FRAME,
        DARK,
        [l.x_cw + 0.15 * s, l.x_cw + 1.0 * s],
        [deck_h + 0.15 * s, top - 0.15 * s],
        hw,
        1.0,
        ((house_h - 0.3 * s) / (0.06 * s)) as usize,
    )?;
    // Access doors: seams and handles on both sides.
    let door_len = ((x_eng - l.x_cw - 1.1 * s) / 2.0).max(0.4);
    for side in [-1.0, 1.0] {
        let y = side * hw;
        let mut x = l.x_cw + 1.1 * s;
        for _ in 0..3 {
            seam_vertical(
                k,
                &mut up,
                FRAME,
                x,
                y,
                side,
                [deck_h + 0.06 * s, top - 0.06 * s],
            )?;
            x += door_len;
        }
        seam_horizontal(
            k,
            &mut up,
            FRAME,
            top - 0.06 * s,
            y,
            side,
            [l.x_cw + 1.1 * s, x - door_len],
        )?;
        handle(
            k,
            &mut up,
            STEEL,
            l.x_cw + 1.1 * s + door_len * 0.5,
            y,
            side,
            deck_h + house_h * 0.55,
        )?;
        handle(
            k,
            &mut up,
            STEEL,
            l.x_cw + 1.1 * s + door_len * 1.5,
            y,
            side,
            deck_h + house_h * 0.55,
        )?;
    }
    // Exhaust stack with a rain cap, and an air pre-cleaner.
    let (ex, ey) = (hx0 + (hx1 - hx0) * 0.72, -hw * 0.3);
    up.add(
        STEEL,
        post_z(k, ex, ey, top + hood_h - 0.02, 0.45 * s, 0.065 * s)?,
    );
    up.add(
        DARK,
        post_z(k, ex, ey, top + hood_h + 0.43 * s, 0.03 * s, 0.075 * s)?,
    );
    up.add(
        DARK,
        post_z(
            k,
            hx0 + (hx1 - hx0) * 0.85,
            hw * 0.35,
            top + hood_h - 0.02,
            0.3 * s,
            0.075 * s,
        )?,
    );
    up.add(
        DARK,
        ball(
            k,
            [hx0 + (hx1 - hx0) * 0.85, hw * 0.35, top + hood_h + 0.3 * s],
            0.09 * s,
        )?,
    );

    // ---- Tank / toolbox compartment (right front) ----------------------------
    let tank = block(
        k,
        [x_eng, -hw, deck_h],
        [p.upper_front - x_eng, l.tank_w, house_h],
    )?;
    up.add(PAINT, soften(k, tank, 0.07 * s));
    {
        let x = x_eng + (p.upper_front - x_eng) * 0.45;
        seam_vertical(
            k,
            &mut up,
            FRAME,
            x,
            -hw,
            -1.0,
            [deck_h + 0.06 * s, top - 0.06 * s],
        )?;
    }
    handle(
        k,
        &mut up,
        STEEL,
        x_eng + (p.upper_front - x_eng) * 0.25,
        -hw,
        -1.0,
        deck_h + house_h * 0.6,
    )?;
    up.add(
        DARK,
        post_z(
            k,
            x_eng + 0.35 * s,
            -hw + l.tank_w * 0.5,
            top - 0.01,
            0.06,
            0.08,
        )?,
    );
    work_light(
        k,
        &mut up,
        DARK,
        LENS,
        [p.upper_front + 0.1, -hw + l.tank_w * 0.5, top - 0.18 * s],
        0.0,
        0.16,
        [
            p.upper_front,
            -hw + l.tank_w * 0.5,
            top - 0.18 * s - 0.16 * 0.42,
        ],
    )?;
    // Steps up the right side, then a handrail round the top edge.
    let step_y = -hw - 0.14;
    for (i, z) in [
        deck_h - 0.05,
        deck_h + house_h * 0.38,
        deck_h + house_h * 0.74,
    ]
    .iter()
    .enumerate()
    {
        let x = p.upper_front - 0.35 - 0.05 * i as f64;
        step(k, &mut up, TREAD, [x, step_y, *z], 0.3, 0.26)?;
        // Bracket from under the step back into the body side.
        let reach = 0.14 + hw * 0.06;
        up.add(
            DARK,
            block_at(
                k,
                [x, -hw - 0.14 + reach / 2.0, z - 0.06],
                [0.05, reach, 0.12],
                0.0,
            )?,
        );
    }
    // Ladder stringers tying the steps together down to the deck.
    for dx in [-0.13, 0.13] {
        let pts = [
            [p.upper_front - 0.35 + dx, step_y - 0.1, deck_h - 0.05],
            [
                p.upper_front - 0.45 + dx,
                step_y - 0.1,
                deck_h + house_h * 0.74,
            ],
        ];
        up.add(DARK, tube(k, pts[0], pts[1], 0.012)?);
    }
    let rail_y = -hw + 0.04;
    let mut rail = vec![
        [p.upper_front - 0.05, -hw + l.tank_w - 0.06, top],
        [p.upper_front - 0.05, rail_y, top],
    ];
    let mut x = p.upper_front - 1.1;
    while x > l.x_cw + 0.4 {
        rail.push([x, rail_y, top]);
        x -= 1.05;
    }
    handrail(k, &mut up, PAINT, &rail)?;

    // ---- Boom foot and lift-cylinder brackets ---------------------------------
    let f = l.foot;
    for side in [-1.0, 1.0] {
        let y = f[1] + side * (l.boom_w / 2.0 + 0.045 * s) - 0.04 * s;
        let plate = [
            [f[0] - 0.7 * s, deck_h - 0.01],
            [f[0] + 1.0 * s, deck_h - 0.01],
            [f[0] + 0.35 * s, f[2] + 0.12 * s],
            [f[0] - 0.3 * s, f[2] + 0.18 * s],
        ];
        let pl = side_prism(k, &plate, y, 0.08 * s)?;
        up.add(PAINT, soften(k, pl, 0.015 * s));
    }
    up.add(
        STEEL,
        pin_y(
            k,
            f[0],
            f[2],
            f[1] - l.boom_w / 2.0 - 0.14 * s,
            l.boom_w + 0.28 * s,
            0.075 * s,
        )?,
    );
    for side in [-1.0, 1.0] {
        let (x, y, z) = (
            f[0] + 0.8 * s,
            f[1] + side * l.lift_offset,
            deck_h + 0.2 * s,
        );
        up.add(
            PAINT,
            block_at(
                k,
                [x, y, deck_h + 0.08 * s],
                [0.34 * s, 0.24 * s, 0.2 * s],
                0.0,
            )?,
        );
        // Lugs either side of the barrel's base eye, clear of the barrel.
        let dy0 = 0.1 * s * 1.12 + 0.0175 * s;
        for dy in [-dy0, dy0] {
            up.add(
                PAINT,
                block_at(
                    k,
                    [x, y + dy, z - 0.02 * s],
                    [0.26 * s, 0.035 * s, 0.26 * s],
                    0.0,
                )?,
            );
        }
        up.add(STEEL, pin_y(k, x, z, y - 0.14 * s, 0.28 * s, 0.05 * s)?);
    }

    // ---- Cab ------------------------------------------------------------------
    let (cx0, cy0, cz0) = (l.cab_x0, l.cab_y0, l.cab_z0);
    let (cl, cw_, ch) = (p.cab_length, p.cab_width, p.cab_height);
    if cz0 > deck_h + 0.01 {
        let riser = block(
            k,
            [cx0 + 0.05, cy0 + 0.05, deck_h],
            [cl - 0.1, cw_ - 0.1, cz0 - deck_h + 0.02],
        )?;
        up.add(FRAME, soften(k, riser, 0.02 * s));
    }
    let rake_top = cl * 0.86;
    let cab_side = [
        [cx0, cz0],
        [cx0 + cl, cz0],
        [cx0 + cl, cz0 + ch * 0.42],
        [cx0 + rake_top, cz0 + ch],
        [cx0 + 0.04, cz0 + ch],
        [cx0, cz0 + ch * 0.96],
    ];
    let _ = cab_side;
    // Hollow cab: floor, lower panels, pillars and roof rails, so the
    // interior shows through the glass.
    let fr = 0.055; // pillar section
    up.add(FRAME, rblock(k, [cx0, cy0, cz0], [cl, cw_, 0.08])?);
    for y in [cy0, hw - 0.03] {
        // Lower side panels below the window line.
        up.add(FRAME, rblock(k, [cx0, y, cz0], [cl, 0.03, 0.12 * ch])?);
        // Rear and front-lower corner posts.
        up.add(
            FRAME,
            rblock(k, [cx0, y - 0.012, cz0], [fr, fr, ch * 0.96])?,
        );
        up.add(
            FRAME,
            rblock(k, [cx0 + cl - fr, y - 0.012, cz0], [fr, fr, 0.44 * ch])?,
        );
        // A-pillar along the raked front.
        let pillar = thick_path(
            &[
                [cx0 + cl - fr / 2.0, cz0 + 0.42 * ch],
                [cx0 + rake_top, cz0 + ch],
            ],
            [fr / 2.0, fr / 2.0],
            2,
        );
        {
            let pr = side_prism(k, &pillar, y - 0.012, fr)?;
            up.add(FRAME, soften(k, pr, 0.015));
        }
        // Roof rail.
        up.add(
            FRAME,
            rblock(k, [cx0, y - 0.012, cz0 + ch - fr], [rake_top, fr, fr])?,
        );
    }
    // Door post on the left, front sill, rear lower panel, window crossbars.
    up.add(
        FRAME,
        rblock(
            k,
            [cx0 + cl * 0.62 - fr / 2.0, hw - 0.04, cz0],
            [fr, fr, ch],
        )?,
    );
    up.add(
        FRAME,
        rblock(k, [cx0 + cl - 0.03, cy0, cz0], [0.03, cw_, 0.06 * ch])?,
    );
    up.add(
        FRAME,
        rblock(
            k,
            [cx0 + cl - 0.035, cy0, cz0 + 0.39 * ch],
            [0.035, cw_, 0.05 * ch],
        )?,
    );
    up.add(FRAME, rblock(k, [cx0, cy0, cz0], [0.03, cw_, 0.5 * ch])?);
    // Side windows (the door on the left), proud of the frame by 4 mm.
    // Glass edges run into the posts, panels and rails (the seal groove).
    let win = [
        [cx0 + 0.045, cz0 + 0.11 * ch],
        [cx0 + cl - 0.045, cz0 + 0.11 * ch],
        [cx0 + cl - 0.045, cz0 + 0.42 * ch],
        [cx0 + rake_top - 0.035, cz0 + ch - 0.045],
        [cx0 + 0.045, cz0 + ch - 0.045],
    ];
    up.add(GLASS, side_prism(k, &win, hw, 0.004)?);
    up.add(GLASS, side_prism(k, &win, cy0 - 0.004, 0.004)?);
    // Door frame line and handle on the left, grab rail by the door.
    seam_vertical(
        k,
        &mut up,
        DARK,
        cx0 + cl * 0.62,
        hw + 0.004,
        1.0,
        [cz0 + 0.05, cz0 + ch - 0.06],
    )?;
    handle(
        k,
        &mut up,
        CHROME,
        cx0 + cl * 0.55,
        hw + 0.004,
        1.0,
        cz0 + ch * 0.48,
    )?;
    // With a falling-object guard, the rail stands outboard of the guard's
    // side bar instead of running through it.
    let grab_y = if p.front_guard { hw + 0.015 } else { hw - 0.03 };
    up.add(
        DARK,
        tube(
            k,
            [cx0 + cl + 0.04, grab_y, cz0 + 0.15 * ch],
            [cx0 + cl + 0.04, grab_y, cz0 + 0.75 * ch],
            0.014,
        )?,
    );
    // Its two stand-off brackets into the cab's front corner post.
    for zf in [0.2, 0.7] {
        up.add(
            FRAME,
            tube(
                k,
                [cx0 + cl + 0.04, grab_y, cz0 + zf * ch],
                [cx0 + cl - 0.02, grab_y, cz0 + zf * ch],
                0.012,
            )?,
        );
    }
    // Windscreen (raked) and lower front glass.
    let (fx0, fz0) = (cx0 + cl, cz0 + ch * 0.44);
    let (fx1, fz1) = (cx0 + rake_top + 0.01, cz0 + ch - 0.06);
    let (dx, dz) = (fx1 - fx0, fz1 - fz0);
    let len = (dx * dx + dz * dz).sqrt();
    let (nx, nz) = (dz / len, -dx / len);
    let screen = [
        [fx0, fz0],
        [fx0 + nx * 0.005, fz0 + nz * 0.005],
        [fx1 + nx * 0.005, fz1 + nz * 0.005],
        [fx1, fz1],
    ];
    up.add(GLASS, side_prism(k, &screen, cy0 + 0.033, cw_ - 0.066)?);
    up.add(
        GLASS,
        block(
            k,
            [cx0 + cl - 0.004, cy0 + 0.033, cz0 + 0.05 * ch],
            [0.006, cw_ - 0.066, 0.35 * ch],
        )?,
    );
    up.add(
        GLASS,
        block(
            k,
            [cx0 + 0.006, cy0 + 0.033, cz0 + 0.49 * ch],
            [0.006, cw_ - 0.066, 0.44 * ch],
        )?,
    );
    // Wiper.
    up.add(
        DARK,
        tube(
            k,
            // Lying on the glass (the wiper blade touches the windscreen).
            [fx0 + nx * 0.008, cy0 + cw_ * 0.55, fz0 + 0.03],
            [
                fx0 + dx * 0.75 + nx * 0.008,
                cy0 + cw_ * 0.3,
                fz0 + dz * 0.75,
            ],
            0.006,
        )?,
    );
    // Roof with work lights along its front edge.
    // Moulded roof: crowned, generous edge radius, with a drip rail.
    {
        use crate::smooth::{place, rounded, rounded_rect, sweep, Soft};
        let (rl, rw) = ((rake_top + 0.07) as f32, (cw_ + 0.07) as f32);
        let centre = glam::Vec3::new(
            (cx0 - 0.035) as f32 + rl / 2.0,
            (cy0 + cw_ / 2.0) as f32,
            (cz0 + ch + 0.012) as f32,
        );
        up.add_mesh(
            FRAME,
            place(
                rounded(
                    [rl, rw, 0.06],
                    Soft {
                        radius: 0.028,
                        crown: 0.025,
                        bulge: 0.0,
                        step: 0.06,
                    },
                ),
                glam::Quat::IDENTITY,
                centre,
            ),
        );
        // Concentric with the roof's corners (radius 0.028 less the inset),
        // so the rail stands proud all the way round instead of diving into
        // the corners and out again.
        let rail = rounded_rect(rl / 2.0 - 0.008, rw / 2.0 - 0.008, 0.02, -0.018, 6);
        let rail: Vec<glam::Vec3> = rail.into_iter().map(|p| p + centre).collect();
        up.add_mesh(FRAME, sweep(&rail, true, 0.008, 8));
    }
    let lights = if cw_ > 1.05 { 4 } else { 2 };
    for i in 0..lights {
        let y = cy0 + cw_ * (i as f64 + 0.5) / lights as f64;
        work_light(
            k,
            &mut up,
            DARK,
            LENS,
            // Low on the roof: the raised boom passes close overhead.
            [cx0 + rake_top - 0.06, y, cz0 + ch + 0.105],
            0.0,
            0.13,
            [cx0 + rake_top - 0.06, y, cz0 + ch + 0.045],
        )?;
    }
    // Falling-object guard: bars in front of the windscreen.
    if p.front_guard {
        let off = 0.11;
        let (gx0, gz0) = (fx0 + nx * off, fz0 + nz * off - 0.05);
        let (gx1, gz1) = (fx1 + nx * off, fz1 + nz * off + 0.03);
        let bars = 7;
        for i in 0..=bars {
            let y = cy0 + 0.04 + (cw_ - 0.08) * i as f64 / bars as f64;
            let r = if i == 0 || i == bars { 0.025 } else { 0.014 };
            up.add(FRAME, tube(k, [gx0, y, gz0], [gx1, y, gz1], r)?);
            up.add(
                FRAME,
                tube(k, [cx0 + cl + off, y, cz0 + 0.05], [gx0, y, gz0], r)?,
            );
        }
        for (x, z) in [(gx0, gz0), (gx1, gz1), (cx0 + cl + off, cz0 + 0.05)] {
            up.add(
                FRAME,
                tube(k, [x, cy0 + 0.04, z], [x, cy0 + cw_ - 0.04, z], 0.022)?,
            );
        }
        for y in [cy0 + 0.04, cy0 + cw_ - 0.04] {
            up.add(
                FRAME,
                tube(k, [gx1, y, gz1], [gx1 - nx * off, y, gz1 - nz * off], 0.02)?,
            );
        }
    }
    // Mirrors, glass turned in toward the operator: left clamped to the
    // cab's front pillar, right clamped to the top of the front handrail post.
    mirror(
        k,
        &mut up,
        DARK,
        DARK,
        MIRROR,
        // Clamped on the raked A-pillar at that height.
        [
            cx0 + cl - 0.0275 + (rake_top - cl + 0.0275) * ((0.62 - 0.42) / 0.58),
            hw - 0.012 + 0.0275,
            cz0 + ch * 0.62,
        ],
        [cx0 + cl + 0.1, cy0 + cw_ + 0.3, cz0 + ch * 0.98],
        0.35,
    )?;
    mirror(
        k,
        &mut up,
        DARK,
        DARK,
        MIRROR,
        [p.upper_front - 0.05, rail_y, top + 0.95],
        [p.upper_front + 0.1, rail_y - 0.3, top + 1.4],
        -0.35,
    )?;
    let _ = GLASS;
    let swing = ctx.push(up)?;
    crate::interior::operator_cab(
        ctx,
        swing,
        &crate::interior::CabFrame {
            x0: cx0 + 0.03,
            y0: cy0 + 0.03,
            z0: cz0 + 0.08,
            length: cl - 0.06,
            width: cw_ - 0.06,
            height: ch - 0.08,
        },
        &crate::interior::InteriorMaterials {
            seat: SEAT,
            plastic: TRIM,
            floor: FLOOR,
            screen: SCREEN,
            metal: STEEL,
            rubber: DARK,
            chrome: CHROME,
        },
    )?;
    Ok(swing)
}
