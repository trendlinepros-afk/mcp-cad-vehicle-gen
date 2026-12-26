//! Undercarriage pieces: the crawler side frame and centre carbody of an
//! excavator, the track shoes (steel chain and rubber belt), and the wheel
//! parts (tyre, sprocket, idler, roller). Pure mesh, like
//! [`crate::generators`].

use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};
use vs_scene::MeshData;

use crate::custom::CrawlerTrack;
use crate::generators::{
    at, bevel_prism, brick, crect, fastener, grease_nipple, hex, lathe, mirrored, ngon, q_y, rcyl,
    revolve_loop, wrap, BoltStyle, Idler, Out, Sprocket, TrackRoller, Tread, Tyre,
};
use crate::profile;
use crate::smooth::{merge, place, sweep};

/// The undercarriage kinds, in the style of [`crate::generators::DOC`].
pub const DOC: &str = r#"UNDERCARRIAGE (details too; these two sit with their origin on the ground, x forward, z up, not on a surface):
- track_frame: one crawler side frame; origin on the ground under its middle, on the track's centre line. length (1.59, sprocket axle to idler axle), side left|right (which side of the machine: the final drive points inboard), sprocket_diameter (0.401 pitch), idler_diameter (0.33, where the track rides), roller_diameter (0.11), rollers (4), carrier_diameter (0.07), carriers (1), shoe_pitch (0.09), shoe_height (0.032, the track's lug or grouser tip above its pitch line), beam_width (0.2), beam_height (0.115), top_slope_deg (14, sheds mud), idler_width (0.18), roller_width (0.2), hub_clear (0.05 = half the sprocket's hub_width), guards (true). Box beam with a ridged top, roller guards with axle bosses, idler fork, final drive housing and its mount, carrier roller posts, adjuster cover with grease nipple. The wheels are your own spinning parts (sprocket, idler, track_roller details with spins_with) at the anchors: sprocket_axle (-length/2, 0, shoe_height + sprocket_diameter/2), idler_axle (length/2, 0, shoe_height + 0.26 x shoe_pitch + idler_diameter/2), roller_1.. (z = shoe_height + 0.26 x shoe_pitch + roller_diameter/2; x spread evenly from -length/2 + sprocket_diameter/2 + 0.35 x shoe_pitch + roller_diameter/2 + 0.012 to length/2 - 0.545 x idler_diameter - roller_diameter/2 - 0.012), carrier_1.. (x spread evenly along the length; z = the top run's inner face there - carrier_diameter/2, the inner face running from sprocket axle z + sprocket_diameter/2 - 0.26 x shoe_pitch to idler axle z + idler_diameter/2). The track on it: rear = sprocket axle [x, z], rear_radius = sprocket_diameter/2, front = idler axle, front_radius = idler_diameter/2 + 0.26 x shoe_pitch, grouser_height = shoe_height; its bottom run then lies on the ground. Roles frame, guard, housing, metal. {"kind":"track_frame","position":[0,0.625,0],"side":"left"}
- carbody: the centre frame between two track frames; origin on the ground under the slew centre. gauge (1.25, track centre to track centre), slew_height (0.5, top of the slew ring seat), ring_diameter (0.62), ring_bolts (24), body [length, width, height] (0.7, 0.6, 0.2), legs x|h, leg_reach (0.34, x where the legs meet the track frames), frame_width (0.2, the track frames' beam_width), frame_z [bottom, top] (0.19, 0.285: the track frames' beam, where the legs land), blade (true: lugs for a dozer blade), blade_pivot [x, z] (0.52, 0.21), blade_spacing (0.4, between the two arms), blade_cylinder [x, z] (0.43, 0.4), pin_diameter (0.03). Anchors: slew_centre (0, 0, slew_height), track_frame_l (0, gauge/2, 0), track_frame_r, blade_pin_l (blade_pivot x, blade_spacing/2, blade_pivot z), blade_pin_r, blade_cylinder_lug (blade_cylinder x, 0, z). Roles body, ring, lug, metal. {"kind":"carbody","gauge":1.25}
- Wheels for a rubber track (track "style":"rubber": a continuous belt, lugs outside, two rows of guide lugs inside): give track_roller and idler "groove": 0.36 x shoe_width (the guide lugs run in it), keep the sprocket's width under 0.2 x shoe_width and set its "tooth_height": 0.004. tyre: holes (8 hand holes in the disc). idler: holes (6 in the web)."#;

/// How a crawler track's shoes are made.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum TrackStyle {
    /// A steel chain: triple-grouser shoes bolted to links.
    #[default]
    Steel,
    /// The same chain with one tall grouser a shoe (dozers).
    SingleGrouser,
    /// A continuous rubber belt with moulded lugs outside and guide lugs
    /// inside (mini excavators, compact track loaders).
    Rubber,
}

// ---------------------------------------------------------------------------
// Mesh helpers

fn v2(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

fn quad(m: &mut MeshData, q: [Vec3; 4]) {
    let nrm = (q[1] - q[0])
        .cross(q[3] - q[0])
        .try_normalize()
        .or_else(|| (q[2] - q[1]).cross(q[3] - q[1]).try_normalize())
        .unwrap_or(Vec3::Z);
    let base = m.positions.len() as u32;
    for p in q {
        m.positions.push(p.to_array());
        m.normals.push(nrm.to_array());
    }
    m.indices
        .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
}

fn area(p: &[Vec2]) -> f32 {
    let n = p.len();
    (0..n).map(|i| p[i].perp_dot(p[(i + 1) % n])).sum::<f32>() * 0.5
}

/// Six times the volume a closed mesh encloses (negative: inside out).
fn volume6(m: &MeshData) -> f32 {
    m.indices
        .chunks_exact(3)
        .map(|t| {
            let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(m.positions[t[k] as usize]));
            a.dot(b.cross(c))
        })
        .sum()
}

/// Turn a closed mesh right side out.
pub(crate) fn outward(mut m: MeshData) -> MeshData {
    if volume6(&m) < 0.0 {
        for t in m.indices.chunks_exact_mut(3) {
            t.swap(1, 2);
        }
        for n in &mut m.normals {
            *n = [-n[0], -n[1], -n[2]];
        }
    }
    m
}

/// Mirror in the X-Z plane (y -> -y), keeping the faces outward.
fn mirror_y(mut m: MeshData) -> MeshData {
    for p in &mut m.positions {
        p[1] = -p[1];
    }
    for n in &mut m.normals {
        n[1] = -n[1];
    }
    for t in m.indices.chunks_exact_mut(3) {
        t.swap(1, 2);
    }
    m
}

/// Shade smoothly across edges flatter than `limit_deg`, keep the sharper
/// ones crisp. The mesh comes back with a corner per triangle corner.
pub(crate) fn auto_smooth(m: MeshData, limit_deg: f32) -> MeshData {
    let cos = limit_deg.to_radians().cos();
    let key = |p: [f32; 3]| p.map(|v| (v as f64 * 2e4).round() as i64);
    let tris: Vec<[Vec3; 3]> = m
        .indices
        .chunks_exact(3)
        .map(|t| [0, 1, 2].map(|k| Vec3::from(m.positions[t[k] as usize])))
        .collect();
    let face: Vec<Vec3> = tris
        .iter()
        .map(|t| (t[1] - t[0]).cross(t[2] - t[0]))
        .collect();
    let mut by_pos: HashMap<[i64; 3], Vec<usize>> = HashMap::new();
    for (i, t) in tris.iter().enumerate() {
        if face[i].length_squared() < 1e-16 {
            continue;
        }
        for p in t {
            by_pos.entry(key(p.to_array())).or_default().push(i);
        }
    }
    let mut out = MeshData::default();
    for (i, t) in tris.iter().enumerate() {
        if face[i].length_squared() < 1e-16 {
            continue;
        }
        let fi = face[i].normalize();
        for p in t {
            let mut n = Vec3::ZERO;
            for &j in &by_pos[&key(p.to_array())] {
                if face[j].normalize().dot(fi) >= cos {
                    n += face[j];
                }
            }
            out.positions.push(p.to_array());
            out.normals.push(n.normalize_or(fi).to_array());
        }
        let b = out.positions.len() as u32 - 3;
        out.indices.extend([b, b + 1, b + 2]);
    }
    out
}

/// A skin over sections of equal point counts, with flat caps on the first
/// and last (which must be convex). Flat-shaded; right side out.
fn loft(sections: &[Vec<Vec3>]) -> MeshData {
    let n = sections[0].len();
    let mut m = MeshData::default();
    for w in sections.windows(2) {
        for i in 0..n {
            let j = (i + 1) % n;
            quad(&mut m, [w[0][i], w[0][j], w[1][j], w[1][i]]);
        }
    }
    for (s, flip) in [(&sections[0], true), (&sections[sections.len() - 1], false)] {
        let c = s.iter().copied().sum::<Vec3>() / n as f32;
        let nrm =
            (s[1] - s[0]).cross(s[2] - s[0]).normalize_or(Vec3::Z) * if flip { -1.0 } else { 1.0 };
        let base = m.positions.len() as u32;
        m.positions.push(c.to_array());
        m.normals.push(nrm.to_array());
        for p in s.iter() {
            m.positions.push(p.to_array());
            m.normals.push(nrm.to_array());
        }
        for i in 0..n as u32 {
            let j = (i + 1) % n as u32;
            if flip {
                m.indices.extend([base, base + 1 + j, base + 1 + i]);
            } else {
                m.indices.extend([base, base + 1 + i, base + 1 + j]);
            }
        }
    }
    outward(m)
}

/// An outline in the X-Z plane (any shape without holes) run along Y from
/// `y0` to `y1`: flat-shaded sides and caps.
fn extrude_y(outline: &[Vec2], y0: f32, y1: f32) -> MeshData {
    let mut o = outline.to_vec();
    if area(&o) < 0.0 {
        o.reverse();
    }
    let n = o.len();
    let mut m = MeshData::default();
    let p = |v: Vec2, y: f32| Vec3::new(v.x, y, v.y);
    for i in 0..n {
        let j = (i + 1) % n;
        quad(&mut m, [p(o[i], y1), p(o[j], y1), p(o[j], y0), p(o[i], y0)]);
    }
    let tris = profile::triangulate(&o, &[]);
    for (y, ny) in [(y0, -1.0f32), (y1, 1.0)] {
        let base = m.positions.len() as u32;
        for v in &o {
            m.positions.push(p(*v, y).to_array());
            m.normals.push([0.0, ny, 0.0]);
        }
        for t in &tris {
            if ny < 0.0 {
                m.indices.extend([base + t[0], base + t[1], base + t[2]]);
            } else {
                m.indices.extend([base + t[0], base + t[2], base + t[1]]);
            }
        }
    }
    outward(m)
}

/// Turns a profile's (u, v, w) onto (x, z, -y): outlines in the X-Z plane,
/// thickness along Y.
fn q_side() -> Quat {
    Quat::from_rotation_x(FRAC_PI_2)
}

/// Turns (u, v, w) onto (y, z, x): outlines in the Y-Z plane, length
/// along X.
fn q_cross() -> Quat {
    Quat::from_axis_angle(Vec3::ONE.normalize(), TAU / 3.0)
}

/// A plate in the X-Z plane: outline (x, z) with holes, from `y0` to `y1`,
/// edges rounded by `edge`.
fn plate_xz(outline: &[Vec2], holes: &[Vec<Vec2>], y0: f32, y1: f32, edge: f32) -> MeshData {
    // The profile's v becomes z and its thickness -y: mirror the outline's
    // sense so the prism stays right side out.
    place(
        profile::prism(outline, holes, (y1 - y0).abs(), edge),
        q_side(),
        Vec3::new(0.0, (y0 + y1) * 0.5, 0.0),
    )
}

fn circle(c: Vec2, r: f32, n: usize) -> Vec<Vec2> {
    ngon(r, n, 0.0).into_iter().map(|p| p + c).collect()
}

/// Points on an arc about `c` from angle `a0` to `a1` (radians), ends
/// included.
fn arc(c: Vec2, r: f32, a0: f32, a1: f32, segs: usize) -> Vec<Vec2> {
    (0..=segs)
        .map(|k| c + Vec2::from_angle(a0 + (a1 - a0) * k as f32 / segs as f32) * r)
        .collect()
}

/// A lathe-turned piece about the Y axis through `c`, its profile's z
/// running toward +Y (`dir` 1) or -Y (-1).
fn lathe_y(profile: &[(f32, f32)], segs: usize, c: Vec3, dir: f32) -> MeshData {
    let q = if dir >= 0.0 {
        q_y()
    } else {
        q_y() * Quat::from_rotation_x(PI)
    };
    place(lathe(profile, segs), q, c)
}

/// Fasteners (as [`fastener`]) standing along +Y (`dir` 1) or -Y at `p`.
fn bolt_y(d: f32, style: BoltStyle, p: Vec3, dir: f32) -> MeshData {
    let q = if dir >= 0.0 {
        q_y()
    } else {
        q_y() * Quat::from_rotation_x(PI)
    };
    let mut m = MeshData::default();
    for (_, b) in fastener(d, style, false) {
        merge(&mut m, place(b, q, p));
    }
    m
}

// ---------------------------------------------------------------------------
// Track shoes

/// How far a track's lugs or grousers stand out from its pitch line: what
/// it rests on. Default 0.55 x pitch for steel, 0.36 x pitch for rubber.
pub fn tip_height(t: &CrawlerTrack) -> f64 {
    let p = t.shoe_pitch;
    match t.style {
        TrackStyle::Steel | TrackStyle::SingleGrouser => {
            t.grouser_height.unwrap_or(0.55 * p).max(0.3 * p)
        }
        TrackStyle::Rubber => t.grouser_height.unwrap_or(0.36 * p).max(0.25 * p),
    }
}

/// The steel shoe's side profile (x along travel, z out from the loop;
/// origin on the pitch line): plate with three grousers.
fn steel_profile(t: &CrawlerTrack) -> Vec<Vec2> {
    let pitch = t.shoe_pitch as f32;
    let tip = tip_height(t) as f32;
    let (v0, v1) = (0.24 * pitch, 0.38 * pitch);
    let mut p = vec![v2(-pitch * 0.5, v0), v2(pitch * 0.5, v0)];
    // The turned-down lip that reaches under the next shoe: an arc about
    // the joint, so no gap opens where the chain bends round a wheel.
    for (r, down) in [(0.255f32, true), (0.365, false)] {
        for k in 0..=3 {
            let u = if down { k } else { 3 - k } as f32 / 3.0;
            let a = FRAC_PI_2 - 0.5 * u;
            p.push(v2((0.5 + r * a.cos()) * pitch, r * a.sin() * pitch));
        }
    }
    p.push(v2(pitch * 0.5, v1));
    if t.style == TrackStyle::SingleGrouser {
        // One tall bar near the leading edge, a turned-down trailing edge.
        for (x, z) in [
            (0.4, v1),
            (0.345, 0.55 * (v1 + tip)),
            (0.335, tip),
            (0.265, tip),
            (0.255, 0.55 * (v1 + tip)),
            (0.2, v1),
            (-0.5, v1),
        ] {
            p.push(v2(x * pitch, z));
        }
        return p;
    }
    for c in [0.32f32, 0.0, -0.32] {
        let u = c * pitch;
        p.push(v2(u + 0.07 * pitch, v1));
        p.push(v2(u + 0.035 * pitch, tip));
        p.push(v2(u - 0.035 * pitch, tip));
        p.push(v2(u - 0.07 * pitch, v1));
    }
    p.push(v2(-pitch * 0.5, v1));
    p
}

/// Where the two link rails sit across a steel shoe: (inner gap, rail width).
fn link_rails(t: &CrawlerTrack) -> (f32, f32) {
    let (pitch, w) = (t.shoe_pitch as f32, t.shoe_width as f32);
    let link_w = 0.37 * pitch;
    let gap = (w * 0.42).max(0.95 * pitch).min(w - 2.0 * link_w - 0.01);
    (gap, link_w)
}

/// A steel shoe: the grouser plate, two links with their pin eyes, the
/// bushing and pin, four shoe bolts.
fn steel_shoe(t: &CrawlerTrack) -> MeshData {
    let (pitch, w) = (t.shoe_pitch as f32, t.shoe_width as f32);
    let mut m = extrude_y(&steel_profile(t), -w * 0.5, w * 0.5);
    let (gap, lw) = link_rails(t);
    let rail = 0.26 * pitch;
    // Links: an eye round each pin, waisted between, flat under the plate.
    let (c0, c1) = (v2(-pitch * 0.5, 0.0), v2(pitch * 0.5, 0.0));
    let mut outline = arc(c1, rail, -FRAC_PI_2, FRAC_PI_2, 6);
    outline.extend(arc(c0, rail, FRAC_PI_2, 1.5 * PI, 6));
    let bore = 0.1 * pitch;
    let holes = [circle(c0, bore, 8), circle(c1, bore, 8)];
    for y in [-gap * 0.5 - lw, gap * 0.5] {
        merge(&mut m, plate_xz(&outline, &holes, y, y + lw, 0.0));
    }
    // Bushing between the rails at the front joint, the pin through it.
    let bush = lathe(
        &[
            (0.0, -gap * 0.5 - 0.002),
            (0.18 * pitch, -gap * 0.5 - 0.002),
            (0.18 * pitch, gap * 0.5 + 0.002),
            (0.0, gap * 0.5 + 0.002),
        ],
        10,
    );
    merge(&mut m, place(bush, q_y(), Vec3::new(pitch * 0.5, 0.0, 0.0)));
    let half = gap * 0.5 + lw + 0.04 * pitch;
    for s in [1.0f32, -1.0] {
        let pin = lathe(
            &[
                (0.0, gap * 0.5 + lw - 0.003),
                (0.085 * pitch, gap * 0.5 + lw - 0.003),
                (0.085 * pitch, half),
                (0.0, half),
            ],
            8,
        );
        merge(
            &mut m,
            lathe_y_raw(pin, Vec3::new(pitch * 0.5, 0.0, 0.0), s),
        );
    }
    // Shoe bolts through the plate into the links.
    let v1 = 0.38 * pitch;
    for x in [-0.16 * pitch, 0.16 * pitch] {
        for y in [-(gap + lw) * 0.5, (gap + lw) * 0.5] {
            let head = hex(0.13 * pitch, -0.002, 0.07 * pitch, 0.0, 0.0);
            merge(&mut m, at(head, Vec3::new(x, y, v1)));
        }
    }
    m
}

fn lathe_y_raw(m: MeshData, c: Vec3, dir: f32) -> MeshData {
    let q = if dir >= 0.0 {
        q_y()
    } else {
        q_y() * Quat::from_rotation_x(PI)
    };
    place(m, q, c)
}

/// The rubber belt's levels from its pitch line: (inner face, outer face,
/// lug tip), z out from the loop.
fn belt_levels(t: &CrawlerTrack) -> (f32, f32, f32) {
    let pitch = t.shoe_pitch as f32;
    let tip = tip_height(t) as f32;
    (-0.26 * pitch, (0.12 * pitch).min(tip - 0.1 * pitch), tip)
}

/// How deep the belt's guide lugs stand in from its inner face, and where
/// their two rows run (centre and half width across the belt).
fn guide_lugs(t: &CrawlerTrack) -> (f32, f32, f32) {
    let (pitch, w) = (t.shoe_pitch as f32, t.shoe_width as f32);
    (0.3 * pitch, 0.144 * w, 0.03 * w)
}

/// One pitch of a rubber belt: the carcass (its ends rounded about the
/// joints, so the belt stays whole round the wheels), two staggered tread
/// bars outside, two guide lugs inside.
fn rubber_shoe(t: &CrawlerTrack) -> MeshData {
    let (pitch, w) = (t.shoe_pitch as f32, t.shoe_width as f32);
    let (zi, zo, tip) = belt_levels(t);
    let e = 0.14 * pitch;
    let cap = 6;
    let mut prof = vec![v2(-pitch * 0.5, zi), v2(pitch * 0.5, zi)];
    for k in 1..cap {
        let a = -FRAC_PI_2 + PI * k as f32 / cap as f32;
        let z = if a < 0.0 { -zi * a.sin() } else { zo * a.sin() };
        prof.push(v2(pitch * 0.5 + e * a.cos(), z));
    }
    prof.push(v2(pitch * 0.5, zo));
    prof.push(v2(-pitch * 0.5, zo));
    for k in 1..cap {
        let a = FRAC_PI_2 + PI * k as f32 / cap as f32;
        let z = if a.sin() < 0.0 {
            -zi * a.sin()
        } else {
            zo * a.sin()
        };
        prof.push(v2(-pitch * 0.5 + e * a.cos(), z));
    }
    let zm = (zi + zo) * 0.5;
    let c = 0.3 * (zo - zi);
    let section = |y: f32, k: f32| -> Vec<Vec3> {
        prof.iter()
            .map(|p| Vec3::new(p.x, y, zm + (p.y - zm) * k))
            .collect()
    };
    let carcass = loft(&[
        section(-w * 0.5, 0.5),
        section(-w * 0.5 + c, 1.0),
        section(w * 0.5 - c, 1.0),
        section(w * 0.5, 0.5),
    ]);
    let mut m = auto_smooth(carcass, 50.0);
    // Tread bars: from each edge to just past the middle, half a pitch
    // apart, one corner cut toward the other bar.
    let a = 0.17 * pitch;
    for s in [1.0f32, -1.0] {
        let xc = -0.25 * pitch * s;
        let (ye, yk, yc) = (-0.492 * w * s, 0.0, 0.07 * w * s);
        let outline = [
            v2(xc - a * s, ye),
            v2(xc + a * s, ye),
            v2(xc + a * s, yk),
            v2(xc + (a - 0.1 * pitch) * s, yc),
            v2(xc - a * s, yc),
        ];
        let h = tip - zo;
        // A broad foot moulded into the belt, the bar standing on it.
        let c = outline.iter().copied().sum::<Vec2>() / outline.len() as f32;
        let foot: Vec<Vec2> = outline
            .iter()
            .map(|p| v2(c.x + (p.x - c.x) * 1.32, p.y))
            .collect();
        merge(
            &mut m,
            bevel_prism(&foot, zo - 0.003, zo + 0.45 * h, 0.0, 0.3 * h),
        );
        merge(
            &mut m,
            bevel_prism(&outline, zo + 0.2 * h, tip, 0.0, 0.25 * h),
        );
    }
    // Guide lugs: two rows inside, either side of the sprocket.
    let (gh, gy, gw) = guide_lugs(t);
    for s in [1.0f32, -1.0] {
        let rect = |hx: f32, hy: f32, z: f32| -> Vec<Vec3> {
            vec![
                Vec3::new(-hx, gy * s - hy, z),
                Vec3::new(hx, gy * s - hy, z),
                Vec3::new(hx, gy * s + hy, z),
                Vec3::new(-hx, gy * s + hy, z),
            ]
        };
        merge(
            &mut m,
            loft(&[
                rect(0.27 * pitch, gw, zi + 0.003),
                rect(0.2 * pitch, 0.8 * gw, zi - 0.7 * gh),
                rect(0.11 * pitch, 0.55 * gw, zi - gh),
            ]),
        );
    }
    m
}

/// One track shoe in its own frame: X along travel, Y across, Z out from
/// the loop, origin on the pitch line.
pub fn shoe(t: &CrawlerTrack) -> MeshData {
    match t.style {
        TrackStyle::Steel | TrackStyle::SingleGrouser => steel_shoe(t),
        TrackStyle::Rubber => rubber_shoe(t),
    }
}

/// The game draws at most this many triangles a shoe.
pub const MAX_SHOE_TRIS: usize = 600;

/// One shoe for the game's drawn track: the studio's shoe, which is made
/// to fit the game's limit of 600 triangles.
pub fn shoe_export(t: &CrawlerTrack) -> MeshData {
    let m = shoe(t);
    debug_assert!(m.indices.len() / 3 <= MAX_SHOE_TRIS);
    m
}

// ---------------------------------------------------------------------------
// Wheels

/// A plain nut on its stud at the origin, along +Z.
fn wheel_nut(d: f32) -> MeshData {
    let mut m = hex(1.6 * d, -0.003, 0.9 * d, 0.0, 0.15 * d);
    merge(
        &mut m,
        lathe(
            &[
                (0.0, 0.8 * d),
                (0.5 * d, 0.8 * d),
                (0.5 * d, 1.3 * d),
                (0.0, 1.38 * d),
            ],
            6,
        ),
    );
    m
}

pub(crate) fn tyre(t: &Tyre, o: &mut Out) {
    if !t.dual {
        one_tyre(t, o, None);
        return;
    }
    // Disc to disc: each wheel's disc stands out beyond its own rim.
    let td = (0.016 * t.diameter as f32).max(0.007);
    let half = 0.58 * t.width as f32;
    for s in [1.0f32, -1.0] {
        let mut one = Out::default();
        one_tyre(t, &mut one, Some((-half + 0.5 * td - 0.0005, s > 0.0)));
        let q = if s > 0.0 {
            Quat::IDENTITY
        } else {
            Quat::from_rotation_z(PI)
        };
        for (role, m) in one.0 {
            o.add(&role, place(m, q, Vec3::Y * s * half));
        }
    }
}

/// One wheel. `pair`: where its disc sits (from the tyre's middle, toward
/// the outer face) and whether it carries the hub; none: a single wheel.
fn one_tyre(t: &Tyre, o: &mut Out, pair: Option<(f32, bool)>) {
    let dd = t.diameter as f32;
    let w = t.width as f32;
    let r_out = dd * 0.5;
    let rr = t
        .rim_diameter
        .map(|v| v as f32 * 0.5)
        // (Earthmover tyres have a tall sidewall on a small rim.)
        .unwrap_or(if t.tread == Tread::Rock { 0.46 } else { 0.55 } * r_out);
    let plain = t.tread == Tread::Rock && t.holes == 8;
    let n_holes = if plain { 0 } else { t.holes };
    let lug = t.tread == Tread::Lug;
    let hl = match t.tread {
        Tread::Lug => 0.042 * dd,
        Tread::Rib => 0.0,
        Tread::Drive => 0.021 * dd,
        Tread::Rock => 0.027 * dd,
    };
    let rc = r_out - hl;
    let rho = 0.15 * w;
    let s = 0.01 * dd;
    let segs = 36;
    // Carcass section: bead, a sidewall that bulges to the full width at
    // mid height and carries two raised bands, shoulder, crown.
    let r_bead = rr + 0.025 * dd;
    let r_sh = rc - rho;
    let zb = 0.36 * w;
    let zs = 0.47 * w;
    let band = 0.022 * w;
    let mut half = vec![v2(rr - s, zb), v2(r_bead, zb)];
    for (u, e) in [
        (0.1, 0.0),
        (0.13, 1.0),
        (0.2, 1.0),
        (0.23, 0.0),
        (0.5, 0.0),
        (0.74, 0.0),
        (0.77, 1.0),
        (0.84, 1.0),
        (0.87, 0.0),
        (1.0, 0.0),
    ] {
        let r = r_bead + (r_sh - r_bead) * u;
        let z = zb + (zs - zb) * u + (0.5 * w - (zb + zs) * 0.5) * (PI * u).sin() + band * e;
        half.push(v2(r, z));
    }
    for k in 1..=3 {
        let a = FRAC_PI_2 * (1.0 - k as f32 / 3.0);
        half.push(v2(r_sh + rho * a.cos(), zs - rho + rho * a.sin()));
    }
    if t.tread == Tread::Rib {
        // Road tread: grooves round the crown.
        let (gw, g) = (0.04 * w, 0.014 * dd);
        for zc in [0.25 * w, 0.09 * w] {
            half.extend([v2(rc, zc + gw * 0.5), v2(rc - g, zc), v2(rc, zc - gw * 0.5)]);
        }
    }
    // The inner side the same without the bands (nobody reads it).
    let mut section = half.clone();
    let band_r = |r: f32| {
        let u = (r - r_bead) / (r_sh - r_bead);
        (0.12..0.21).contains(&u) || (0.76..0.85).contains(&u)
    };
    section.extend(
        half.iter()
            .rev()
            .filter(|p| !band_r(p.x))
            .map(|p| v2(p.x, -p.y)),
    );
    let mut tyre = revolve_loop(&section, segs);
    if t.tread == Tread::Rock {
        // Moulded wall: a scuff ring of fine radial ribs and two arcs of
        // raised blocks where a maker puts words (none are written).
        let wall = |u: f32| {
            let r = r_bead + (r_sh - r_bead) * u;
            let z = zb + (zs - zb) * u + (0.5 * w - (zb + zs) * 0.5) * (PI * u).sin();
            (r, z)
        };
        let radial = |tyre: &mut MeshData, a: f32, half: f32, u0: f32, u1: f32, e: f32| {
            let ((r0, z0), (r1, z1)) = (wall(u0), wall(u1));
            let sect = |r: f32, z: f32| -> Vec<Vec3> {
                [
                    (-half, -0.004),
                    (half, -0.004),
                    (0.7 * half, e),
                    (-0.7 * half, e),
                ]
                .iter()
                .map(|&(x, h)| Vec3::new(r, x, z + h))
                .collect()
            };
            let m = loft(&[sect(r0, z0), sect(r1, z1)]);
            merge(tyre, place(m, Quat::from_rotation_z(a), Vec3::ZERO));
        };
        for k in 0..60 {
            radial(
                &mut tyre,
                TAU * k as f32 / 60.0,
                0.0022 * dd,
                0.62,
                0.73,
                0.0028 * dd,
            );
        }
        for start in [0.35f32, 0.35 + PI] {
            for k in 0..9 {
                if k == 5 {
                    continue;
                }
                radial(
                    &mut tyre,
                    start + 0.1 * k as f32,
                    0.012 * dd,
                    0.34,
                    0.5,
                    0.0024 * dd,
                );
            }
        }
    }
    let pitches = ((TAU * rc / (0.17 * dd)).round() as usize).max(8);
    let pl = TAU * rc / pitches as f32;
    if matches!(t.tread, Tread::Drive | Tread::Rock) {
        blocks(t.tread, &mut tyre, (dd, w), rc, hl, (zs, rho));
    } else if lug {
        // Chevron bars on the crown, each ending in a block that wraps the
        // shoulder (what the tread reads by from a distance).
        let lw = 0.4 * pl;
        let (v0, v1) = (0.03 * w, zs - rho - 0.01 * w);
        let seat = (0.3 * hl).max(0.004);
        let slant = (v1 - v0) * 24f32.to_radians().tan();
        for side in [1.0f32, -1.0] {
            let outline: Vec<Vec2> = [
                v2(0.0, v0),
                v2(lw, v0),
                v2(lw + slant, v1 + 0.02 * w),
                v2(slant, v1 + 0.02 * w),
            ]
            .iter()
            .map(|p| v2(p.x, p.y * side))
            .collect();
            let bar = bevel_prism(&outline, -seat, hl, 0.0, 0.3 * hl);
            // The shoulder block's section across the tyre (y across, z out).
            let sec = [
                v2(v1, -seat),
                v2(v1, hl),
                v2(zs - 0.3 * rho, 0.7 * hl),
                v2(zs + 0.012 * w, -0.55 * rho),
                v2(zs + 0.012 * w, -rho - 0.02 * dd),
                v2(zs - 0.05 * w, -rho - 0.02 * dd),
            ];
            let at_x = |x: f32, k: f32| -> Vec<Vec3> {
                sec.iter()
                    .map(|p| Vec3::new(x, p.x * side, p.y * if p.y > 0.0 { k } else { 1.0 }))
                    .collect()
            };
            let block = loft(&[at_x(slant, 1.0), at_x(slant + lw, 1.0)]);
            for k in 0..pitches {
                let phi0 = (k as f32 + if side > 0.0 { 0.0 } else { 0.5 }) * pl / rc;
                merge(&mut tyre, wrap(bar.clone(), rc, phi0));
                merge(&mut tyre, wrap(block.clone(), rc, phi0));
            }
        }
    } else {
        // Shoulder ribs: short blocks down the shoulder every pitch.
        let n = pitches;
        let lw = 0.5 * TAU * rc / n as f32;
        for side in [1.0f32, -1.0] {
            let sec = [
                v2(zs - rho, -0.004),
                v2(zs - 0.3 * rho, -0.1 * rho),
                v2(zs + 0.02 * w, -0.7 * rho),
                v2(zs + 0.015 * w, -rho - 0.02 * dd),
                v2(zs - 0.05 * w, -rho - 0.02 * dd),
            ];
            let at_x = |x: f32| -> Vec<Vec3> {
                sec.iter().map(|p| Vec3::new(x, p.x * side, p.y)).collect()
            };
            let block = loft(&[at_x(0.0), at_x(lw)]);
            for k in 0..n {
                let phi0 = TAU * k as f32 / n as f32;
                merge(&mut tyre, wrap(block.clone(), rc, phi0));
            }
        }
    }
    let q = q_y();
    o.add("tyre", place(tyre, q, Vec3::ZERO));
    // Rim: barrel under the beads with a drop centre, flanges beside them.
    let tb = (0.012 * dd).max(0.005);
    let ri = rr - tb;
    // The flanges press a little into the beads and end below the
    // sidewall's bulge.
    let fh = 0.021 * dd;
    let zf = zb - 0.002 + tb;
    let rim_poly = [
        v2(ri, -zf),
        v2(ri, zf),
        v2(rr + fh - 0.4 * tb, zf),
        v2(rr + fh, zf - 0.4 * tb),
        v2(rr + fh, zf - tb),
        v2(rr, zf - tb),
        v2(rr, -(zf - tb)),
        v2(rr + fh, -(zf - tb)),
        v2(rr + fh, -zf),
    ];
    let mut rim = revolve_loop(&rim_poly, segs);
    // The disc sits deep in the barrel on a dished ring.
    let zd = pair.map_or(0.1 * w, |d| d.0);
    let td = (0.016 * dd).max(0.007);
    let r_disc = 0.76 * ri;
    // (The disc's edge meets the dish's inner face; neither is buried.)
    let zr = (zd + 0.2 * (zf - zd)).max(-0.78 * zf);
    let dish_top = [
        v2(r_disc, zd + td * 0.5 + 0.002),
        v2(ri + 0.003, zr + 1.6 * td),
    ];
    let dish = [
        v2(r_disc, zd - td * 0.5 - 0.002),
        v2(ri + 0.003, zr),
        dish_top[1],
        dish_top[0],
    ];
    merge(&mut rim, revolve_loop(&dish, segs));
    // (An earthmover's hub is a planetary drive half as wide as the rim.)
    let rh = if t.tread == Tread::Rock { 0.5 } else { 0.3 } * rr;
    let r_holes = (rh + r_disc) * 0.5 + 0.03 * rr;
    let mut holes = Vec::new();
    if n_holes > 0 {
        let hr = (0.26 * (r_disc - rh)).min(0.6 * PI * r_holes / n_holes as f32);
        for k in 0..n_holes {
            let a = TAU * (k as f32 + 0.5) / n_holes as f32;
            // Rounded slots, longer round the wheel than across.
            holes.push(
                (0..8)
                    .map(|i| {
                        let b = TAU * i as f32 / 8.0;
                        let (er, ep) = (Vec2::from_angle(a), Vec2::from_angle(a).perp());
                        er * (r_holes + 0.8 * hr * b.cos()) + ep * (1.25 * hr * b.sin())
                    })
                    .collect::<Vec<Vec2>>(),
            );
        }
    }
    if t.tread == Tread::Rock {
        // The lock ring of a multi-piece rim: a split band in its groove.
        let (ra, rb) = (rr + fh + 0.002, rr + 0.35 * fh);
        merge(
            &mut rim,
            revolve_loop(
                &[
                    v2(rb, zf - 0.004),
                    v2(ra, zf - 0.004),
                    v2(ra + 0.006 * dd, zf + 0.006 * dd),
                    v2(ra - 0.002 * dd, zf + 0.012 * dd),
                    v2(rb, zf + 0.01 * dd),
                ],
                segs,
            ),
        );
    }
    let disc = profile::prism(&ngon(r_disc, segs, 0.0), &holes, td, 0.0);
    merge(&mut rim, at(disc, Vec3::new(0.0, 0.0, zd)));
    // Valve stem out of the dish.
    let rv = (0.006 * dd).max(0.004);
    let stem = lathe(
        &[
            (0.0, -0.003),
            (rv, -0.003),
            (rv, 0.035 * dd),
            (0.7 * rv, 0.04 * dd),
            (0.7 * rv, 0.055 * dd),
            (0.0, 0.055 * dd),
        ],
        6,
    );
    let av = TAU / t.holes.max(4) as f32;
    let mid = (dish_top[0] + dish_top[1]) * 0.5;
    let pv = (Vec2::from_angle(av) * mid.x).extend(mid.y);
    merge(
        &mut rim,
        place(
            stem,
            Quat::from_rotation_z(av) * Quat::from_rotation_y(-0.5),
            pv,
        ),
    );
    let carries = pair.is_none_or(|d| d.1);
    if !carries {
        // (The inner wheel of a pair: its disc is clamped by the outer's.)
        o.add("rim", place(rim, q, Vec3::ZERO));
        return;
    }
    // The nave the nuts sit on, pressed out of the disc.
    let face = zd + td * 0.5;
    let rn = rh + (r_holes - rh) * 0.45;
    merge(
        &mut rim,
        lathe(
            &[
                (0.0, face - 0.003),
                (rn, face - 0.003),
                (rn - 0.004 * dd, face + 0.006 * dd),
                (0.0, face + 0.006 * dd),
            ],
            20,
        ),
    );
    o.add("rim", place(rim, q, Vec3::ZERO));
    // Hub: the cap with its bolts, the wheel nuts round it. (On a pair
    // it stands out of the deep dish almost to the rim's edge.)
    let cap_face = if pair.is_some() {
        (0.55 * zf).max(face + 0.06 * dd)
    } else {
        face + 0.06 * dd
    };
    let mut hubm = lathe(
        &[
            (0.0, face + 0.006 * dd - 0.003),
            (rh, face + 0.006 * dd - 0.003),
            (rh, cap_face - 0.015 * dd),
            (0.9 * rh, cap_face),
            (0.0, cap_face),
        ],
        20,
    );
    let nc = if t.tread == Tread::Rock { 8 } else { 6 };
    let rc = if nc > 6 { 0.78 } else { 0.62 } * rh;
    let bc = if nc > 6 { 0.07 } else { 0.16 } * rh;
    for k in 0..nc {
        let p = (Vec2::from_angle(TAU * k as f32 / nc as f32) * rc).extend(cap_face);
        merge(&mut hubm, at(hex(bc, -0.002, 0.45 * bc, 0.0, 0.0), p));
    }
    merge(
        &mut hubm,
        at(
            hex(1.9 * bc, -0.002, 0.65 * bc, 0.0, 0.13 * bc),
            Vec3::new(0.0, 0.0, cap_face),
        ),
    );
    let dn = (0.02 * dd).min((rn - rh) * 0.42);
    let nut = if t.nuts > 10 {
        hex(1.6 * dn, -0.003, 0.9 * dn, 0.0, 0.15 * dn)
    } else {
        wheel_nut(dn)
    };
    for k in 0..t.nuts {
        let p = (Vec2::from_angle(TAU * k as f32 / t.nuts as f32) * (rh + rn) * 0.5)
            .extend(face + 0.006 * dd);
        merge(&mut hubm, at(nut.clone(), p));
    }
    o.add("hub", place(hubm, q, Vec3::ZERO));
}

/// Tread blocks bent onto the crown: a truck's drive tyre (four rows of
/// siped blocks, staggered, wide shoulder blocks) or an earthmover's rock
/// lugs (wide, deep, staggered across the middle), each shoulder block
/// running down over the edge.
fn blocks(
    kind: Tread,
    tyre: &mut MeshData,
    (dd, w): (f32, f32),
    rc: f32,
    hl: f32,
    (zs, rho): (f32, f32),
) {
    let seat = (0.3 * hl).max(0.004);
    let rock = kind == Tread::Rock;
    let n = ((TAU * rc / if rock { 0.118 * dd } else { 0.066 * dd }).round() as usize).max(16);
    let pl = TAU * rc / n as f32;
    let edge = zs - 0.85 * rho;
    // Rows: outline of one block (x round the wheel, y across), its offset.
    let mut rows: Vec<(Vec<Vec2>, f32)> = Vec::new();
    for s in [1.0f32, -1.0] {
        let turn = |p: &[Vec2]| -> Vec<Vec2> { p.iter().map(|q| v2(q.x, q.y * s)).collect() };
        let off = if s > 0.0 { 0.0 } else { 0.5 };
        if rock {
            rows.push((
                turn(&[
                    v2(0.02 * pl, 0.1 * w),
                    v2(0.3 * pl, -0.055 * w),
                    v2(0.66 * pl, -0.055 * w),
                    v2(0.62 * pl, 0.12 * w),
                    v2(0.78 * pl, 0.24 * w),
                    v2(0.78 * pl, edge + 0.012 * w),
                    v2(0.1 * pl, edge + 0.012 * w),
                    v2(0.1 * pl, 0.22 * w),
                ]),
                off,
            ));
        } else {
            let (a, b) = (0.035 * w, 0.215 * w);
            rows.push((
                turn(&[
                    v2(0.05 * pl, a),
                    v2(0.8 * pl, a),
                    v2(0.93 * pl, b),
                    v2(0.18 * pl, b),
                ]),
                off,
            ));
            let (a, b) = (0.262 * w, edge + 0.012 * w);
            rows.push((
                turn(&[
                    v2(0.1 * pl, a),
                    v2(0.88 * pl, a),
                    v2(0.88 * pl, b),
                    v2(0.1 * pl, b),
                ]),
                off + 0.3,
            ));
            // The shoulder part of that block.
        }
    }
    for (ol, off) in &rows {
        let b = bevel_prism(ol, -seat, hl, 0.0, 0.16 * hl);
        for k in 0..n {
            merge(tyre, wrap(b.clone(), rc, (k as f32 + off) * pl / rc));
        }
    }
    let (x0, x1) = if rock { (0.1, 0.78) } else { (0.1, 0.88) };
    let deep = if rock { 1.5 } else { 1.0 };
    for s in [1.0f32, -1.0] {
        let sec = [
            v2(edge, -seat),
            v2(edge, 0.985 * hl),
            v2(zs - 0.35 * rho, 0.72 * hl),
            v2(zs + 0.012 * w, -0.5 * rho),
            v2(zs + 0.014 * w, -deep * rho - 0.02 * dd),
            v2(zs - 0.05 * w, -deep * rho - 0.02 * dd),
        ];
        let at_x =
            |x: f32| -> Vec<Vec3> { sec.iter().map(|p| Vec3::new(x, p.x * s, p.y)).collect() };
        let block = loft(&[at_x(x0 * pl), at_x(x1 * pl)]);
        let off = if s > 0.0 { 0.0 } else { 0.5 } + if rock { 0.0 } else { 0.3 };
        for k in 0..n {
            merge(tyre, wrap(block.clone(), rc, (k as f32 + off) * pl / rc));
        }
    }
}

pub(crate) fn track_roller(t: &TrackRoller, o: &mut Out) {
    let r = t.diameter as f32 * 0.5;
    let w = t.width as f32;
    let g = t.groove as f32;
    let half: Vec<(f32, f32)> = if g > 0.0 {
        // Two wheels on a shaft: a rubber belt's guide lugs run between.
        let c = 0.06 * r;
        vec![
            (0.42 * r, 0.0),
            (0.42 * r, 0.5 * g - 0.3 * c),
            (r - c, 0.5 * g + 0.5 * c),
            (r, 0.5 * g + 1.5 * c),
            (r, 0.41 * w),
            (r - c, 0.425 * w),
            (0.62 * r, 0.44 * w),
            (0.5 * r, 0.455 * w),
            (0.5 * r, 0.5 * w),
            (0.0, 0.5 * w),
        ]
    } else {
        // A chain's roller: treads for the rails, a flange each side.
        vec![
            (0.76 * r, 0.0),
            (0.76 * r, 0.07 * w),
            (0.84 * r, 0.1 * w),
            (0.84 * r, 0.25 * w),
            (r, 0.295 * w),
            (r, 0.345 * w),
            (0.93 * r, 0.365 * w),
            (0.66 * r, 0.39 * w),
            (0.52 * r, 0.41 * w),
            (0.52 * r, 0.5 * w),
            (0.0, 0.5 * w),
        ]
    };
    let q = q_y();
    o.add("roller", place(lathe(&mirrored(&half), 28), q, Vec3::ZERO));
    // Shaft collars with a plug, either end.
    let mut caps = MeshData::default();
    for s in [1.0f32, -1.0] {
        let flip = if s > 0.0 {
            Quat::IDENTITY
        } else {
            Quat::from_rotation_x(PI)
        };
        let mut side = rcyl(0.32 * r, 0.5 * w - 0.004, 0.54 * w, 0.012 * w, 16);
        merge(
            &mut side,
            hex(
                0.26 * r,
                0.54 * w - 0.002,
                0.54 * w + 0.07 * r,
                0.0,
                0.02 * r,
            ),
        );
        merge(&mut caps, place(side, flip, Vec3::ZERO));
    }
    o.add("metal", place(caps, q, Vec3::ZERO));
}

pub(crate) fn idler(t: &Idler, o: &mut Out) {
    let r = t.diameter as f32 * 0.5;
    let w = t.width as f32;
    let g = t.groove as f32;
    let q = q_y();
    // The rim's outer half profile (r, z >= 0) from the middle outward.
    let outer: Vec<(f32, f32)> = if g > 0.0 {
        let c = 0.02 * r;
        let dg = 0.2 * r;
        vec![
            (r, 0.0),
            (r, 0.3 * g - 2.0 * c),
            (r - dg, 0.3 * g - c),
            (r - dg, 0.5 * g + c),
            (r, 0.5 * g + 2.0 * c),
            (r, 0.5 * w - 2.0 * c),
            (r - 2.0 * c, 0.5 * w),
        ]
    } else {
        vec![
            (r, 0.0),
            (r, 0.1 * w),
            (0.92 * r, 0.14 * w),
            (0.92 * r, 0.44 * w),
            (0.88 * r, 0.5 * w),
        ]
    };
    let r_in = if g > 0.0 { 0.66 * r } else { 0.72 * r };
    let rh = 0.3 * r;
    let tw = 0.22 * w;
    if t.holes == 0 {
        // A solid dished wheel in one piece.
        let mut half = outer.clone();
        half.extend([
            (r_in, 0.5 * w),
            (r_in - 0.04 * r, 0.5 * tw + 0.04 * w),
            (rh + 0.08 * r, 0.5 * tw),
            (rh, 0.5 * tw + 0.08 * w),
            (rh, 0.47 * w),
            (0.0, 0.47 * w),
        ]);
        let mut m = lathe(&mirrored(&half), 40);
        crate::smooth::smooth_normals(&mut m);
        let m = auto_smooth(m, 35.0);
        o.add("idler", place(m, q, Vec3::ZERO));
    } else {
        // Rim ring, a web with holes inside it, a hub either side.
        let mut sec: Vec<Vec2> = outer.iter().map(|&(a, b)| v2(a, b)).collect();
        sec.push(v2(r_in, 0.5 * w));
        sec.push(v2(r_in - 0.03 * r, 0.3 * w));
        let mut full = sec.clone();
        full.extend(sec.iter().rev().map(|p| v2(p.x, -p.y)));
        full.pop();
        let rim = auto_smooth(revolve_loop(&full, 40), 35.0);
        o.add("idler", place(rim, q, Vec3::ZERO));
        // (The web's edge meets the rim's bore; neither is buried.)
        let r_web = r_in - 0.03 * r;
        let rc = (rh + r_web) * 0.5;
        let hr = (0.3 * (r_web - rh)).min(0.7 * PI * rc / t.holes as f32);
        let holes: Vec<Vec<Vec2>> = (0..t.holes)
            .map(|k| {
                circle(
                    Vec2::from_angle(TAU * (k as f32 + 0.5) / t.holes as f32) * rc,
                    hr,
                    10,
                )
            })
            .collect();
        let web = profile::prism(&ngon(r_web, 40, 0.0), &holes, tw, 0.0);
        o.add("idler", place(web, q, Vec3::ZERO));
        for s in [1.0f32, -1.0] {
            let hub = lathe(
                &[
                    (0.0, 0.5 * tw - 0.003),
                    (rh + 0.06 * r, 0.5 * tw - 0.003),
                    (rh, 0.5 * tw + 0.06 * w),
                    (rh, 0.45 * w),
                    (rh - 0.03 * r, 0.47 * w),
                    (0.0, 0.47 * w),
                ],
                24,
            );
            o.add("idler", lathe_y_raw(hub, Vec3::ZERO, s));
        }
    }
    // Shaft ends and the hub's bolts.
    let mut metal = MeshData::default();
    let bd = (0.045 * r).max(0.005);
    for s in [1.0f32, -1.0] {
        let flip = if s > 0.0 {
            Quat::IDENTITY
        } else {
            Quat::from_rotation_x(PI)
        };
        let mut side = rcyl(0.14 * r, 0.47 * w - 0.004, 0.53 * w, 0.01 * w, 16);
        for k in 0..6 {
            let p = (Vec2::from_angle(TAU * k as f32 / 6.0) * 0.22 * r).extend(0.47 * w);
            for (_, b) in fastener(bd, BoltStyle::Hex, false) {
                merge(&mut side, at(b, p));
            }
        }
        merge(&mut metal, place(side, flip, Vec3::ZERO));
    }
    o.add("metal", place(metal, q, Vec3::ZERO));
}

pub(crate) fn sprocket(t: &Sprocket, o: &mut Out) {
    let rp = t.diameter as f32 * 0.5;
    let w = t.width as f32;
    let n = t.teeth;
    let chord = 2.0 * rp * (PI / n as f32).sin();
    let root = (rp - 0.2 * chord).max(0.8 * rp);
    let tip = rp + t.tooth_height.map(|v| v as f32).unwrap_or(0.13 * rp);
    // One tooth: (angle in tooth pitches from the tooth's middle, height
    // from root 0 to tip 1); the seats between teeth are round.
    let form: &[(f32, f32)] = if n <= 24 {
        &[
            (-0.5, 0.0),
            (-0.41, 0.04),
            (-0.32, 0.2),
            (-0.17, 0.84),
            (-0.11, 1.0),
            (0.11, 1.0),
            (0.17, 0.84),
            (0.32, 0.2),
            (0.41, 0.04),
        ]
    } else {
        &[
            (-0.5, 0.0),
            (-0.38, 0.06),
            (-0.16, 0.88),
            (-0.1, 1.0),
            (0.1, 1.0),
            (0.16, 0.88),
            (0.38, 0.06),
        ]
    };
    let outline: Vec<Vec2> = (0..n)
        .flat_map(|k| {
            form.iter().map(move |&(f, g)| {
                Vec2::from_angle(TAU * (k as f32 + 0.5 + f) / n as f32) * (root + (tip - root) * g)
            })
        })
        .collect();
    let q = q_y();
    let plate = profile::prism(&outline, &[], w, (0.2 * w).min(0.008));
    o.add("sprocket", place(plate, q, Vec3::ZERO));
    // The drive hub either side of the toothed ring: a flange the ring
    // bolts to, the drum, a cover on the outer end.
    let hw = (t.hub_width as f32).max(w + 0.012);
    let rd = 0.42 * rp;
    let rf = (0.74 * root).max(rd + 0.03 * rp);
    let tf = ((hw - w) * 0.18).min(0.05 * rp);
    let c = 0.03 * rp;
    let z0 = w * 0.5 - 0.004;
    let mut side = vec![
        (0.0, z0),
        (rf, z0),
        (rf, w * 0.5 + tf - 0.4 * c),
        (rf - 0.4 * c, w * 0.5 + tf),
        (rd + c, w * 0.5 + tf),
        (rd, w * 0.5 + tf + c),
        (rd, hw * 0.5 - c),
        (rd - c, hw * 0.5),
    ];
    let mut outer = side.clone();
    outer.extend([
        (0.62 * rd, hw * 0.5),
        (0.56 * rd, hw * 0.5 + 0.05 * rp),
        (0.0, hw * 0.5 + 0.05 * rp),
    ]);
    side.push((0.0, hw * 0.5));
    let mut hub = lathe(&outer, 32);
    merge(
        &mut hub,
        place(lathe(&side, 32), Quat::from_rotation_x(PI), Vec3::ZERO),
    );
    o.add("hub", place(auto_smooth(hub, 35.0), q, Vec3::ZERO));
    let mut metal = MeshData::default();
    let nb = (n / 2).clamp(8, 16);
    let bd = (0.045 * rp).clamp(0.005, (rf - rd) * 0.28);
    for s in [1.0f32, -1.0] {
        let flip = if s > 0.0 {
            Quat::IDENTITY
        } else {
            Quat::from_rotation_x(PI)
        };
        let mut ringb = MeshData::default();
        for k in 0..nb {
            let p = (Vec2::from_angle(TAU * (k as f32 + 0.5) / nb as f32) * (rd + rf) * 0.5)
                .extend(w * 0.5 + tf);
            for (_, b) in fastener(bd, BoltStyle::Hex, false) {
                merge(&mut ringb, at(b, p));
            }
        }
        merge(&mut metal, place(ringb, flip, Vec3::ZERO));
    }
    // Cover bolts and the drain plug on the outer end.
    for k in 0..6 {
        let p = (Vec2::from_angle(TAU * k as f32 / 6.0) * 0.8 * rd).extend(hw * 0.5);
        for (_, b) in fastener(0.7 * bd, BoltStyle::Hex, false) {
            merge(&mut metal, at(b, p));
        }
    }
    merge(
        &mut metal,
        at(
            hex(0.2 * rd, -0.002, 0.05 * rd, 0.0, 0.01 * rd),
            Vec3::new(0.0, 0.0, hw * 0.5 + 0.05 * rp),
        ),
    );
    o.add("metal", place(metal, q, Vec3::ZERO));
}

// ---------------------------------------------------------------------------
// Track frame

/// Which side of the machine a track frame is on.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    /// At +Y of the machine: its final drive points to -Y.
    #[default]
    Left,
    Right,
}

/// One crawler side frame: see [`DOC`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct TrackFrame {
    /// Sprocket axle to idler axle.
    pub length: f64,
    pub side: Side,
    /// The sprocket's pitch diameter.
    pub sprocket_diameter: f64,
    /// Where the track rides on the idler.
    pub idler_diameter: f64,
    pub roller_diameter: f64,
    /// Bottom rollers.
    pub rollers: usize,
    pub carrier_diameter: f64,
    /// Carrier rollers under the top run.
    pub carriers: usize,
    pub shoe_pitch: f64,
    /// The track's lug or grouser tip above its pitch line.
    pub shoe_height: f64,
    pub beam_width: f64,
    pub beam_height: f64,
    /// How steeply the beam's top falls to its sides.
    pub top_slope_deg: f64,
    pub idler_width: f64,
    pub roller_width: f64,
    /// Track centre line to the final drive's mount: half the sprocket's
    /// hub width.
    pub hub_clear: f64,
    /// Plates beside the bottom rollers.
    pub guards: bool,
}

impl Default for TrackFrame {
    fn default() -> Self {
        Self {
            length: 1.59,
            side: Side::Left,
            sprocket_diameter: 0.401,
            idler_diameter: 0.33,
            roller_diameter: 0.11,
            rollers: 4,
            carrier_diameter: 0.07,
            carriers: 1,
            shoe_pitch: 0.09,
            shoe_height: 0.032,
            beam_width: 0.2,
            beam_height: 0.115,
            top_slope_deg: 14.0,
            idler_width: 0.18,
            roller_width: 0.2,
            hub_clear: 0.05,
            guards: true,
        }
    }
}

pub const TRACK_FRAME_ROLES: &[&str] = &["frame", "guard", "housing", "metal"];

const ROLLER_NAMES: [&str; 12] = [
    "roller_1",
    "roller_2",
    "roller_3",
    "roller_4",
    "roller_5",
    "roller_6",
    "roller_7",
    "roller_8",
    "roller_9",
    "roller_10",
    "roller_11",
    "roller_12",
];
const CARRIER_NAMES: [&str; 4] = ["carrier_1", "carrier_2", "carrier_3", "carrier_4"];

/// Where a track frame's pieces go (metres, its own frame).
struct Lay {
    xs: f32,
    zs: f32,
    xi: f32,
    zi: f32,
    rp: f32,
    ri: f32,
    rr: f32,
    zr: f32,
    roller_x: Vec<f32>,
    carriers: Vec<(f32, f32)>,
    /// Beam: rear and front ends, bottom, top of its sides, ridge.
    xb: [f32; 2],
    zb: [f32; 3],
    hw: f32,
}

impl TrackFrame {
    fn lay(&self) -> Lay {
        let p = self.shoe_pitch as f32;
        let tip = self.shoe_height as f32;
        let (rp, ri, rr, rc) = (
            self.sprocket_diameter as f32 * 0.5,
            self.idler_diameter as f32 * 0.5,
            self.roller_diameter as f32 * 0.5,
            self.carrier_diameter as f32 * 0.5,
        );
        let l = self.length as f32;
        let (xs, xi) = (-l * 0.5, l * 0.5);
        let inner = tip + 0.26 * p;
        let (zs, zi, zr) = (tip + rp, inner + ri, inner + rr);
        let r_tip = rp + 0.35 * p;
        let (x0, x1) = (xs + r_tip + rr + 0.012, xi - 1.09 * ri - rr - 0.012);
        let n = self.rollers;
        let roller_x = (0..n)
            .map(|k| {
                if n == 1 {
                    (x0 + x1) * 0.5
                } else {
                    x0 + (x1 - x0) * k as f32 / (n - 1) as f32
                }
            })
            .collect();
        // The top run's inner face, from the sprocket to the idler.
        let top = |x: f32| {
            let (a, b) = (zs + rp - 0.26 * p, zi + ri);
            a + (b - a) * (x - xs) / l
        };
        let carriers = (0..self.carriers)
            .map(|k| {
                let x = xs + l * (k as f32 + 1.0) / (self.carriers as f32 + 1.0);
                (x, top(x) - rc)
            })
            .collect();
        let hw = self.beam_width as f32 * 0.5;
        let z0 = zr + rr + 0.008;
        let z1 = z0 + self.beam_height as f32;
        let ridge = z1 + (self.top_slope_deg as f32).to_radians().tan() * 0.75 * hw;
        Lay {
            xs,
            zs,
            xi,
            zi,
            rp,
            ri,
            rr,
            zr,
            roller_x,
            carriers,
            xb: [xs + r_tip + 0.015, xi - 1.09 * ri - 0.03],
            zb: [z0, z1, ridge],
            hw,
        }
    }

    /// The beam's bottom and the top of its sides (where a carbody's legs
    /// land).
    pub fn beam_z(&self) -> [f64; 2] {
        let l = self.lay();
        [l.zb[0] as f64, l.zb[1] as f64]
    }

    /// Where the wheels go: the sprocket, idler, roller and carrier roller
    /// axles (on the track's centre line).
    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        let l = self.lay();
        let p = |x: f32, z: f32| [x as f64, 0.0, z as f64];
        let mut out = vec![
            ("sprocket_axle", p(l.xs, l.zs)),
            ("idler_axle", p(l.xi, l.zi)),
        ];
        for (k, x) in l.roller_x.iter().enumerate() {
            out.push((ROLLER_NAMES[k], p(*x, l.zr)));
        }
        for (k, (x, z)) in l.carriers.iter().enumerate() {
            out.push((CARRIER_NAMES[k], p(*x, *z)));
        }
        out
    }

    pub fn check(&self) -> Result<(), String> {
        let within = |what: &str, v: f64, lo: f64, hi: f64| {
            if v.is_finite() && v >= lo && v <= hi {
                Ok(())
            } else {
                Err(format!("{what} must be {lo:.3} to {hi:.3} m (got {v})"))
            }
        };
        within("length", self.length, 0.5, 8.0)?;
        within("sprocket_diameter", self.sprocket_diameter, 0.15, 1.5)?;
        within("idler_diameter", self.idler_diameter, 0.12, 1.5)?;
        within("roller_diameter", self.roller_diameter, 0.05, 0.5)?;
        within("carrier_diameter", self.carrier_diameter, 0.04, 0.4)?;
        within("shoe_pitch", self.shoe_pitch, 0.04, 0.4)?;
        within("shoe_height", self.shoe_height, 0.01, 0.2)?;
        within("beam_width", self.beam_width, 0.08, 1.0)?;
        within("beam_height", self.beam_height, 0.04, 0.8)?;
        within("top_slope_deg", self.top_slope_deg, 0.0, 35.0)?;
        within(
            "idler_width",
            self.idler_width,
            0.05,
            self.beam_width + 0.02,
        )?;
        within(
            "roller_width",
            self.roller_width,
            0.05,
            self.beam_width + 0.02,
        )?;
        within(
            "hub_clear",
            self.hub_clear,
            0.02,
            self.beam_width * 0.5 - 0.02,
        )?;
        if !(1..=ROLLER_NAMES.len()).contains(&self.rollers) {
            return Err(format!("rollers must be 1 to 12 (got {})", self.rollers));
        }
        if self.carriers > CARRIER_NAMES.len() {
            return Err(format!("carriers must be 0 to 4 (got {})", self.carriers));
        }
        let l = self.lay();
        let p = self.shoe_pitch as f32;
        if l.roller_x.len() > 1 && l.roller_x[1] - l.roller_x[0] < 2.0 * l.rr + 0.01 {
            return Err(format!(
                "{} rollers of {} m do not fit between the sprocket and the idler: fewer, smaller, or a longer frame",
                self.rollers, self.roller_diameter
            ));
        }
        if l.xb[1] - l.xb[0] < 0.25 {
            return Err(
                "length leaves no room for the beam between the sprocket and the idler".into(),
            );
        }
        // The beam must stay under the top run (and what hangs from it).
        let clear = (l.zs + l.rp - 0.26 * p).min(l.zi + l.ri) - 0.36 * p;
        if l.zb[2] + 0.004 > clear {
            return Err(format!(
                "the beam's ridge ({:.3} m) reaches the top run ({:.3} m): lower beam_height or top_slope_deg, or use bigger wheels",
                l.zb[2], clear
            ));
        }
        for (_, z) in &l.carriers {
            if z - 0.3 * (self.carrier_diameter as f32) < l.zb[2] {
                return Err(
                    "no room for a carrier roller above the beam: carriers 0, or a lower beam"
                        .into(),
                );
            }
        }
        Ok(())
    }
}

pub(crate) fn track_frame(t: &TrackFrame, o: &mut Out) {
    let l = t.lay();
    let mut parts: Vec<(&str, MeshData)> = Vec::new();
    let [z0, z1, ridge] = l.zb;
    let [xb0, xb1] = l.xb;
    let hw = l.hw;
    let bh = z1 - z0;
    let zc = (z0 + z1) * 0.5;
    // Inboard is -Y here (a left frame); a right frame is mirrored at the end.
    // Beam: a box with a ridged top that sheds mud, ends chamfered.
    let c = 0.012f32.min(0.2 * hw);
    let section = [
        v2(-hw + c, z0),
        v2(hw - c, z0),
        v2(hw, z0 + c),
        v2(hw, z1),
        v2(0.25 * hw, ridge),
        v2(-0.25 * hw, ridge),
        v2(-hw, z1),
        v2(-hw, z0 + c),
    ];
    let beam = place(
        bevel_prism(&section, xb0, xb1, 0.015, 0.015),
        q_cross(),
        Vec3::ZERO,
    );
    parts.push(("frame", beam));
    // Roller guards: a plate each side, scalloped between the rollers, a
    // boss and the shaft's bolt at every axle.
    let tg = 0.012f32;
    let z_lo = l.zr - 0.55 * l.rr;
    let z_hi = l.zr + 0.75 * l.rr;
    let z_top = z0 + 0.45 * bh;
    let (gx0, gx1) = (xb0 + 0.012, xb1 - 0.012);
    if t.guards {
        let lobe = 0.8 * l.rr;
        let ramp = 0.5 * l.rr;
        let mut out = vec![
            v2(gx0, z_top - 0.015),
            v2(gx0, z_lo + 0.012),
            v2(gx0 + 0.012, z_lo),
        ];
        for (k, x) in l.roller_x.iter().enumerate() {
            let a = (x - lobe).max(gx0 + 0.013);
            let b = (x + lobe).min(gx1 - 0.013);
            if k > 0 {
                let prev = l.roller_x[k - 1] + lobe;
                if a - prev > 2.0 * ramp + 0.02 {
                    out.push(v2(prev + ramp, z_hi));
                    out.push(v2(a - ramp, z_hi));
                }
                out.push(v2(a, z_lo));
            }
            out.push(v2(b, z_lo));
        }
        out.extend([
            v2(gx1 - 0.012, z_lo),
            v2(gx1, z_lo + 0.012),
            v2(gx1, z_top - 0.015),
            v2(gx1 - 0.015, z_top),
            v2(gx0 + 0.015, z_top),
        ]);
        out.dedup_by(|a, b| a.distance(*b) < 1e-4);
        for s in [1.0f32, -1.0] {
            let (ya, yb) = (s * (hw - 0.004), s * (hw + tg));
            parts.push(("guard", plate_xz(&out, &[], ya.min(yb), ya.max(yb), 0.003)));
            for x in &l.roller_x {
                let c = Vec3::new(*x, s * (hw + tg - 0.002), l.zr);
                parts.push((
                    "guard",
                    lathe_y(
                        &[
                            (0.0, 0.0),
                            (0.46 * l.rr, 0.0),
                            (0.46 * l.rr, 0.006),
                            (0.4 * l.rr, 0.01),
                            (0.0, 0.01),
                        ],
                        14,
                        c,
                        s,
                    ),
                ));
                parts.push((
                    "metal",
                    bolt_y(
                        0.16 * l.rr,
                        BoltStyle::Hex,
                        Vec3::new(*x, s * (hw + tg + 0.008), l.zr),
                        s,
                    ),
                ));
            }
            // The weld along the outboard guard's top edge (a carbody's
            // legs land on the inboard side).
            if s < 0.0 {
                continue;
            }
            let bead = sweep(
                &[
                    Vec3::new(gx0 + 0.02, s * (hw + 0.001), z_top + 0.001),
                    Vec3::new(gx1 - 0.02, s * (hw + 0.001), z_top + 0.001),
                ],
                false,
                0.005,
                5,
            );
            parts.push(("frame", bead));
        }
    }
    // Idler fork: an arm each side of the idler out to its axle, a bearing
    // block and its cap on each.
    let ra = (0.28 * l.ri).max(0.035);
    let ta = 0.02f32;
    let ya = (t.idler_width as f32 * 0.5 + 0.006).max(hw - 0.002);
    let xa0 = xb1 - 0.16;
    let h0 = 0.44 * bh;
    let ci = v2(l.xi, l.zi);
    // Deep where it bolts to the beam, necked toward the eye, a slot the
    // adjuster's yoke shows through.
    let xn = xb1 + 0.3 * (l.xi - xb1);
    let hn = (0.6 * ra).min(0.8 * h0);
    let mut arm = vec![
        v2(xa0 + 0.01, zc + h0),
        v2(xa0, zc + h0 - 0.01),
        v2(xa0, zc - h0 + 0.01),
        v2(xa0 + 0.01, zc - h0),
        v2(xb1 - 0.01, zc - h0),
        v2(xn, l.zi - hn),
    ];
    arm.extend(arc(ci, ra, -100f32.to_radians(), 100f32.to_radians(), 10));
    arm.push(v2(xn, l.zi + hn));
    arm.push(v2(xb1 - 0.01, zc + h0));
    let (sx0, sx1) = (xn + 0.01, l.xi - 1.25 * ra);
    let slot_r = 0.3 * hn;
    let slot: Vec<Vec<Vec2>> = if sx1 - sx0 > 3.0 * slot_r {
        let mut sl = arc(v2(sx1 - slot_r, l.zi), slot_r, -FRAC_PI_2, FRAC_PI_2, 4);
        sl.extend(arc(v2(sx0 + slot_r, l.zi), slot_r, FRAC_PI_2, 1.5 * PI, 4));
        vec![sl]
    } else {
        Vec::new()
    };
    for s in [1.0f32, -1.0] {
        let (a, b) = (s * ya, s * (ya + ta));
        parts.push(("frame", plate_xz(&arm, &slot, a.min(b), a.max(b), 0.004)));
        for (dx, dz) in [(0.03f32, 0.6f32), (0.03, -0.6), (0.11, 0.6), (0.11, -0.6)] {
            parts.push((
                "metal",
                bolt_y(
                    0.012,
                    BoltStyle::Hex,
                    Vec3::new(xa0 + dx, s * (ya + ta), zc + dz * h0),
                    s,
                ),
            ));
        }
        let c = Vec3::new(l.xi, s * (ya + ta - 0.002), l.zi);
        parts.push((
            "frame",
            lathe_y(
                &[
                    (0.0, 0.0),
                    (0.7 * ra, 0.0),
                    (0.7 * ra, 0.008),
                    (0.62 * ra, 0.013),
                    (0.0, 0.013),
                ],
                18,
                c,
                s,
            ),
        ));
        let face = s * (ya + ta + 0.011);
        parts.push((
            "metal",
            bolt_y(0.2 * ra, BoltStyle::Hex, Vec3::new(l.xi, face, l.zi), s),
        ));
        for k in 0..3 {
            let d = Vec2::from_angle(TAU * k as f32 / 3.0 + 0.5) * 0.48 * ra;
            parts.push((
                "metal",
                bolt_y(
                    0.09 * ra,
                    BoltStyle::Hex,
                    Vec3::new(l.xi + d.x, face, l.zi + d.y),
                    s,
                ),
            ));
        }
    }
    // The recoil spring's housing closes the beam's front end.
    let rs = (0.36 * bh).min(0.8 * hw);
    let collar = lathe(
        &[
            (0.0, -0.02),
            (rs, -0.02),
            (rs, 0.012),
            (0.8 * rs, 0.022),
            (0.0, 0.022),
        ],
        20,
    );
    parts.push((
        "frame",
        place(
            collar,
            Quat::from_rotation_y(FRAC_PI_2),
            Vec3::new(xb1, 0.0, zc),
        ),
    ));
    // Track adjuster cover on the outboard side: plate, two bolts, the
    // grease nipple; behind it a pressed stiffener along the beam.
    let zcov = z1 - 0.03;
    let xcov = xb1 - 0.26;
    let (rx0, rx1) = (xb0 + 0.06, xcov - 0.09);
    if rx1 - rx0 > 0.15 {
        let rib = place(
            bevel_prism(
                &crect((rx1 - rx0) * 0.5, 0.013, 0.01),
                -0.003,
                0.006,
                0.0,
                0.004,
            ),
            q_y(),
            Vec3::new((rx0 + rx1) * 0.5, hw, zcov),
        );
        parts.push(("frame", rib));
    }
    let cover = place(
        bevel_prism(&crect(0.04, 0.02, 0.006), -0.003, 0.005, 0.0, 0.002),
        q_y(),
        Vec3::new(xcov, hw, zcov),
    );
    parts.push(("metal", cover));
    for dx in [-0.028f32, 0.028] {
        parts.push((
            "metal",
            bolt_y(
                0.007,
                BoltStyle::Hex,
                Vec3::new(xcov + dx, hw + 0.005, zcov),
                1.0,
            ),
        ));
    }
    parts.push((
        "metal",
        place(
            grease_nipple(0.009, 0.0),
            q_y(),
            Vec3::new(xcov, hw + 0.004, zcov),
        ),
    ));
    // Final drive: the mount plate from the beam's rear end round the
    // axle, inboard of the sprocket's hub; the motor bolted to it.
    let hc = t.hub_clear as f32;
    let tm = 0.016f32;
    let rm = 0.62 * l.rp;
    let cs = v2(l.xs, l.zs);
    let mut mount = arc(cs, rm, 75f32.to_radians(), 255f32.to_radians(), 14);
    let xe = xb0 + 0.1;
    mount.push(v2(xe, z0 + 0.012));
    mount.push(v2(xe, z1 - 0.006));
    parts.push(("frame", plate_xz(&mount, &[], -hc - tm, -hc, 0.004)));
    let y_m = -(hc + tm - 0.001);
    let motor = lathe_y(
        &[
            (0.0, 0.0),
            (0.54 * l.rp, 0.0),
            (0.54 * l.rp, 0.012),
            (0.42 * l.rp, 0.016),
            (0.42 * l.rp, 0.4 * l.rp),
            (0.38 * l.rp, 0.44 * l.rp),
            (0.3 * l.rp, 0.44 * l.rp),
            (0.3 * l.rp, 0.52 * l.rp),
            (0.26 * l.rp, 0.55 * l.rp),
            (0.0, 0.55 * l.rp),
        ],
        28,
        Vec3::new(l.xs, y_m, l.zs),
        -1.0,
    );
    parts.push(("housing", auto_smooth(motor, 35.0)));
    for k in 0..8 {
        let d = Vec2::from_angle(TAU * (k as f32 + 0.5) / 8.0) * 0.48 * l.rp;
        parts.push((
            "metal",
            bolt_y(
                0.035 * l.rp,
                BoltStyle::Hex,
                Vec3::new(l.xs + d.x, y_m - 0.012, l.zs + d.y),
                -1.0,
            ),
        ));
    }
    // Port block on the motor, two hose ports facing forward.
    let yb = y_m - 0.22 * l.rp;
    let blk = Vec3::new(0.3 * l.rp, 0.26 * l.rp, 0.16 * l.rp);
    parts.push((
        "housing",
        at(
            brick(blk, 0.004),
            Vec3::new(
                l.xs + 0.1 * l.rp,
                yb,
                l.zs + 0.42 * l.rp + blk.z * 0.5 - 0.02 * l.rp,
            ),
        ),
    ));
    for dy in [-0.07 * l.rp, 0.07 * l.rp] {
        let port = lathe(
            &[
                (0.0, -0.004),
                (0.045 * l.rp, -0.004),
                (0.045 * l.rp, 0.05 * l.rp),
                (0.03 * l.rp, 0.06 * l.rp),
                (0.0, 0.06 * l.rp),
            ],
            8,
        );
        parts.push((
            "metal",
            place(
                port,
                Quat::from_rotation_y(FRAC_PI_2),
                Vec3::new(
                    l.xs + 0.1 * l.rp + blk.x * 0.5,
                    yb + dy,
                    l.zs + 0.42 * l.rp + blk.z * 0.5 - 0.02 * l.rp,
                ),
            ),
        ));
    }
    // Carrier roller posts on the ridge.
    let rc = t.carrier_diameter as f32 * 0.5;
    for (x, z) in &l.carriers {
        let cc = v2(*x, *z);
        let mut post = vec![v2(x + 0.9 * rc + 0.02, ridge - 0.012)];
        post.extend(arc(cc, 0.5 * rc, 0.0, PI, 6));
        post.push(v2(x - 0.9 * rc - 0.02, ridge - 0.012));
        let ht = (0.28 * rc).max(0.011);
        parts.push(("frame", plate_xz(&post, &[], -ht, ht, 0.003)));
        let boss = rcyl(0.36 * rc, -ht - 0.009, ht + 0.009, 0.003, 12);
        parts.push(("frame", place(boss, q_y(), Vec3::new(*x, 0.0, *z))));
    }
    for (role, m) in parts {
        o.add(
            role,
            if t.side == Side::Right {
                mirror_y(m)
            } else {
                m
            },
        );
    }
}

// ---------------------------------------------------------------------------
// Carbody

/// How a carbody's legs reach the track frames.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Legs {
    /// Four legs splayed fore and aft (an X seen from above).
    #[default]
    X,
    /// Two straight cross beams (an H).
    H,
}

/// The centre frame between two track frames: see [`DOC`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Carbody {
    /// Track centre to track centre.
    pub gauge: f64,
    /// Top of the slew ring seat.
    pub slew_height: f64,
    pub ring_diameter: f64,
    pub ring_bolts: usize,
    /// The centre box: length, width, height.
    pub body: [f64; 3],
    pub legs: Legs,
    /// x where the legs meet the track frames.
    pub leg_reach: f64,
    /// The track frames' beam width.
    pub frame_width: f64,
    /// The track frames' beam, bottom and top, where the legs land.
    pub frame_z: [f64; 2],
    /// Lugs for a dozer blade's arms and cylinder on the front.
    pub blade: bool,
    /// The blade arms' pivot: x, z.
    pub blade_pivot: [f64; 2],
    /// Between the two blade arms.
    pub blade_spacing: f64,
    /// The blade cylinder's base pin: x, z.
    pub blade_cylinder: [f64; 2],
    pub pin_diameter: f64,
}

impl Default for Carbody {
    fn default() -> Self {
        Self {
            gauge: 1.25,
            slew_height: 0.5,
            ring_diameter: 0.62,
            ring_bolts: 24,
            body: [0.7, 0.6, 0.2],
            legs: Legs::X,
            leg_reach: 0.34,
            frame_width: 0.2,
            frame_z: [0.19, 0.285],
            blade: true,
            blade_pivot: [0.52, 0.21],
            blade_spacing: 0.4,
            blade_cylinder: [0.43, 0.4],
            pin_diameter: 0.03,
        }
    }
}

pub const CARBODY_ROLES: &[&str] = &["body", "ring", "lug", "metal"];

impl Carbody {
    fn ring_h(&self) -> f32 {
        (0.075 * self.ring_diameter as f32).clamp(0.03, 0.12)
    }

    /// The slew centre, where the track frames go, the blade's pins.
    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        let mut out = vec![
            ("slew_centre", [0.0, 0.0, self.slew_height]),
            ("track_frame_l", [0.0, self.gauge * 0.5, 0.0]),
            ("track_frame_r", [0.0, -self.gauge * 0.5, 0.0]),
        ];
        if self.blade {
            let [x, z] = self.blade_pivot;
            out.push(("blade_pin_l", [x, self.blade_spacing * 0.5, z]));
            out.push(("blade_pin_r", [x, -self.blade_spacing * 0.5, z]));
            let [x, z] = self.blade_cylinder;
            out.push(("blade_cylinder_lug", [x, 0.0, z]));
        }
        out
    }

    pub fn check(&self) -> Result<(), String> {
        let within = |what: &str, v: f64, lo: f64, hi: f64| {
            if v.is_finite() && v >= lo && v <= hi {
                Ok(())
            } else {
                Err(format!("{what} must be {lo:.3} to {hi:.3} m (got {v})"))
            }
        };
        let [bl, bw, bh] = self.body;
        within("gauge", self.gauge, 0.5, 6.0)?;
        within("frame_width", self.frame_width, 0.08, 1.0)?;
        within("body length", bl, 0.3, 4.0)?;
        within("body width", bw, 0.3, self.gauge - self.frame_width - 0.1)?;
        within("body height", bh, 0.08, 1.0)?;
        within("ring_diameter", self.ring_diameter, 0.25, bl.min(bw) + 0.3)?;
        within(
            "slew_height",
            self.slew_height,
            bh + self.ring_h() as f64 + 0.05,
            4.0,
        )?;
        if !(6..=48).contains(&self.ring_bolts) {
            return Err(format!(
                "ring_bolts must be 6 to 48 (got {})",
                self.ring_bolts
            ));
        }
        within("leg_reach", self.leg_reach, 0.0, 3.0)?;
        if self.legs == Legs::H {
            within("leg_reach (legs h)", self.leg_reach, 0.0, bl * 0.5 - 0.1)?;
        }
        let [f0, f1] = self.frame_z;
        within("frame_z bottom", f0, 0.02, self.slew_height)?;
        within("frame_z top", f1, f0 + 0.05, self.slew_height)?;
        within("pin_diameter", self.pin_diameter, 0.015, 0.15)?;
        if self.blade {
            let re = 1.6 * self.pin_diameter;
            within("blade_spacing", self.blade_spacing, 0.15, bw - 0.1)?;
            within(
                "blade_pivot x",
                self.blade_pivot[0],
                bl * 0.5 + re + 0.02,
                bl * 0.5 + 1.5,
            )?;
            within(
                "blade_pivot z",
                self.blade_pivot[1],
                re + 0.02,
                self.slew_height,
            )?;
            within(
                "blade_cylinder x",
                self.blade_cylinder[0],
                bl * 0.5 + re + 0.02,
                bl * 0.5 + 1.5,
            )?;
            within(
                "blade_cylinder z",
                self.blade_cylinder[1],
                re + 0.02,
                self.slew_height,
            )?;
        }
        Ok(())
    }
}

/// A lug: a plate from a root edge (at `xr`, between `z0` and `z1`) out to
/// an eye of radius `re` round a pin at `c`, bored for the pin.
fn lug_plate(xr: f32, z: [f32; 2], c: Vec2, re: f32, bore: f32, y: [f32; 2]) -> MeshData {
    let mut out = vec![v2(xr, z[1]), v2(xr, z[0])];
    out.extend(arc(c, re, -110f32.to_radians(), 110f32.to_radians(), 10));
    plate_xz(&out, &[circle(c, bore, 10)], y[0], y[1], 0.003)
}

pub(crate) fn carbody(t: &Carbody, o: &mut Out) {
    let [bl, bw, bh] = t.body.map(|v| v as f32);
    let (hx, hy) = (bl * 0.5, bw * 0.5);
    let top = t.slew_height as f32;
    let rh = t.ring_h();
    let z1 = top - rh;
    let z0 = z1 - bh;
    let cut = 0.22 * hx.min(hy);
    // Centre box, corners cut, edges broken.
    o.add(
        "body",
        bevel_prism(&crect(hx, hy, cut), z0, z1, 0.012, 0.012),
    );
    // Turntable seat on the deck, the slew ring on it: outer race low with
    // the bolts, inner race up to the slew height.
    let rd = t.ring_diameter as f32 * 0.5;
    let seat = lathe(
        &[
            (0.0, z1 - 0.004),
            (rd + 0.02, z1 - 0.004),
            (rd + 0.02, z1 + 0.3 * rh - 0.004),
            (rd + 0.012, z1 + 0.3 * rh),
            (0.0, z1 + 0.3 * rh),
        ],
        48,
    );
    o.add("body", seat);
    let step = top - (0.3 * rh).min(0.014);
    let ring = [
        v2(0.72 * rd, z1 + 0.3 * rh - 0.003),
        v2(rd, z1 + 0.3 * rh - 0.003),
        v2(rd, step - 0.003),
        v2(rd - 0.003, step),
        v2(0.88 * rd, step),
        v2(0.87 * rd, top - 0.002),
        v2(0.868 * rd, top),
        v2(0.72 * rd, top),
    ];
    o.add("ring", revolve_loop(&ring, 48));
    let bd = ((top - step) / 0.7).min(0.035 * rd).max(0.006);
    let mut metal = MeshData::default();
    for k in 0..t.ring_bolts {
        let p = (Vec2::from_angle(TAU * (k as f32 + 0.5) / t.ring_bolts as f32) * 0.94 * rd)
            .extend(step);
        merge(&mut metal, at(hex(1.5 * bd, -0.002, 0.6 * bd, 0.0, 0.0), p));
    }
    // The swivel joint in the middle of the ring.
    let rs = 0.2 * rd;
    merge(
        &mut metal,
        lathe(
            &[
                (0.0, z1 + 0.3 * rh - 0.003),
                (1.3 * rs, z1 + 0.3 * rh - 0.003),
                (1.3 * rs, z1 + 0.45 * rh),
                (rs, z1 + 0.5 * rh),
                (rs, top - 0.012),
                (0.9 * rs, top - 0.006),
                (0.0, top - 0.006),
            ],
            20,
        ),
    );
    o.add("metal", metal);
    // Legs to the track frames: deep at the box, falling to the frames'
    // beams, tops sloped so mud runs off.
    let y_tip = t.gauge as f32 * 0.5 - t.frame_width as f32 * 0.5 + 0.006;
    let [f0, f1] = t.frame_z.map(|v| v as f32);
    let reach = t.leg_reach as f32;
    let section = |xc: f32, half: f32, za: f32, zb: f32, y: f32| -> Vec<Vec3> {
        let c = 0.014f32.min(0.3 * (zb - za));
        crect(half, (zb - za) * 0.5, c)
            .into_iter()
            .map(|p| Vec3::new(xc + p.x, y, (za + zb) * 0.5 + p.y))
            .collect()
    };
    for sx in [1.0f32, -1.0] {
        for sy in [1.0f32, -1.0] {
            let (x_root, half_root) = match t.legs {
                Legs::X => (sx * (hx - cut) * 0.55, (hx * 0.42).min(0.2)),
                Legs::H => (sx * reach, (hx * 0.3).min(0.16)),
            };
            let half_tip = half_root * 0.62;
            let leg = loft(&[
                section(x_root, half_root, z0 + 0.012, z1 - 0.02, sy * (hy - 0.03)),
                section(sx * reach, half_tip, f0 + 0.008, f1 - 0.006, sy * y_tip),
            ]);
            o.add("body", leg);
        }
    }
    // An access cover on each side of the box, four bolts.
    let (cw, ch) = ((hx - cut) * 0.42, 0.3 * bh);
    for sy in [1.0f32, -1.0] {
        let q = if sy > 0.0 {
            q_y()
        } else {
            q_y() * Quat::from_rotation_x(PI)
        };
        let c = Vec3::new(0.0, sy * hy, z0 + 0.5 * bh);
        o.add(
            "body",
            place(
                bevel_prism(&crect(cw, ch, 0.012), -0.003, 0.005, 0.0, 0.002),
                q,
                c,
            ),
        );
        for (dx, dz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            let p = c + Vec3::new(dx * (cw - 0.022), sy * 0.005, dz * (ch - 0.018));
            for (_, b) in fastener(0.008, BoltStyle::Hex, false) {
                o.add("metal", place(b, q, p));
            }
        }
    }
    // A cover on the rear between the tie-down eyes.
    {
        let q = Quat::from_rotation_y(-FRAC_PI_2);
        let c = Vec3::new(-hx, 0.0, z0 + 0.5 * bh);
        let (cw, ch) = ((hy - cut) * 0.38, 0.3 * bh);
        o.add(
            "body",
            place(
                bevel_prism(&crect(ch, cw, 0.012), -0.003, 0.005, 0.0, 0.002),
                q,
                c,
            ),
        );
        for (dy, dz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            let p = c + Vec3::new(-0.005, dy * (cw - 0.02), dz * (ch - 0.018));
            for (_, b) in fastener(0.008, BoltStyle::Hex, false) {
                o.add("metal", place(b, q, p));
            }
        }
    }
    // Tie-down eyes on the rear.
    let pd = t.pin_diameter as f32;
    for sy in [1.0f32, -1.0] {
        let y = sy * (hy - cut) * 0.6;
        let c = v2(-hx - 1.3 * pd, z0 + 0.35 * bh);
        let mut out = vec![
            v2(-hx + 0.012, z0 + 0.12 * bh),
            v2(-hx + 0.012, z0 + 0.58 * bh),
        ];
        out.extend(arc(c, 1.1 * pd, 70f32.to_radians(), 290f32.to_radians(), 8));
        o.add(
            "lug",
            plate_xz(&out, &[circle(c, 0.55 * pd, 8)], y - 0.007, y + 0.007, 0.0),
        );
    }
    if !t.blade {
        return;
    }
    // Blade arm lugs: a pair of plates each side, bored for the pin, a
    // boss round the bore on each outer face.
    let re = 1.6 * pd;
    let bore = 0.5 * pd + 0.001;
    let tl = (0.6 * pd).max(0.014);
    let gap = 1.6 * pd;
    let pivot = v2(t.blade_pivot[0] as f32, t.blade_pivot[1] as f32);
    let front = |y: f32| hx - (y.abs() - (hy - cut)).max(0.0);
    let boss = |c: Vec2, y: f32, s: f32| -> MeshData {
        place(
            revolve_loop(
                &[
                    v2(bore, -0.002),
                    v2(1.25 * pd, -0.002),
                    v2(1.25 * pd, 0.005),
                    v2(1.15 * pd, 0.008),
                    v2(bore, 0.008),
                ],
                16,
            ),
            if s >= 0.0 {
                q_y()
            } else {
                q_y() * Quat::from_rotation_x(PI)
            },
            Vec3::new(c.x, y, c.y),
        )
    };
    for sy in [1.0f32, -1.0] {
        let yc = sy * t.blade_spacing as f32 * 0.5;
        for s in [1.0f32, -1.0] {
            let (ya, yb) = (yc + s * gap * 0.5, yc + s * (gap * 0.5 + tl));
            let xr = front(ya.abs().max(yb.abs())) - 0.015;
            o.add(
                "lug",
                lug_plate(
                    xr,
                    [z0 + 0.012, z1 - 0.2 * bh],
                    pivot,
                    re,
                    bore,
                    [ya.min(yb), ya.max(yb)],
                ),
            );
            o.add("lug", boss(pivot, yb, s));
        }
    }
    // Blade cylinder lug: a pair of plates on the front, high in the middle.
    let cyl = v2(t.blade_cylinder[0] as f32, t.blade_cylinder[1] as f32);
    let gap = 1.3 * pd;
    for s in [1.0f32, -1.0] {
        let (ya, yb) = (s * gap * 0.5, s * (gap * 0.5 + tl));
        o.add(
            "lug",
            lug_plate(
                hx - 0.015,
                [z1 - 0.62 * bh, z1 - 0.012],
                cyl,
                0.9 * re,
                bore,
                [ya.min(yb), ya.max(yb)],
            ),
        );
        o.add("lug", boss(cyl, yb, s));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::custom::{build, CustomMachine};
    use crate::generators::{expand, Detail};
    use vs_kernel::preview::PreviewKernel;

    fn detail(json: &str) -> Detail {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    #[ignore = "prints sizes"]
    fn sizes() {
        for json in [
            r#"{"kind":"tyre"}"#,
            r#"{"kind":"tyre","tread":"rib"}"#,
            r#"{"kind":"sprocket"}"#,
            r#"{"kind":"idler"}"#,
            r#"{"kind":"track_roller"}"#,
            r#"{"kind":"track_frame"}"#,
            r#"{"kind":"carbody"}"#,
        ] {
            let d = detail(json);
            let v: Vec<String> = expand(&d)
                .unwrap()
                .iter()
                .map(|(r, m)| format!("{r} {}", m.indices.len() / 3))
                .collect();
            println!("{json}: {} = {}", tris(&d), v.join(", "));
        }
        for style in ["steel", "rubber"] {
            println!(
                "{style} shoe {}",
                shoe(&track(style, 0.09, 0.3)).indices.len() / 3
            );
        }
    }

    fn tris(d: &Detail) -> usize {
        d.check().unwrap();
        expand(d)
            .unwrap()
            .iter()
            .map(|(_, m)| m.indices.len() / 3)
            .sum()
    }

    fn track(style: &str, pitch: f64, width: f64) -> CrawlerTrack {
        serde_json::from_value(serde_json::json!({
            "name": "t", "parent": "u", "rear": [-0.8, 0.25], "front": [0.8, 0.25],
            "rear_radius": 0.2, "front_radius": 0.2, "y": 0.6, "shoe_width": width,
            "shoe_pitch": pitch, "style": style, "material": "m"
        }))
        .unwrap()
    }

    /// Some of the geometry within `r` of `p`.
    fn material_near(d: &Detail, p: [f64; 3], r: f64) -> bool {
        let p = Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32);
        expand(d).unwrap().iter().any(|(_, m)| {
            m.positions
                .iter()
                .any(|v| Vec3::from(*v).distance(p) <= r as f32)
        })
    }

    /// The mini excavator's undercarriage: carbody, two track frames, the
    /// wheels at the frames' anchors, rubber tracks.
    fn mini() -> serde_json::Value {
        use serde_json::json;
        let f = TrackFrame::default();
        let c = Carbody::default();
        let (pitch, tip, w) = (f.shoe_pitch, f.shoe_height, 0.3);
        let g = 0.36 * w;
        let mut parts = vec![json!({
            "name": "undercarriage", "material": "frame",
            "details": [
                {"kind": "carbody", "materials": {"ring": "steel", "metal": "steel", "lug": "steel"}},
                {"kind": "track_frame", "side": "left", "position": [0, c.gauge / 2.0, 0],
                 "materials": {"metal": "steel", "housing": "motor", "guard": "guard"}},
                {"kind": "track_frame", "side": "right", "position": [0, -c.gauge / 2.0, 0],
                 "materials": {"metal": "steel", "housing": "motor", "guard": "guard"}},
            ]
        })];
        let mut tracks = Vec::new();
        for (side, sy) in [("l", 1.0), ("r", -1.0)] {
            let y = sy * c.gauge / 2.0;
            let rot = if sy > 0.0 { 0 } else { 180 };
            let tr = format!("track_{side}");
            let mut rear = [0.0; 2];
            let mut front = [0.0; 2];
            for (name, p) in f.anchors() {
                let (det, radius) = if name == "sprocket_axle" {
                    rear = [p[0], p[2]];
                    (
                        json!({"kind": "sprocket", "diameter": f.sprocket_diameter, "teeth": 14,
                               "width": 0.04, "hub_width": 2.0 * f.hub_clear, "tooth_height": 0.004}),
                        f.sprocket_diameter / 2.0,
                    )
                } else if name == "idler_axle" {
                    front = [p[0], p[2]];
                    (
                        json!({"kind": "idler", "diameter": f.idler_diameter, "width": f.idler_width, "groove": g}),
                        f.idler_diameter / 2.0 + 0.26 * pitch,
                    )
                } else if name.starts_with("roller") {
                    (
                        json!({"kind": "track_roller", "diameter": f.roller_diameter, "width": f.roller_width, "groove": g}),
                        f.roller_diameter / 2.0 + 0.26 * pitch,
                    )
                } else {
                    (
                        json!({"kind": "track_roller", "diameter": f.carrier_diameter, "width": 0.16, "groove": g}),
                        f.carrier_diameter / 2.0 + 0.26 * pitch,
                    )
                };
                let mut det = det;
                det["rotation_deg"] = json!([0, 0, rot]);
                det["materials"] = json!({"metal": "steel"});
                parts.push(json!({
                    "name": format!("{name}_{side}"), "parent": "undercarriage", "material": "wheel",
                    "position": [p[0], y, p[2]],
                    "spins_with": {"track": tr, "radius": radius},
                    "details": [det]
                }));
            }
            tracks.push(json!({
                "name": tr, "parent": "undercarriage", "rear": rear, "front": front,
                "rear_radius": f.sprocket_diameter / 2.0,
                "front_radius": f.idler_diameter / 2.0 + 0.26 * pitch,
                "y": y, "shoe_width": w, "shoe_pitch": pitch, "grouser_height": tip,
                "style": "rubber", "material": "rubber"
            }));
        }
        json!({
            "materials": [
                {"name": "frame", "color": [0.1, 0.1, 0.1]},
                {"name": "guard", "color": [0.12, 0.1, 0.1]},
                {"name": "steel", "color": [0.5, 0.5, 0.5]},
                {"name": "motor", "color": [0.2, 0.2, 0.2]},
                {"name": "wheel", "color": [0.3, 0.3, 0.3]},
                {"name": "rubber", "color": [0.05, 0.05, 0.05]},
            ],
            "parts": parts,
            "tracks": tracks
        })
    }

    #[test]
    fn shoes_fit_the_games_limit_and_are_closed() {
        for style in ["steel", "rubber"] {
            for (pitch, width) in [
                (0.09, 0.3),
                (0.19, 0.6),
                (0.1, 0.23),
                (0.26, 0.9),
                (0.05, 0.18),
            ] {
                let t = track(style, pitch, width);
                let m = shoe(&t);
                let n = m.indices.len() / 3;
                assert!(n <= MAX_SHOE_TRIS, "{style} {pitch}: {n} triangles");
                assert!(n >= 100, "{style} {pitch}: {n} triangles is a box");
                assert!(volume6(&m) > 0.0, "{style} {pitch}: inside out");
                assert_eq!(shoe_export(&t).indices.len(), m.indices.len());
                // It rests on its lug or grouser tips.
                let top = m.positions.iter().map(|p| p[2]).fold(f32::MIN, f32::max);
                assert!(
                    (top as f64 - tip_height(&t)).abs() < 1e-4,
                    "{style}: tip at {top}"
                );
            }
        }
    }

    #[test]
    fn a_rubber_belt_stays_whole_round_the_wheels() {
        // Next door's carcass covers the joint through the tightest wrap.
        let t = track("rubber", 0.09, 0.3);
        let (zi, zo, _) = belt_levels(&t);
        assert!(zo > 0.0 && zi < 0.0);
        let m = shoe(&t);
        let far = m.positions.iter().map(|p| p[0]).fold(f32::MIN, f32::max);
        assert!(far > 0.045 + 0.01, "the ends reach past the joint: {far}");
    }

    #[test]
    fn old_wheel_settings_still_parse() {
        for json in [
            r#"{"kind":"tyre","diameter":1.6,"width":0.5,"tread":"rib","nuts":10,"rim_diameter":0.9}"#,
            r#"{"kind":"track_roller","diameter":0.25,"width":0.35}"#,
            r#"{"kind":"idler","diameter":0.7,"width":0.4}"#,
            r#"{"kind":"sprocket","diameter":0.7,"teeth":25,"width":0.08,"hub_width":0.3}"#,
        ] {
            assert!(tris(&detail(json)) > 300, "{json}");
        }
    }

    #[test]
    fn triangle_budgets() {
        for json in [
            r#"{"kind":"track_frame"}"#,
            r#"{"kind":"track_frame","side":"right","rollers":9,"carriers":2,"length":3.6,"sprocket_diameter":0.66,"idler_diameter":0.56,"roller_diameter":0.17,"carrier_diameter":0.12,"shoe_pitch":0.19,"shoe_height":0.1,"beam_width":0.36,"beam_height":0.2,"idler_width":0.3,"roller_width":0.32,"hub_clear":0.1}"#,
        ] {
            let n = tris(&detail(json));
            assert!((2500..8000).contains(&n), "{json}: {n} triangles");
        }
        for json in [
            r#"{"kind":"carbody"}"#,
            r#"{"kind":"carbody","legs":"h","leg_reach":0.2,"blade":false}"#,
            r#"{"kind":"carbody","ring_bolts":48}"#,
            r#"{"kind":"carbody","gauge":2.4,"slew_height":1.0,"ring_diameter":1.3,"ring_bolts":40,"body":[1.6,1.4,0.45],"leg_reach":0.9,"frame_width":0.36,"frame_z":[0.36,0.56],"blade":false}"#,
        ] {
            let n = tris(&detail(json));
            assert!((1200..6000).contains(&n), "{json}: {n} triangles");
        }
        for json in [
            r#"{"kind":"tyre"}"#,
            r#"{"kind":"tyre","tread":"rib"}"#,
            r#"{"kind":"tyre","diameter":2.5,"width":0.8,"nuts":12}"#,
            r#"{"kind":"tyre","tread":"rib","nuts":16,"holes":12}"#,
            r#"{"kind":"tyre","diameter":0.7,"width":0.22,"nuts":5,"holes":0}"#,
        ] {
            let n = tris(&detail(json));
            assert!((3000..7000).contains(&n), "{json}: {n} triangles");
        }
        // A whole rubber track run, one side.
        let m: CustomMachine = serde_json::from_value(mini()).unwrap();
        let t = &m.tracks[0];
        let n = (crate::custom::track_length(t) / t.shoe_pitch).round() as usize;
        let run = n * shoe(t).indices.len() / 3;
        assert!(run < 25_000, "{n} shoes, {run} triangles");
    }

    #[test]
    fn anchors_are_where_the_geometry_is() {
        let f = TrackFrame::default();
        let d = Detail::TrackFrame(f.clone());
        let a = f.anchors();
        assert_eq!(a.len(), 2 + f.rollers + f.carriers);
        for (name, p) in &a {
            // An axle boss, fork eye, post or the final drive round every
            // axle (the wheels themselves are the machine's own parts).
            let r = match *name {
                "sprocket_axle" => 0.6 * f.sprocket_diameter / 2.0,
                "idler_axle" => f.idler_width / 2.0 + 0.03,
                n if n.starts_with("roller") => f.roller_width / 2.0 + 0.03,
                _ => 0.03,
            };
            assert!(material_near(&d, *p, r), "nothing at {name} {p:?}");
        }
        // The exact places, from the sizes.
        let get = |n: &str| a.iter().find(|x| x.0 == n).unwrap().1;
        let inner = f.shoe_height + 0.26 * f.shoe_pitch;
        let close = |a: f64, b: f64| (a - b).abs() < 1e-5;
        assert!(close(get("sprocket_axle")[0], -f.length / 2.0));
        assert!(close(
            get("sprocket_axle")[2],
            f.shoe_height + f.sprocket_diameter / 2.0
        ));
        assert!(close(get("idler_axle")[0], f.length / 2.0));
        assert!(close(get("idler_axle")[2], inner + f.idler_diameter / 2.0));
        assert!(close(get("roller_1")[2], inner + f.roller_diameter / 2.0));
        assert!(get("roller_1")[0] < get("roller_4")[0]);
        // The carbody's legs land on the default frame's beam.
        let c = Carbody::default();
        let [b0, b1] = f.beam_z();
        assert!(
            (c.frame_z[0] - b0).abs() < 0.02 && (c.frame_z[1] - b1).abs() < 0.02,
            "{b0} {b1}"
        );
        assert_eq!(c.frame_width, f.beam_width);
        let d = Detail::Carbody(c.clone());
        for (name, p) in c.anchors() {
            match name {
                // Pins: the lug's eye is round the anchor (the bore is the
                // pin's), plates either side of it.
                "blade_pin_l" | "blade_pin_r" | "blade_cylinder_lug" => {
                    assert!(
                        material_near(&d, p, 2.2 * c.pin_diameter),
                        "no lug at {name}"
                    );
                    assert!(
                        !material_near(&d, p, 0.45 * c.pin_diameter),
                        "no bore at {name}"
                    );
                }
                "slew_centre" => assert!(material_near(&d, p, 0.03), "no ring seat at {name}"),
                _ => {}
            }
        }
        assert!(!Carbody { blade: false, ..c }
            .anchors()
            .iter()
            .any(|a| a.0.starts_with("blade")));
    }

    #[test]
    fn a_right_frame_is_the_left_one_mirrored() {
        let l = expand(&detail(r#"{"kind":"track_frame"}"#)).unwrap();
        let r = expand(&detail(r#"{"kind":"track_frame","side":"right"}"#)).unwrap();
        let ext = |v: &[(String, MeshData)], role: &str| -> (f32, f32) {
            let m = &v.iter().find(|x| x.0 == role).unwrap().1;
            m.positions
                .iter()
                .fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p[1]), a.1.max(p[1])))
        };
        // The final drive points inboard: -Y on the left, +Y on the right.
        let (a, b) = (ext(&l, "housing"), ext(&r, "housing"));
        assert!(a.1 < 0.0 && b.0 > 0.0, "{a:?} {b:?}");
        assert!((a.0 + b.1).abs() < 1e-5);
        for (_, m) in &r {
            // Still right side out after mirroring.
            assert!(volume6(m) > 0.0);
        }
    }

    #[test]
    fn bad_settings_are_refused() {
        for (json, want) in [
            (r#"{"kind":"track_frame","rollers":10}"#, "do not fit"),
            (r#"{"kind":"track_frame","beam_height":0.2}"#, "top run"),
            (r#"{"kind":"track_frame","rollers":0}"#, "rollers must be"),
            (r#"{"kind":"carbody","body":[0.7,1.2,0.2]}"#, "body width"),
            (
                r#"{"kind":"carbody","blade_pivot":[0.3,0.2]}"#,
                "blade_pivot x",
            ),
        ] {
            let e = detail(json).check().unwrap_err();
            assert!(e.contains(want), "{json}: {e}");
        }
    }

    #[test]
    fn doc_names_every_kind_and_setting() {
        for (kind, d) in [
            (
                "track_frame",
                serde_json::to_value(TrackFrame::default()).unwrap(),
            ),
            ("carbody", serde_json::to_value(Carbody::default()).unwrap()),
        ] {
            assert!(DOC.contains(&format!("- {kind}:")), "{kind}");
            for k in d.as_object().unwrap().keys() {
                assert!(DOC.contains(k.as_str()), "{kind}.{k} missing from DOC");
            }
        }
        for a in TrackFrame::default()
            .anchors()
            .iter()
            .chain(Carbody::default().anchors().iter())
        {
            let n = a.0.trim_end_matches(|c: char| c.is_ascii_digit());
            assert!(DOC.contains(n), "anchor {} missing from DOC", a.0);
        }
        // The examples in the doc are real.
        for json in [
            r#"{"kind":"track_frame","position":[0,0.625,0],"side":"left"}"#,
            r#"{"kind":"carbody","gauge":1.25}"#,
        ] {
            assert!(DOC.contains(json));
            let d: crate::generators::PartDetail = serde_json::from_str(json).unwrap();
            d.kind.check().unwrap();
        }
    }

    #[test]
    fn the_mini_undercarriage_passes_the_rules() {
        let m: CustomMachine = serde_json::from_value(mini()).unwrap();
        let s = build(&mut PreviewKernel::new(), &m).unwrap();
        let v = vs_scene::rules::check(&s, &Default::default());
        assert!(v.is_empty(), "{}", vs_scene::rules::report(&v));
        // It stands on the ground, and nothing but the tracks touches it.
        let world = s.world_transforms(&s.default_pose());
        let mut low = f32::MAX;
        let mut low_other = f32::MAX;
        for (i, n) in s.nodes.iter().enumerate() {
            for sf in &n.surfaces {
                for p in &sf.mesh.positions {
                    let z = world[i].transform_point3(Vec3::from(*p)).z;
                    if n.name.ends_with("_shoe") {
                        low = low.min(z);
                    } else {
                        low_other = low_other.min(z);
                    }
                }
            }
        }
        // (A shoe turning onto a wheel dips its far lug a few mm.)
        assert!(
            low < 0.001 && low > -0.006,
            "the tracks' lowest point is at {low}"
        );
        assert!(
            low_other > 0.02,
            "something else reaches down to {low_other}"
        );
        let total: usize = s
            .nodes
            .iter()
            .flat_map(|n| &n.surfaces)
            .map(|sf| sf.mesh.indices.len() / 3)
            .sum();
        assert!(total < 90_000, "{total} triangles for the undercarriage");
    }
}
