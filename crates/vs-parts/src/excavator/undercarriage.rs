//! Undercarriage: car body, track frames, rollers, sprockets, idlers and a
//! chain of individual shoes on each side that runs with the `track_l` /
//! `track_r` drives.

use std::f64::consts::PI;

use vs_kernel::Kernel;
use vs_scene::{Joint, TrackPath};

use super::{Layout, Params, DARK, FRAME, PAINT, TRACK};
use crate::builder::{
    arc, block, block_at, pin_y, post_z, side_prism, soften, BuildResult, Ctx, NodeBuilder,
};
use crate::details::step;

pub(crate) struct TrackGeom {
    /// Radius from the pitch line (pin centres) to the grouser tips.
    pub t_s: f64,
    /// Wheel centre distance from the machine centre (x) and height.
    pub xc: f64,
    pub r: f64,
    /// Pitch-line radius around idler and sprocket.
    pub r_p: f64,
    /// Inner face of the link rails, measured inward from the pitch line.
    pub rail: f64,
}

pub(crate) fn track_geom(p: &Params, l: &Layout) -> TrackGeom {
    let s = l.s;
    let r = p.track_height / 2.0;
    let t_s = 0.105 * s;
    TrackGeom {
        t_s,
        xc: p.track_length / 2.0 - r,
        r,
        r_p: r - t_s,
        rail: 0.05 * s,
    }
}

/// The pitch-line loop: bottom run toward the rear, up round the sprocket,
/// forward along the top, down round the idler.
fn loop_points(g: &TrackGeom) -> Vec<[f32; 2]> {
    let mut pts = Vec::new();
    let seg = 20;
    // Rear arc (sprocket) from bottom (270°) through 180° to top (90°).
    for i in 0..=seg {
        let a = 1.5 * PI - PI * i as f64 / seg as f64;
        pts.push([
            (-g.xc + g.r_p * a.cos()) as f32,
            (g.r + g.r_p * a.sin()) as f32,
        ]);
    }
    // Front arc (idler) from top (90°) through 0° to bottom (-90°).
    for i in 0..=seg {
        let a = 0.5 * PI - PI * i as f64 / seg as f64;
        pts.push([
            (g.xc + g.r_p * a.cos()) as f32,
            (g.r + g.r_p * a.sin()) as f32,
        ]);
    }
    // Start the loop at the front of the bottom run so offsets read naturally.
    let last = pts.pop().unwrap();
    pts.insert(0, last);
    pts
}

pub(crate) fn build<K: Kernel>(ctx: &mut Ctx<K>, p: &Params, l: &Layout) -> BuildResult<()> {
    let s = l.s;
    let g = track_geom(p, l);
    let link_gap = (p.shoe_width * 0.42).max(0.18 * s); // between the two link rails
    let link_w = 0.07 * s;

    // ---- Root: car body and track frames ---------------------------------
    let mut under = NodeBuilder::new("undercarriage", None, [0.0; 3], Joint::Fixed);
    {
        let k = &mut *ctx.k;
        // Car body: centre box plus legs to each track frame.
        // The car body stops short of the tracks' inner edges (the chain's
        // links and shoe ends run past it on the top run).
        let track_inner = p.track_gauge / 2.0 - p.shoe_width / 2.0 - 0.22 * s;
        let body_w = (p.track_gauge - link_gap - 2.0 * link_w).min(2.0 * (track_inner - 0.04));
        let cz = 0.45 * p.track_height;
        let c = block(
            k,
            [-0.9 * s, -body_w / 2.0, cz],
            [1.8 * s, body_w, p.track_height * 0.5],
        )?;
        under.add(FRAME, soften(k, c, 0.04 * s));
        // The X-frame legs meet the track frames between the two runs of
        // the chain: their top stays clear of the top run's links.
        let frame_top = 2.0 * g.r - g.t_s - g.rail - 0.22 * s;
        let leg_top = (cz + p.track_height * 0.48).min(frame_top);
        let leg_profile = [
            [-1.35 * s, cz + 0.1 * s],
            [1.35 * s, cz + 0.1 * s],
            [0.95 * s, leg_top],
            [-0.95 * s, leg_top],
        ];
        // Legs end welded to the inner roller guard on each track frame
        // (sunk into it, not through it and out under the rollers).
        let frame_w = link_gap + 2.0 * link_w + 0.12 * s;
        let leg_half = p.track_gauge / 2.0 - frame_w / 2.0 + 0.002 - 0.03 * s + 0.012 * s;
        let leg_reach = 1.35 * s;
        let leg = side_prism(k, &leg_profile, -leg_half, 2.0 * leg_half)?;
        under.add(FRAME, soften(k, leg, 0.03 * s));
        // Swing bearing ring: about 1.3 m across on a 20 t machine, and
        // always clear of the tracks' inner edges.
        let ring_r = (0.68 * s).min(track_inner - 0.05);
        under.add(
            DARK,
            post_z(
                k,
                0.0,
                0.0,
                p.track_height * 0.95,
                l.swing_z - p.track_height * 0.95,
                ring_r * 0.88,
            )?,
        );
        under.add(
            FRAME,
            post_z(k, 0.0, 0.0, p.track_height * 0.92, 0.08 * s, ring_r)?,
        );

        for side in [-1.0, 1.0] {
            let yc = side * p.track_gauge / 2.0;
            // Track frame: sculpted beam inside the chain loop.
            let zb = g.t_s + g.rail + 0.28 * s; // above the bottom rollers
            let zt = 2.0 * g.r - g.t_s - g.rail - 0.22 * s; // below the carrier rollers
                                                            // The frame ends short of the sprocket's teeth and the idler's
                                                            // flange; brackets carry the wheels' axles from there.
            let x0 = -g.xc + g.r_p + 0.03 * s + 0.03;
            let x1 = g.xc - (g.r_p - g.rail + 0.04 * s) - 0.03;
            // The end chamfers must fit under the top edge, or the outline
            // crosses itself (short tracks leave little height).
            let ch = (0.12 * s).min(0.5 * (zt - zb));
            let frame = [
                [x0, zb + ch],
                [x0 + 0.35 * s, zb],
                [x1 - 0.35 * s, zb],
                [x1, zb + ch],
                [x1, zt],
                [x0, zt],
            ];
            let fw = link_gap + 2.0 * link_w + 0.12 * s;
            let f = side_prism(k, &frame, yc - fw / 2.0, fw)?;
            under.add(FRAME, soften(k, f, 0.03 * s));
            // Final drive housing (static, bolted to the frame end) inboard
            // of the sprocket, and the bracket tying it to the frame.
            let inboard = -side;
            let r_s = g.r_p;
            let (fd0, fd_len) = (0.06 * s, link_gap * 0.9);
            let fd_min = if inboard > 0.0 {
                yc + fd0
            } else {
                yc - fd0 - fd_len
            };
            under.add(FRAME, pin_y(k, -g.xc, g.r, fd_min, fd_len, r_s * 0.78)?);
            let (ya, yb) = (yc + inboard * fd0, yc + inboard * (fw / 2.0));
            under.add(
                FRAME,
                block(
                    k,
                    [-g.xc, ya.min(yb), g.r - 0.45 * r_s],
                    [x0 + 0.05 + g.xc, (ya - yb).abs(), 0.9 * r_s],
                )?,
            );
            // Idler yoke: fork plates either side of the wheel, round its axle.
            let r_i = g.r_p - g.rail;
            let wheel_half = link_gap / 2.0 + link_w;
            for face in [-1.0, 1.0] {
                let (ya, yb) = (yc + face * (wheel_half + 0.015 * s), yc + face * (fw / 2.0));
                under.add(
                    FRAME,
                    block(
                        k,
                        [x1 - 0.05, ya.min(yb), g.r - 0.45 * r_i],
                        [g.xc + 0.2 * r_i - x1 + 0.05, (ya - yb).abs(), 0.9 * r_i],
                    )?,
                );
            }
            // Roller guard skirt along the bottom, both faces.
            for face in [-1.0, 1.0] {
                // Flush against the frame's face (welded on).
                let y = yc + face * (fw / 2.0 - 0.002) - if face > 0.0 { 0.0 } else { 0.03 * s };
                let skirt = [
                    [x0 + 0.3 * s, g.t_s + g.rail + 0.06 * s],
                    [x1 - 0.3 * s, g.t_s + g.rail + 0.06 * s],
                    [x1 - 0.1 * s, zb + 0.15 * s],
                    [x0 + 0.1 * s, zb + 0.15 * s],
                ];
                under.add(FRAME, side_prism(k, &skirt, y, 0.03 * s)?);
                // Guard brackets between rollers.
                let n = 6;
                for i in 0..=n {
                    let x = x0 + 0.35 * s + (x1 - x0 - 0.7 * s) * i as f64 / n as f64;
                    // On the inner face the X-frame leg carries the guard;
                    // no bracket where the leg meets it.
                    let inner = face * side < 0.0;
                    if inner && x.abs() < leg_reach + 0.06 * s + 0.01 {
                        continue;
                    }
                    under.add(
                        FRAME,
                        block_at(
                            k,
                            [x, y + face * 0.025 * s, zb + 0.02 * s],
                            [0.12 * s, 0.05 * s, 0.32 * s],
                            0.0,
                        )?,
                    );
                }
            }
            // Step on the outer side of the frame, near the front.
            // Between two guard brackets, its inner edge against the skirt.
            let spacing = (x1 - x0 - 0.7 * s) / 6.0;
            let step_x = x0 + 0.35 * s + spacing * 4.5;
            let (step_w, step_d) = (0.3, (spacing - 0.12 * s - 0.04).min(0.24));
            // Inner edge welded to the skirt's outer face.
            let yo = yc + side * (fw / 2.0 - 0.002 + 0.03 * s + step_w / 2.0 - 0.004);
            step(
                k,
                &mut under,
                DARK,
                [step_x, yo, zt - 0.05 * s],
                step_w,
                step_d,
            )?;
        }
    }
    ctx.push(under)?;

    // ---- Track drives -------------------------------------------------------
    let mut drives = [0usize; 2];
    for (i, name) in ["track_r", "track_l"].iter().enumerate() {
        drives[i] = ctx.push(NodeBuilder::new(
            name,
            Some(0),
            [0.0; 3],
            Joint::Drive {
                min: -50.0,
                max: 50.0,
                default: 0.0,
            },
        ))?;
    }

    // ---- Wheels: sprocket (rear), idler (front), bottom and carrier rollers --
    let spin = |drive: usize, radius: f64| Joint::Spin {
        drive,
        axis: [0.0, 1.0, 0.0],
        ratio: (1.0 / radius) as f32,
    };
    let n_bottom = ((p.track_length - 2.0 * g.r) / (0.55 * s))
        .round()
        .clamp(5.0, 11.0) as usize;
    let n_carrier = if p.track_length > 5.5 { 3 } else { 2 };
    for (i, side) in [-1.0, 1.0].iter().enumerate() {
        let drive = drives[i];
        let yc = side * p.track_gauge / 2.0;

        // Sprocket: toothed ring engaging the bushings, final drive inboard.
        let r_s = g.r_p;
        let mut sp = NodeBuilder::new("sprocket", Some(0), [-g.xc, yc, g.r], spin(drive, r_s));
        {
            let k = &mut *ctx.k;
            let teeth = ((2.0 * PI * r_s) / p.shoe_pitch).round().max(8.0) as usize;
            let mut gear = Vec::new();
            for t in 0..teeth {
                let a0 = 2.0 * PI * t as f64 / teeth as f64;
                let da = 2.0 * PI / teeth as f64;
                let (ro, ri) = (r_s + 0.03 * s, r_s - 0.07 * s);
                for (f, rad) in [(0.0, ri), (0.25, ro), (0.5, ro), (0.75, ri)] {
                    let a = a0 + da * f;
                    gear.push([rad * a.cos(), rad * a.sin()]);
                }
            }
            sp.add(DARK, side_prism(k, &gear, -0.05 * s, 0.1 * s)?);
            let hub = side * -1.0; // inboard direction
            sp.add(TRACK, pin_y(k, 0.0, 0.0, -0.09 * s, 0.18 * s, r_s * 0.55)?);
            let _ = hub;
            for b in 0..10 {
                let a = 2.0 * PI * b as f64 / 10.0;
                let (x, z) = (r_s * 0.42 * a.cos(), r_s * 0.42 * a.sin());
                sp.add(DARK, pin_y(k, x, z, -0.1 * s, 0.2 * s, 0.018 * s)?);
            }
        }
        ctx.push(sp)?;

        // Idler: flanged wheel riding on the rails.
        let r_i = g.r_p - g.rail;
        let mut id = NodeBuilder::new("idler", Some(0), [g.xc, yc, g.r], spin(drive, r_i));
        {
            let k = &mut *ctx.k;
            id.add(
                TRACK,
                pin_y(
                    k,
                    0.0,
                    0.0,
                    -link_gap / 2.0 - link_w,
                    link_gap + 2.0 * link_w,
                    r_i,
                )?,
            );
            id.add(
                TRACK,
                pin_y(k, 0.0, 0.0, -0.04 * s, 0.08 * s, r_i + 0.04 * s)?,
            );
            id.add(
                DARK,
                pin_y(
                    k,
                    0.0,
                    0.0,
                    -link_gap / 2.0 - link_w - 0.02 * s,
                    link_gap + 2.0 * link_w + 0.04 * s,
                    r_i * 0.35,
                )?,
            );
        }
        ctx.push(id)?;

        // Rollers: one mesh, copied.
        let roller_mesh = |ctx: &mut Ctx<K>, radius: f64| -> BuildResult<vs_scene::MeshData> {
            let k = &mut *ctx.k;
            let w = link_gap + 2.0 * link_w;
            let a = pin_y(k, 0.0, 0.0, -w / 2.0, w, radius)?;
            let mut m = ctx.mesh(a)?;
            let k = &mut *ctx.k;
            let flange = pin_y(k, 0.0, 0.0, -0.035 * s, 0.07 * s, radius + 0.03 * s)?;
            let f = ctx.mesh(flange)?;
            let base = m.positions.len() as u32;
            m.positions.extend(f.positions);
            m.normals.extend(f.normals);
            m.indices.extend(f.indices.iter().map(|i| i + base));
            Ok(m)
        };
        let r_b = 0.11 * s;
        let bottom = roller_mesh(ctx, r_b)?;
        let x0 = -g.xc + g.r_p * 0.9;
        let x1 = g.xc - g.r_p * 0.9;
        for j in 0..n_bottom {
            let x = x0 + (x1 - x0) * (j as f64 + 0.5) / n_bottom as f64;
            let mut n = NodeBuilder::new(
                "roller",
                Some(0),
                [x, yc, g.t_s + g.rail + r_b],
                spin(drive, r_b),
            );
            n.add_mesh(TRACK, bottom.clone());
            ctx.push(n)?;
        }
        let r_c = 0.085 * s;
        let carrier = roller_mesh(ctx, r_c)?;
        for j in 0..n_carrier {
            let x = -g.xc * 0.6 + 1.2 * g.xc * (j as f64 + 0.5) / n_carrier as f64;
            let mut n = NodeBuilder::new(
                "carrier_roller",
                Some(0),
                [x, yc, 2.0 * g.r - g.t_s - g.rail - r_c],
                spin(drive, r_c),
            );
            n.add_mesh(TRACK, carrier.clone());
            ctx.push(n)?;
        }
    }

    // ---- Shoes and links ------------------------------------------------------
    // One shoe, built once in its own frame (X along travel, Z outward from
    // the loop, origin on the pitch line), then copied round both loops.
    let pitch = p.shoe_pitch;
    let shoe = {
        let k = &mut *ctx.k;
        let (v0, v1) = (0.045 * s, 0.072 * s); // plate inner / outer face
        let mut profile = vec![[-pitch * 0.5, v0], [pitch * 0.5, v0], [pitch * 0.5, v1]];
        // Three grousers rising to the tip radius.
        for c in [0.32, 0.0, -0.32] {
            let u = c * pitch;
            profile.push([u + 0.07 * pitch, v1]);
            profile.push([u + 0.035 * pitch, g.t_s]);
            profile.push([u - 0.035 * pitch, g.t_s]);
            profile.push([u - 0.07 * pitch, v1]);
        }
        profile.push([-pitch * 0.5, v1]);
        let plate = side_prism(k, &profile, -p.shoe_width / 2.0, p.shoe_width)?;
        let mut m = ctx.mesh(plate)?;
        let mut add = |ctx: &mut Ctx<K>, mat_mesh: vs_scene::MeshData| {
            let base = m.positions.len() as u32;
            m.positions.extend(mat_mesh.positions);
            m.normals.extend(mat_mesh.normals);
            m.indices.extend(mat_mesh.indices.iter().map(|i| i + base));
            let _ = ctx;
        };
        // Link rails (rounded ends) either side of the centre.
        for y in [-link_gap / 2.0 - link_w, link_gap / 2.0] {
            let k = &mut *ctx.k;
            let mut outline = arc([pitch * 0.5, 0.0], g.rail, -PI / 2.0, PI / 2.0, 6);
            outline.extend(arc([-pitch * 0.5, 0.0], g.rail, PI / 2.0, 1.5 * PI, 6));
            let link = side_prism(k, &outline, y, link_w)?;
            let lm = ctx.mesh(link)?;
            add(ctx, lm);
        }
        // Bushing across at the leading pin.
        let k = &mut *ctx.k;
        let bush = pin_y(k, pitch * 0.5, 0.0, -link_gap / 2.0, link_gap, 0.035 * s)?;
        let bm = ctx.mesh(bush)?;
        add(ctx, bm);
        m
    };
    for (i, side) in [-1.0, 1.0].iter().enumerate() {
        let path = ctx.paths.len();
        let tp = TrackPath {
            points: loop_points(&g),
            y: (side * p.track_gauge / 2.0) as f32,
        };
        let len = tp.length();
        ctx.paths.push(tp);
        let n = (len as f64 / pitch).round().max(8.0) as usize;
        for j in 0..n {
            let mut nb = NodeBuilder::new(
                "shoe",
                Some(0),
                [0.0; 3],
                Joint::OnPath {
                    path,
                    drive: drives[i],
                    offset: len * j as f32 / n as f32,
                },
            );
            nb.add_mesh(TRACK, shoe.clone());
            ctx.push(nb)?;
        }
    }
    let _ = PAINT;
    Ok(())
}
