//! Front attachment: boom, stick, bucket with its linkage (side links and
//! H-link), the four hydraulic cylinders, steel lines and hoses.

use vs_kernel::Kernel;
use vs_scene::{Anchor, Joint};

use super::{Layout, Params, BUCKET, CHROME, CYLINDER, DARK, HOSE, LENS, PAINT, STEEL, TRACK};
use crate::builder::{
    ball, block_at, pin_y, side_prism, soften, thick_path, tube, BuildError, BuildResult, Ctx,
    NodeBuilder,
};
use crate::details::{hose, hydraulic_cylinder, work_light, CylinderSpec};

fn f32s(v: [f64; 3]) -> [f32; 3] {
    v.map(|x| x as f32)
}

/// Point offset from a polyline vertex along its (mitred) normal, used to
/// run steel lines along the top of the boom.
fn offset_point(path: &[[f64; 2]], i: usize, dist: f64) -> [f64; 2] {
    let dir = |a: [f64; 2], b: [f64; 2]| {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l = (dx * dx + dy * dy).sqrt();
        [dx / l, dy / l]
    };
    let n = path.len();
    let d = if i == 0 {
        dir(path[0], path[1])
    } else if i == n - 1 {
        dir(path[n - 2], path[n - 1])
    } else {
        let (a, b) = (dir(path[i - 1], path[i]), dir(path[i], path[i + 1]));
        let m = [a[0] + b[0], a[1] + b[1]];
        let l = (m[0] * m[0] + m[1] * m[1]).sqrt();
        let m = [m[0] / l, m[1] / l];
        let cos = m[0] * a[0] + m[1] * a[1];
        return [
            path[i][0] - m[1] * dist / cos,
            path[i][1] + m[0] * dist / cos,
        ];
    };
    [path[i][0] - d[1] * dist, path[i][1] + d[0] * dist]
}

fn lerp2(a: [f64; 2], b: [f64; 2], t: f64) -> [f64; 2] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

/// Side profile of a general-purpose bucket (pin at the origin, metres):
/// upper lip of the mouth, top plate past the pin bosses, the deep back
/// wrap, the floor and the cutting edge. Depth from the mouth line to the
/// back is about 0.7 of the tip radius, as on real 1 m³-class buckets.
/// How far the teeth stick out past the cutting edge (x scale).
const TOOTH: f64 = 0.24;

pub(crate) fn bucket_profile(br: f64, s: f64) -> Vec<[f64; 2]> {
    // Cutting edge distance: tip radius minus the teeth.
    let e = br - TOOTH * s;
    [
        [0.2, -0.18],
        [0.18, 0.2],
        [0.24, 0.48],
        [0.48, 0.71],
        [0.80, 0.65],
        [0.98, 0.42],
        [1.0, 0.04],
    ]
    .iter()
    .map(|&[u, v]| [u * e, v * e])
    .collect()
}

pub(crate) fn build<K: Kernel>(
    ctx: &mut Ctx<K>,
    p: &Params,
    l: &Layout,
    swing: usize,
) -> BuildResult<()> {
    let s = l.s;
    let bw = l.boom_w;
    let bl = p.boom_length;
    let sl = p.stick_length;
    // The stick's top end is a fork whose cheek plates straddle the boom
    // nose, so the stick is wider than the boom.
    let cheek = 0.07 * s;
    let sw = bw + 2.0 * (0.012 * s + cheek);
    let br = p.bucket_radius;

    // ---- Boom -------------------------------------------------------------
    let boom_path = [[0.0, 0.0], [bl * 0.48, bl * 0.16], [bl, 0.0]];
    let half = [0.38 * s, 0.24 * s];
    let h_at = |frac: f64| half[0] + (half[1] - half[0]) * frac;
    let mut boom = NodeBuilder::new(
        "boom",
        Some(swing),
        l.foot,
        Joint::Revolute {
            axis: [0.0, 1.0, 0.0],
            // Cylinders stop before the boom meets the base lugs.
            min: -1.05,
            max: 0.22,
            default: -0.55,
        },
    );
    // Where the lift cylinders and the stick cylinder attach.
    let u_cyl = 0.36 * bl;
    let v_center = 0.16 * bl * u_cyl / (0.48 * bl);
    let v_half = h_at(0.33);
    let lift_pin = [u_cyl, v_center - v_half - 0.1 * s];
    // High enough that the barrel clears the top plate at every angle.
    let stick_base = [u_cyl, v_center + v_half + 0.27 * s];
    // Cylinder barrel radii: their base lugs stand clear of the barrel.
    let (r_stick, r_bucket) = (0.105 * s, 0.085 * s);
    let lug_t = 0.04 * s;
    let stick_lug_in = r_stick * 1.12;
    // One line each side on the top plate (outboard of the stick-cylinder
    // lugs), one each side along the top of the side plates.
    let line_outer = bw / 2.0 - 0.025 * s;
    let line_side = bw / 2.0 + 0.019 * s;
    let line_ys = [-line_outer, -line_side, line_side, line_outer];
    let clamp_y = line_outer;
    let _ = stick_lug_in + lug_t;
    // Steel lines: start just past the foot, over the knee, end before the tip.
    let line_pts = {
        let d = 0.035 * s;
        let a = offset_point(&boom_path, 0, h_at(0.0) + d);
        let k_ = offset_point(&boom_path, 1, h_at(0.5) + d);
        let e = offset_point(&boom_path, 2, h_at(1.0) + d);
        [lerp2(a, k_, 0.12), k_, lerp2(e, k_, 0.08)]
    };
    // Side lines run along the side plates just under the top edge, and end
    // well before the nose, outside the stick fork's swing.
    let line_pts_side = {
        let d = -0.06 * s;
        let a = offset_point(&boom_path, 0, h_at(0.0) + d);
        let k_ = offset_point(&boom_path, 1, h_at(0.5) + d);
        let e = offset_point(&boom_path, 2, h_at(1.0) + d);
        [lerp2(a, k_, 0.12), k_, lerp2(e, k_, 0.55)]
    };
    let pts_for = |y: f64| {
        if (y.abs() - line_side).abs() < 1e-9 {
            line_pts_side
        } else {
            line_pts
        }
    };
    {
        let k = &mut *ctx.k;
        let shell = side_prism(k, &thick_path(&boom_path, half, 12), -bw / 2.0, bw)?;
        boom.add(PAINT, soften(k, shell, 0.03 * s));
        boom.add(PAINT, pin_y(k, 0.0, 0.0, -bw / 2.0, bw, 0.21 * s)?);
        boom.add(PAINT, pin_y(k, bl, 0.0, -bw / 2.0, bw, 0.17 * s)?);
        boom.add(
            STEEL,
            pin_y(k, bl, 0.0, -bw / 2.0 - 0.08 * s, bw + 0.16 * s, 0.07 * s)?,
        );
        // Lift-cylinder rod lugs under the boom: a cross boss and two hangers.
        let span = l.lift_offset + 0.13 * s;
        boom.add(
            PAINT,
            pin_y(k, lift_pin[0], lift_pin[1], -span, 2.0 * span, 0.1 * s)?,
        );
        boom.add(
            STEEL,
            pin_y(
                k,
                lift_pin[0],
                lift_pin[1],
                -span - 0.04 * s,
                2.0 * span + 0.08 * s,
                0.05 * s,
            )?,
        );
        for y in [-bw / 2.0 + 0.04 * s, bw / 2.0 - 0.04 * s] {
            let hanger = [
                [lift_pin[0] - 0.32 * s, lift_pin[1] + 0.22 * s],
                [lift_pin[0] + 0.32 * s, lift_pin[1] + 0.22 * s],
                [lift_pin[0] + 0.1 * s, lift_pin[1]],
                [lift_pin[0] - 0.1 * s, lift_pin[1]],
            ];
            boom.add(PAINT, side_prism(k, &hanger, y - 0.03 * s, 0.06 * s)?);
        }
        // Stick-cylinder base lugs on top.
        for y in [-(stick_lug_in + lug_t), stick_lug_in] {
            // From inside the top plate up to the pin (welded on).
            let foot_z = v_center + v_half - 0.03 * s;
            let lug = [
                [stick_base[0] - 0.4 * s, foot_z],
                [stick_base[0] + 0.4 * s, foot_z],
                [stick_base[0] + 0.12 * s, stick_base[1] + 0.06 * s],
                [stick_base[0] - 0.12 * s, stick_base[1] + 0.06 * s],
            ];
            let lg = side_prism(k, &lug, y, lug_t)?;
            boom.add(PAINT, soften(k, lg, 0.01 * s));
        }
        boom.add(
            STEEL,
            pin_y(
                k,
                stick_base[0],
                stick_base[1],
                -(stick_lug_in + lug_t + 0.01 * s),
                2.0 * (stick_lug_in + lug_t + 0.01 * s),
                0.05 * s,
            )?,
        );
        // Steel lines with clamps.
        for &y in &line_ys {
            let line_pts = pts_for(y);
            for w in line_pts.windows(2) {
                boom.add(
                    STEEL,
                    tube(k, [w[0][0], y, w[0][1]], [w[1][0], y, w[1][1]], 0.018 * s)?,
                );
            }
            boom.add(
                STEEL,
                ball(k, [line_pts[1][0], y, line_pts[1][1]], 0.018 * s)?,
            );
        }
        for (seg, t) in [(0usize, 0.35), (0, 0.8), (1, 0.3), (1, 0.75)] {
            let c = lerp2(line_pts[seg], line_pts[seg + 1], t);
            let ang = (line_pts[seg + 1][1] - line_pts[seg][1])
                .atan2(line_pts[seg + 1][0] - line_pts[seg][0]);
            for side in [-1.0, 1.0] {
                let yc = side * clamp_y;
                let _ = ang;
                // Clamp block just wide enough for its two lines.
                let cw = 0.06 * s;
                let cb = block_at(k, [c[0], yc, c[1]], [0.05 * s, cw, 0.045 * s], 0.0)?;
                boom.add(DARK, soften(k, cb, 0.008 * s));
            }
        }
        // Boom work light on the left side.
        let lp = lerp2(boom_path[0], boom_path[1], 0.55);
        work_light(
            k,
            &mut boom,
            DARK,
            LENS,
            [lp[0], bw / 2.0 + 0.12, lp[1] + 0.1 * s],
            0.0,
            0.16,
            [lp[0], bw / 2.0, lp[1] + 0.1 * s - 0.16 * 0.42],
        )?;
        boom.add(
            DARK,
            block_at(
                k,
                [lp[0], bw / 2.0 + 0.03, lp[1] + 0.1 * s],
                [0.06, 0.08, 0.06],
                0.0,
            )?,
        );
    }
    let boom = ctx.push(boom)?;

    // ---- Stick ------------------------------------------------------------
    let tail = [-0.62 * s, -0.3 * s];
    let link_pin = [sl - 0.4 * s, 0.1 * s];
    // (Far enough from the links that the cylinder can open its whole stroke.)
    let bucket_cyl_base = [(0.62 * s).min(link_pin[0] - 1.84 * s), 0.36 * s];
    let mut stick = NodeBuilder::new(
        "stick",
        Some(boom),
        [bl, 0.0, 0.0],
        Joint::Revolute {
            axis: [0.0, 1.0, 0.0],
            // The rod eye stops short of the boom nose.
            min: 0.72,
            max: 2.65,
            default: 1.75,
        },
    );
    {
        let k = &mut *ctx.k;
        // Fork cheeks from the tail past the boom pin, then the box section.
        // The box starts beyond the boom nose's reach (nose radius ~0.24 s).
        let fork_end = 0.62 * s;
        let fork = thick_path(
            &[tail, [0.0, 0.0], [fork_end, 0.0]],
            [0.22 * s, 0.2 * s],
            12,
        );
        for y in [-sw / 2.0, sw / 2.0 - cheek] {
            let c = side_prism(k, &fork, y, cheek)?;
            stick.add(PAINT, soften(k, c, 0.012 * s));
            // Bosses round the boom pin and the tail pin, on each cheek.
            for (c, r) in [([0.0, 0.0], 0.16 * s), (tail, 0.13 * s)] {
                let y0 = if y < 0.0 {
                    -sw / 2.0 - 0.02 * s
                } else {
                    sw / 2.0 - cheek
                };
                stick.add(PAINT, pin_y(k, c[0], c[1], y0, cheek + 0.02 * s, r)?);
            }
        }
        let shell = side_prism(
            k,
            &thick_path(
                &[[fork_end - 0.08 * s, 0.0], [sl, 0.0]],
                [0.2 * s, 0.16 * s],
                12,
            ),
            -sw / 2.0,
            sw,
        )?;
        stick.add(PAINT, soften(k, shell, 0.025 * s));
        stick.add(
            PAINT,
            pin_y(k, sl, 0.0, -sw / 2.0 - 0.02 * s, sw + 0.04 * s, 0.13 * s)?,
        );
        stick.add(
            STEEL,
            pin_y(
                k,
                tail[0],
                tail[1],
                -sw / 2.0 - 0.06 * s,
                sw + 0.12 * s,
                0.055 * s,
            )?,
        );
        stick.add(
            STEEL,
            pin_y(k, sl, 0.0, -sw / 2.0 - 0.16 * s, sw + 0.32 * s, 0.06 * s)?,
        );
        // Link pin boss and bucket-cylinder base lugs.
        stick.add(
            PAINT,
            pin_y(
                k,
                link_pin[0],
                link_pin[1],
                -sw / 2.0 - 0.02 * s,
                sw + 0.04 * s,
                0.1 * s,
            )?,
        );
        stick.add(
            STEEL,
            pin_y(
                k,
                link_pin[0],
                link_pin[1],
                -sw / 2.0 - 0.2 * s,
                sw + 0.4 * s,
                0.045 * s,
            )?,
        );
        let bucket_lug_in = r_bucket * 1.12;
        for y in [-(bucket_lug_in + lug_t), bucket_lug_in] {
            let lug = [
                [bucket_cyl_base[0] - 0.3 * s, 0.14 * s],
                [bucket_cyl_base[0] + 0.3 * s, 0.14 * s],
                [bucket_cyl_base[0] + 0.1 * s, bucket_cyl_base[1] + 0.06 * s],
                [bucket_cyl_base[0] - 0.1 * s, bucket_cyl_base[1] + 0.06 * s],
            ];
            stick.add(PAINT, side_prism(k, &lug, y, lug_t)?);
        }
        stick.add(
            STEEL,
            pin_y(
                k,
                bucket_cyl_base[0],
                bucket_cyl_base[1],
                -(bucket_lug_in + lug_t + 0.01 * s),
                2.0 * (bucket_lug_in + lug_t + 0.01 * s),
                0.045 * s,
            )?,
        );
        // Wear strips along the stick's back.
        stick.add(
            STEEL,
            block_at(
                k,
                [sl * 0.55, 0.0, -0.165 * s],
                [sl * 0.6, sw * 0.6, 0.012 * s],
                0.0,
            )?,
        );
    }
    let stick = ctx.push(stick)?;

    // ---- Bucket -------------------------------------------------------------
    // Bucket side profile, pin at the origin, from the upper lip of the
    // mouth round the top plate and back to the cutting edge.
    let wrap = bucket_profile(br, s);
    let n_w = wrap.len();
    let b_pin = [0.02 * br, 0.3 * br];
    let bwid = p.bucket_width;
    let mut bucket = NodeBuilder::new(
        "bucket",
        Some(stick),
        [sl, 0.0, 0.0],
        Joint::Revolute {
            axis: [0.0, 1.0, 0.0],
            // Full curl stops before the H-link meets the stick.
            min: -0.6,
            max: 2.1,
            default: 0.75,
        },
    );
    {
        let k = &mut *ctx.k;
        let shell = side_prism(
            k,
            &thick_path(&wrap, [0.025 * s, 0.03 * s], 4),
            -bwid / 2.0,
            bwid,
        )?;
        bucket.add(BUCKET, soften(k, shell, 0.012 * s));
        // Side plates fill the profile; the mouth is the chord from the
        // cutting edge back to the upper lip.
        let side = wrap.clone();
        let t = 0.035 * s;
        for y in [-bwid / 2.0 - t, bwid / 2.0] {
            let pl = side_prism(k, &side, y, t)?;
            bucket.add(BUCKET, soften(k, pl, 0.008 * s));
        }
        // Side cutters (wear plates) at the front of each side.
        let e = br - TOOTH * s;
        let cutter = [
            [0.74 * e, 0.0],
            [1.0 * e, 0.04 * e],
            [0.99 * e, 0.34 * e],
            [0.84 * e, 0.3 * e],
        ];
        for y in [-bwid / 2.0 - t - 0.03 * s, bwid / 2.0 + t] {
            bucket.add(TRACK, side_prism(k, &cutter, y, 0.03 * s)?);
        }
        // Heavy lip along the cutting edge.
        let lip = thick_path(&[wrap[n_w - 2], wrap[n_w - 1]], [0.045 * s, 0.05 * s], 4);
        bucket.add(BUCKET, side_prism(k, &lip, -bwid / 2.0, bwid)?);
        // Ears (pin and link lugs) straddle the stick nose; H-link and side
        // links sit further out, side by side on their pins.
        // Ears: plates spanning the bucket pin and the H-link pin.
        // They end welded onto the top plate's outer face: the end cap
        // sinks part way into the plate, never out into the bowl.
        let shell_half = 0.025 * s;
        let q = lerp2(wrap[2], wrap[3], 0.3);
        let ear_end = offset_point(&[wrap[2], q, wrap[3]], 1, 0.12 * s - 0.3 * shell_half);
        for y in [-sw / 2.0 - 0.07 * s, sw / 2.0 + 0.01 * s] {
            let ear = thick_path(&[[0.0, 0.0], b_pin, ear_end], [0.17 * s, 0.12 * s], 8);
            let e = side_prism(k, &ear, y, 0.06 * s)?;
            bucket.add(BUCKET, soften(k, e, 0.01 * s));
        }
        bucket.add(
            STEEL,
            pin_y(
                k,
                b_pin[0],
                b_pin[1],
                -sw / 2.0 - 0.18 * s,
                sw + 0.36 * s,
                0.055 * s,
            )?,
        );
        // Teeth: adapters welded to the lip, replaceable tips.
        let edge = wrap[n_w - 1];
        let prev = wrap[n_w - 2];
        let (tx, tz) = (edge[0] - prev[0], edge[1] - prev[1]);
        let tl = (tx * tx + tz * tz).sqrt();
        let (tx, tz) = (tx / tl, tz / tl);
        let (nx, nz) = (-tz, tx);
        let teeth = ((bwid / (0.3 * s)).round() as usize).max(3);
        for i in 0..teeth {
            let y = -bwid / 2.0 + bwid * (i as f64 + 0.5) / teeth as f64;
            let at = |a: f64, n: f64| [edge[0] + tx * a + nx * n, edge[1] + tz * a + nz * n];
            let adapter = [
                at(-0.08 * s, -0.07 * s),
                at(0.12 * s, -0.045 * s),
                at(0.12 * s, 0.045 * s),
                at(-0.08 * s, 0.07 * s),
            ];
            bucket.add(TRACK, side_prism(k, &adapter, y - 0.055 * s, 0.11 * s)?);
            let tip = [
                at(0.11 * s, -0.05 * s),
                at(TOOTH * s, -0.012 * s),
                at(TOOTH * s, 0.012 * s),
                at(0.11 * s, 0.05 * s),
            ];
            bucket.add(DARK, side_prism(k, &tip, y - 0.048 * s, 0.096 * s)?);
        }
        // Reinforcing straps across the back.
        for y in [-bwid * 0.28, bwid * 0.28] {
            // On the outer face: half sunk into the shell, never through it
            // into the bowl.
            let back = &wrap[2..n_w - 1];
            let path: Vec<[f64; 2]> = (0..back.len())
                .map(|i| offset_point(back, i, 0.035 * s))
                .collect();
            let strap = thick_path(&path, [0.035 * s, 0.035 * s], 2);
            bucket.add(BUCKET, side_prism(k, &strap, y - 0.05 * s, 0.1 * s)?);
        }
    }
    let bucket = ctx.push(bucket)?;

    // ---- Linkage: side links (stick → C) and H-link (bucket → C) ------------
    let l1 = 0.55 * s;
    let l2 = 0.62 * s;
    let link_node = |flip: bool| {
        let mut n = NodeBuilder::new(
            "side_links",
            Some(stick),
            [link_pin[0], 0.0, link_pin[1]],
            Joint::Reach {
                target: bucket,
                point: [b_pin[0] as f32, 0.0, b_pin[1] as f32],
                length: l1 as f32,
                reach: l2 as f32,
                flip,
            },
        );
        n.node.surfaces.clear();
        n
    };
    // Pick the solution that puts C on the outer (+Z) side of the stick.
    let flip = {
        let mut scene = ctx.scene_so_far();
        scene.nodes.push(link_node(false).node);
        let w = scene.world_transforms(&scene.default_pose());
        let c = w[w.len() - 1].transform_point3(glam::Vec3::new(l1 as f32, 0.0, 0.0));
        let c_in_stick = w[stick].inverse().transform_point3(c);
        c_in_stick.z < link_pin[1] as f32
    };
    let mut links = link_node(flip);
    {
        let k = &mut *ctx.k;
        for y in [-sw / 2.0 - 0.19 * s, sw / 2.0 + 0.14 * s] {
            let bar = thick_path(&[[0.0, 0.0], [l1, 0.0]], [0.09 * s, 0.09 * s], 8);
            let b = side_prism(k, &bar, y, 0.05 * s)?;
            links.add(PAINT, soften(k, b, 0.01 * s));
        }
        links.add(
            STEEL,
            pin_y(k, l1, 0.0, -sw / 2.0 - 0.2 * s, sw + 0.4 * s, 0.05 * s)?,
        );
    }
    let links = ctx.push(links)?;
    let mut hlink = NodeBuilder::new(
        "h_link",
        Some(bucket),
        [b_pin[0], 0.0, b_pin[1]],
        Joint::AimY {
            target: links,
            point: [l1 as f32, 0.0, 0.0],
        },
    );
    {
        let k = &mut *ctx.k;
        for y in [-sw / 2.0 - 0.13 * s, sw / 2.0 + 0.08 * s] {
            let bar = thick_path(&[[0.0, 0.0], [l2, 0.0]], [0.1 * s, 0.1 * s], 8);
            let b = side_prism(k, &bar, y, 0.05 * s)?;
            hlink.add(PAINT, soften(k, b, 0.01 * s));
        }
        hlink.add(
            PAINT,
            pin_y(
                k,
                l2 * 0.5,
                0.0,
                -sw / 2.0 - 0.13 * s,
                sw + 0.26 * s,
                0.07 * s,
            )?,
        );
    }
    ctx.push(hlink)?;

    // ---- Hydraulic cylinders ------------------------------------------------
    let foot = l.foot;
    let cyl = |name, a, b, drivers: Vec<usize>, radius| CylinderSpec {
        name,
        a,
        b,
        drivers,
        radius,
        trunnion: None,
        barrel_material: CYLINDER,
        rod_material: CHROME,
        fitting_material: STEEL,
    };
    let mut lift = Vec::new();
    for (name, side) in [("boom_cylinder_r", -1.0), ("boom_cylinder_l", 1.0)] {
        let c = hydraulic_cylinder(
            ctx,
            cyl(
                name,
                (
                    swing,
                    [
                        foot[0] + 0.66 * s,
                        foot[1] + side * l.lift_offset,
                        l.deck_h + 0.13 * s,
                    ],
                ),
                (boom, [lift_pin[0], side * l.lift_offset, lift_pin[1]]),
                vec![boom],
                0.1 * s,
            ),
        )?;
        lift.push((c, side));
    }
    let stick_cyl = hydraulic_cylinder(
        ctx,
        cyl(
            "stick_cylinder",
            (boom, [stick_base[0], 0.0, stick_base[1]]),
            (stick, [tail[0], 0.0, tail[1]]),
            vec![stick],
            r_stick,
        ),
    )?;
    let bucket_cyl = hydraulic_cylinder(
        ctx,
        cyl(
            "bucket_cylinder",
            (stick, [bucket_cyl_base[0], 0.0, bucket_cyl_base[1]]),
            (links, [l1, 0.0, 0.0]),
            vec![bucket],
            r_bucket,
        ),
    )?;
    for (name, c) in [
        ("stick_cylinder", &stick_cyl),
        ("bucket_cylinder", &bucket_cyl),
    ]
    .into_iter()
    .chain(lift.iter().map(|(c, _)| ("boom_cylinder", c)))
    {
        if c.stroke.1 > c.stroke.0 * 2.05 {
            return Err(BuildError::Param(format!(
                "{name}: stroke {:.2}..{:.2} m is longer than the cylinder can be; shorten the joint range or move its pins",
                c.stroke.0, c.stroke.1
            )));
        }
    }

    // ---- Hoses ---------------------------------------------------------------
    let hr = (0.022 * s) as f32;
    let up = [0.0f32, 0.0, 1.0];
    let back = {
        let d = [
            boom_path[1][0] - boom_path[0][0],
            boom_path[1][1] - boom_path[0][1],
        ];
        let n = (d[0] * d[0] + d[1] * d[1]).sqrt();
        [(-d[0] / n) as f32, 0.0, (-d[1] / n) as f32]
    };
    let fwd = {
        let d = [
            boom_path[2][0] - boom_path[1][0],
            boom_path[2][1] - boom_path[1][1],
        ];
        let n = (d[0] * d[0] + d[1] * d[1]).sqrt();
        [(d[0] / n) as f32, 0.0, (d[1] / n) as f32]
    };
    // Hood front, behind the boom → start of each boom line, looping over
    // the boom foot and the plates beside it.
    for (i, &y) in line_ys.iter().enumerate() {
        hose(
            &mut ctx.hoses,
            format!("boom_foot_{i}"),
            Anchor {
                node: swing,
                point: f32s([l.x_eng - 0.004, foot[1] + y, l.deck_h + 0.8 * s]),
                dir: [0.6, 0.0, 0.8],
            },
            Anchor {
                node: boom,
                point: f32s([pts_for(y)[0][0], y, pts_for(y)[0][1]]),
                dir: back,
            },
            hr,
            HOSE,
        );
    }
    // Lift-cylinder ports → swing deck.
    for (c, side) in &lift {
        for (j, port) in c.ports.iter().enumerate() {
            hose(
                &mut ctx.hoses,
                format!("boom_cylinder_{side}_{j}"),
                port.clone(),
                Anchor {
                    node: swing,
                    point: f32s([
                        foot[0] + 0.25 * s + 0.15 * s * j as f64,
                        foot[1] + side * (l.lift_offset + 0.03 * s),
                        l.deck_h + 0.02,
                    ]),
                    dir: up,
                },
                hr * 0.9,
                HOSE,
            );
        }
    }
    // Stick-cylinder ports → inner boom lines.
    for (j, port) in stick_cyl.ports.iter().enumerate() {
        let t = if j == 0 { 0.3 } else { 0.75 };
        let pt = lerp2(line_pts_side[0], line_pts_side[1], t);
        let y = line_ys[1 + j];
        hose(
            &mut ctx.hoses,
            format!("stick_cylinder_{j}"),
            port.clone(),
            Anchor {
                node: boom,
                point: f32s([pt[0], y, pt[1] + 0.02 * s]),
                dir: up,
            },
            hr,
            HOSE,
        );
    }
    // End of the outer boom lines → bucket-cylinder ports, across the stick pin.
    for (j, port) in bucket_cyl.ports.iter().enumerate() {
        let y = if j == 0 { line_ys[0] } else { line_ys[3] };
        hose(
            &mut ctx.hoses,
            format!("bucket_cylinder_{j}"),
            Anchor {
                node: boom,
                point: f32s([line_pts[2][0], y, line_pts[2][1]]),
                // (Lifting off the plate, which falls away more slowly.)
                dir: glam::Vec3::new(fwd[0] - 0.5 * fwd[2], 0.0, fwd[2] + 0.5 * fwd[0])
                    .normalize()
                    .to_array(),
            },
            port.clone(),
            hr,
            HOSE,
        );
        if let Some(h) = ctx.hoses.last_mut() {
            // Long enough to pass round the nose with the stick curled.
            h.length = (2.3 * s) as f32;
        }
    }
    Ok(())
}
