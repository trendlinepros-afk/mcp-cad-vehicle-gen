//! The excavator front as large ready-made pieces: boom, stick, bucket,
//! bucket links, the mini excavator's swing bracket, a dozer blade and
//! clamped hose runs. Each is a `Detail` kind with many settings, built in
//! its own frame with the pins along Y, and lists its `anchors` (pin
//! centres, cylinder lugs, hose points) so a machine can hang the next
//! part, hinge and cylinder on exact points.
//!
//! Pure mesh. Box sections are one closed shell (plates standing proud or
//! inset by a visible step); everything bolted or welded on is seated a
//! few millimetres into it.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Mat3, Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};
use vs_scene::MeshData;

use crate::generators::{self as g, BoltStyle, Out};
use crate::profile;
use crate::smooth::{merge, place};

/// A compact reference of the excavator-front pieces, for Claude.
pub const DOC: &str = r#"EXCAVATOR FRONT PIECES: large ready-made details. Use one per part at position [0,0,0] with no rotation: the piece's frame is then the part's frame, its pins lie along Y, and its anchors (metres, in that frame) are where child parts, hinges (axis "y") and cylinder points go. Sizes left out follow the piece's length (L below). `cylinder_radius` settings: give the `radius` of the machine cylinder that pins there, so the lug fits its eye. A child hangs at an angle with its hinge's default_deg (positive turns +X down). Every pin has a flanged head each end with a small flag plate across it held by one bolt: role `keeper` (painted with the part unless mapped).
- boom: welded box boom with a gooseneck. Foot pin at the origin, tip pin at [length,0,0], knee above. length (2.4 pin to pin), rise (0.5 knee of the centre line above the pin line), knee_at (0.42 of length), knee_radius, depth_foot, depth_knee, depth_tip, width (0.075 L), plate (plate thickness: the step between plates), side_plates inset|proud, style under_slung (one cylinder lug under the belly: minis) | twin (pin stubs on both sides for two cylinders: large machines), pin_diameter, fork_depth, cylinder_lug_at (0.36 of the length), cylinder_lug_drop, cylinder_radius (0.018 L), stick_cylinder_lug_at (0.5), stick_cylinder_radius (0.016 L), hose_points (5), knee_plates (true: fish plates welded on the sides over the knee), hoses (true: draws the standard lines itself; map roles tube, hose and clamp: hose_count (4) steel tubes of hose_diameter (0.005 L), half on each side (twin: all on +Y), in clamps under the top edge. On +Y they go on as hoses to a swivel block on the tip pin's own axis, where the stick's hoses begin, so they stay joined at every angle; on -Y they end in a block beside the stick cylinder's foot: run two machine `hoses` from its anchors stick_port_1/_2 (dir [0.8,-0.2,0.6]) to that cylinder's ports base and head, or the lines end in the open; at the foot both sides end in swivels on the foot pin, where the swing_bracket's hoses begin (twin: a loop under the belly)), foot_swivel_y (0.0725 L: how far out the foot swivels sit). Roles body, pin, keeper, fitting, hose, tube, clamp. Anchors (defaults): foot_pin [0,0,0], tip_pin [2.4,0,0] (the stick's position), boom_cylinder_lug [0.911,0,0.159] (twin: boom_cylinder_lug_l/_r [0.845,+-0.132,0.365]), stick_cylinder_lug [1.231,0,0.653] (barrel end of the stick cylinder), hose_1..5 (on the +Y side face under the top edge: the points of a hose_run with normal [0,1,0]), swivel_tip, swivel_foot (the hose swivels; twin: loop_foot), stick_port_1/_2 (under_slung). With length, rise and the rest scaled together the anchors scale too. The foot boss is width + 0.0075 L wide; the tip fork is open by width - 0.0126 L.
- stick: tapered box dipper arm. Boom pin at the origin, bucket pin at [length,0,0], cylinders on +Z. length (1.4), depth (at the boom pin), depth_tip, width (0.1 L), plate, side_plates, ear [x,z] ([-0.2 L, 0.08 L]: rod pin of the stick cylinder, behind and above the boom pin), stick_cylinder_radius, bucket_cylinder_lug [x,z] ([0.2 L, 0.17 L]), bucket_cylinder_radius, link_pin [x,z] ([0.885 L, 0.03 L]: side links' pivot), pin_diameter, boss_width (width + 0.0043 L: boom pin boss, must fit the boom's fork), tip_width (width + 0.0143 L: bucket pin and link bosses; the bucket's ear_gap and the side links' gap go round it), hose_points (4), hoses (true: draws the standard lines itself; map roles tube, hose and clamp: hose_count (2) steel tubes of hose_diameter (0.0086 L) along the +Y side under the cylinder edge in clamps, their hoses going back to a swivel block on the boom pin's axis just outside the boom's), swivel_y (0.121 L: SET IT to the boom's swivel_tip y + 1.5 x the hose diameter when the boom's width isn't 0.129 x the stick's length). aux (false; true: return lines down the other side too and a capped pair of auxiliary quick couplers at the end of each: every modern mini has them). Roles body, pin, keeper, fitting, hose, tube, clamp. Anchors: boom_pin, cylinder_ear (= ear), bucket_cylinder_lug, link_pin, bucket_pin [length,0,0], hose_1.. (on the +Y side face under the cylinder edge: the points of a hose_run with normal [0,1,0]), swivel (its hose swivel, on the boom pin's axis), bucket_port_1/_2 (a block on the -Y side: run two machine `hoses` from them, dir [-0.7,-0.25,0.65], to the bucket cylinder's ports base and head).
- bucket: digging bucket, hollow. Bucket pin at the origin; at hinge angle 0 the floor runs on from the stick (+X), the mouth opens to -Z and the link pin is above at +Z; positive angles curl it in. width (0.45), tip_radius (R: 0.62 pin to cutting edge), depth (0.62 R: mouth to back), teeth (4 forged teeth on welded shanks that wrap the lip, a retaining pin through each; 0 = plain edge), tooth_style chisel|tiger|wide, tooth_length (chisel 0.25 R), ear_gap (0.265 R: inner distance of the ears = the stick's tip_width + 4 mm), pin_spacing (0.3 R bucket pin to link pin), pin_diameter, side_cutters (true: bolted plates, 3 bolts a side), wear_plate (true: under the heel), wear_strips (3), plate. Roles body, edge (bare steel: cutting edge, shanks, side cutters, wear plate and strips), teeth, pin, keeper, bolt. Anchors (defaults): bucket_pin [0,0,0], link_pin [-0.019,0,0.185] (pin_spacing x [-0.1,0,0.995]), cutting_edge [0.592,0,-0.217], lifting_eye.
- bucket_link: part h_link (tipping link from the bucket's link_pin to the cylinder's rod pin: boss between the bucket ears, fork round the rod eye) | side_links (two bars from the stick's link_pin to the rod pin, with both pins). First pin at the origin, the other at [length,0,0]. length (0.3), width (h_link: boss width = bucket ear_gap less 4 mm; side_links: SET IT to the stick's tip_width + 0.004, e.g. 0.164 for the default 1.4 m stick, or they cut into the stick; h_link: 0.16), cylinder_radius (bucket cylinder), pin_diameter, depth. Forged bars with rims and a web, and dust seals at the pins (role seal: black rubber). Roles body, pin, keeper, seal. Anchors: pin_a [0,0,0], pin_b [length,0,0]. Make them move with part `follow` (in place of a hinge): side_links: parent the stick, position its link_pin, "follow":{"kind":"reach","target":"bucket","point":<bucket link_pin>,"length":<side link length>,"reach":<h_link length>,"flip":true}; h_link: parent the bucket, position its link_pin, "follow":{"kind":"aim","target":"side_links","point":[<side link length>,0,0]} and "contacts":[{"with":"side_links","kind":"pin","point":[<h_link length>,0,0],"radius":0.07}]. List the bucket before both. The bucket cylinder then goes from the stick's bucket_cylinder_lug to side_links [length,0,0]. Lengths near 0.4 x and 0.44 x the bucket's tip_radius work.
- swing_bracket: a mini excavator's cast boom swing post (rounded casting: crowned cheeks, a rib and boss at the foot pin). Vertical swing pin on the Z axis through the origin (hinge axis "z"), boom foot fork in front above, boom cylinder base below it. height (0.21 between the house's hinge plates = house_shell's swing_pin_top z - swing_pin_bottom z; the casting's other sizes stay those of a 3-4 t machine unless set), boom_foot [x,z] (0.2,0.27), foot_gap (0.2: the boom's foot boss width + 4 mm), cylinder_base [x,z] (0.3,-0.03: well forward of the foot pin, or the boom cannot rise), cylinder_radius, pin_diameter, swing_pin_diameter, swing_lug [x,y,z] (none; [0.13,-0.225,-0.015] for the 0.21 m post: the ear for the boom swing cylinder. Set house_shell's swing_cylinder true and run a machine cylinder of radius ~0.036 from the house's swing_cylinder_base to this ear; it works the swing hinge, -45 to 65 degrees, right side of the machine), swing_cylinder_radius (0.72 x cylinder_radius), plate, hoses (true: a pair each side from a bulkhead on the cheek to a swivel on the boom foot pin's axis, where the boom's hoses begin), hose_diameter, swivel_y. Roles body, pin, keeper, fitting, hose, clamp. Anchors: swing_pin_top, swing_pin_bottom [0,0,+-height/2], boom_foot_pin, boom_cylinder_base, swivel, swing_cylinder_lug (if set).
- dozer_blade: curved moldboard on two push arms. Arm pins on the Y axis through the origin, blade toward +X. width (1.55), height (0.32), reach (0.62 pins to the moldboard), drop (0.2 cutting edge below the pins), curve (0.045 hollow of the moldboard), arm_spacing (0.4 = the carbody's blade_spacing), arm_depth, ribs (4), edge_segments (2), bolts (5 per segment), cylinder_lug [x,z] (rod pin behind the top of the moldboard), cylinder_radius (leave it out unless the blade cylinder is thicker than 0.04), pin_diameter, plate. Roles body, edge, bolt, pin, keeper. Anchors (defaults): arm_pin_l/_r [0,+-0.2,0], cylinder_lug [0.458,0,0.082], cutting_edge [0.652,0,-0.2].
- hose_run: parallel hoses or steel lines along a path, in clamp blocks, ending in fittings. points [[x,y,z],...] (2+: the middle of the bundle ON the surface it is clamped to), normal ([0,0,1] the way that surface faces), count (4), diameter (0.012), pitch (1.7 x diameter between hoses), clamp_spacing (0.3), ends fitting|block|plain, steel (false; true: the clamped lines are steel tubes, role tube, and only the loops are hose), start_loop / end_loop {length (0.3), droop (0.2), toward [x,y,z] ([0,0,-1]), strap (0)}: the hoses cross a joint as a rigid open loop that belongs to this part: past the first/last point they go on `length` along the run, turn toward `toward` and end `droop` to that side in a bulkhead block; `strap` is a plate under them from the block back that far, so a block hanging past the part's edge is still fixed to it (make it reach the part). Keep the loop outside what the next part sweeps. Every bend at least 6 diameters (plus half the bundle) or an error. Roles hose, tube, clamp, metal. Anchors: start, end, start_block, end_block (with loops). {"kind":"hose_run","points":[[0.3,0.09,0.2],[1.0,0.09,0.5],[1.8,0.09,0.3]],"normal":[0,1,0],"count":4,"end_loop":{"length":0.2,"droop":0.17,"toward":[0,0,1],"strap":0.14}}"#;

// ---------------------------------------------------------------------------
// Settings

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum SidePlates {
    #[default]
    Inset,
    Proud,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum BoomStyle {
    #[default]
    UnderSlung,
    Twin,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Boom {
    pub length: f64,
    pub rise: f64,
    pub knee_at: f64,
    pub knee_radius: Option<f64>,
    pub depth_foot: Option<f64>,
    pub depth_knee: Option<f64>,
    pub depth_tip: Option<f64>,
    pub width: Option<f64>,
    pub plate: Option<f64>,
    pub side_plates: SidePlates,
    pub style: BoomStyle,
    pub pin_diameter: Option<f64>,
    pub fork_depth: Option<f64>,
    pub cylinder_lug_at: f64,
    pub cylinder_lug_drop: Option<f64>,
    pub cylinder_radius: Option<f64>,
    pub stick_cylinder_lug_at: f64,
    pub stick_cylinder_radius: Option<f64>,
    pub hose_points: usize,
    pub hoses: bool,
    pub hose_count: usize,
    pub hose_diameter: Option<f64>,
    pub knee_plates: bool,
    pub foot_swivel_y: Option<f64>,
}

impl Default for Boom {
    fn default() -> Self {
        Self {
            length: 2.4,
            rise: 0.5,
            knee_at: 0.42,
            knee_radius: None,
            depth_foot: None,
            depth_knee: None,
            depth_tip: None,
            width: None,
            plate: None,
            side_plates: SidePlates::Inset,
            style: BoomStyle::UnderSlung,
            pin_diameter: None,
            fork_depth: None,
            cylinder_lug_at: 0.36,
            cylinder_lug_drop: None,
            cylinder_radius: None,
            stick_cylinder_lug_at: 0.5,
            stick_cylinder_radius: None,
            hose_points: 5,
            hoses: true,
            hose_count: 4,
            hose_diameter: None,
            knee_plates: true,
            foot_swivel_y: None,
        }
    }
}

// ---------------------------------------------------------------------------
// Checks

fn within(what: &str, v: f64, lo: f64, hi: f64) -> Result<(), String> {
    if v.is_finite() && v >= lo && v <= hi {
        Ok(())
    } else {
        Err(format!("{what} must be {lo:.3} to {hi:.3} (got {v})"))
    }
}

fn opt(what: &str, v: Option<f64>, lo: f64, hi: f64) -> Result<(), String> {
    match v {
        Some(v) => within(what, v, lo, hi),
        None => Ok(()),
    }
}

fn count(what: &str, v: usize, lo: usize, hi: usize) -> Result<(), String> {
    if (lo..=hi).contains(&v) {
        Ok(())
    } else {
        Err(format!("{what} must be {lo} to {hi} (got {v})"))
    }
}

// ---------------------------------------------------------------------------
// Mesh helpers

const HOSE_NAMES: [&str; 8] = [
    "hose_1", "hose_2", "hose_3", "hose_4", "hose_5", "hose_6", "hose_7", "hose_8",
];

fn left(d: Vec2) -> Vec2 {
    Vec2::new(-d.y, d.x)
}

/// (x, z) of the side drawing at `y`.
fn xz(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, y, p.y)
}

fn area(p: &[Vec2]) -> f32 {
    let n = p.len();
    (0..n).map(|i| p[i].perp_dot(p[(i + 1) % n])).sum::<f32>() * 0.5
}

thread_local! {
    /// Most segments round a circle for the piece being built (small
    /// pieces with many bosses take fewer, to stay in their budget).
    static SEG_CAP: std::cell::Cell<usize> = const { std::cell::Cell::new(56) };
}

/// Sets the segment cap until dropped.
struct SegCap(usize);

fn seg_cap(n: usize) -> SegCap {
    SegCap(SEG_CAP.with(|c| c.replace(n)))
}

impl Drop for SegCap {
    fn drop(&mut self) {
        SEG_CAP.with(|c| c.set(self.0));
    }
}

/// Segments round a circle of radius `r`: about 0.2 mm off the true curve.
fn segs(r: f32) -> usize {
    let step = 2.0 * (1.0 - 0.0002 / r.max(0.002)).clamp(-1.0, 1.0).acos();
    let cap = SEG_CAP.with(|c| c.get());
    (((TAU / step.max(0.05)).ceil() as usize).div_ceil(4) * 4).clamp(12, cap)
}

fn circle_pts(c: Vec2, r: f32) -> Vec<Vec2> {
    let n = segs(r);
    (0..n)
        .map(|k| c + Vec2::from_angle(TAU * k as f32 / n as f32) * r)
        .collect()
}

/// The outline stretched round circles (centre, radius): rounded ends
/// joined by straight tangents, counter-clockwise.
fn hull(circles: &[(Vec2, f32)]) -> Vec<Vec2> {
    let mut pts: Vec<Vec2> = Vec::new();
    for &(c, r) in circles {
        if r <= 1e-5 {
            pts.push(c);
        } else {
            pts.extend(circle_pts(c, r));
        }
    }
    pts.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    pts.dedup_by(|a, b| a.distance(*b) < 1e-6);
    let cross = |o: Vec2, a: Vec2, b: Vec2| (a - o).perp_dot(b - o);
    let mut h: Vec<Vec2> = Vec::new();
    for pass in 0..2 {
        let start = h.len();
        let it: Box<dyn Iterator<Item = &Vec2>> = if pass == 0 {
            Box::new(pts.iter())
        } else {
            Box::new(pts.iter().rev())
        };
        for &p in it {
            while h.len() >= start + 2 && cross(h[h.len() - 2], h[h.len() - 1], p) <= 1e-9 {
                h.pop();
            }
            h.push(p);
        }
        h.pop();
    }
    h
}

/// Per-vertex outward miter vectors of a counter-clockwise outline, the
/// smooth vertex normals, the edge normals, and which vertices are smooth.
struct Loop {
    p: Vec<Vec2>,
    miter: Vec<Vec2>,
    vn: Vec<Vec2>,
    en: Vec<Vec2>,
    soft: Vec<bool>,
}

impl Loop {
    fn new(outline: &[Vec2]) -> Self {
        let mut p: Vec<Vec2> = Vec::new();
        for &q in outline {
            if p.last().is_none_or(|l| l.distance(q) > 1e-6) {
                p.push(q);
            }
        }
        if p.len() > 1 && p[0].distance(p[p.len() - 1]) < 1e-6 {
            p.pop();
        }
        if area(&p) < 0.0 {
            p.reverse();
        }
        let n = p.len();
        let en: Vec<Vec2> = (0..n)
            .map(|i| {
                let d = (p[(i + 1) % n] - p[i]).normalize_or(Vec2::X);
                Vec2::new(d.y, -d.x)
            })
            .collect();
        let mut miter = Vec::with_capacity(n);
        let mut vn = Vec::with_capacity(n);
        let mut soft = Vec::with_capacity(n);
        for i in 0..n {
            let (a, b) = (en[(i + n - 1) % n], en[i]);
            let dot = a.dot(b);
            miter.push((a + b) / (1.0 + dot).max(0.3));
            vn.push((a + b).normalize_or(b));
            soft.push(dot > 0.8);
        }
        Self {
            p,
            miter,
            vn,
            en,
            soft,
        }
    }

    fn inset(&self, e: f32) -> Vec<Vec2> {
        (0..self.p.len())
            .map(|i| self.p[i] - self.miter[i] * e)
            .collect()
    }
}

/// One ring of a lofted prism: the outline moved inward by `e` at `y`,
/// shaded with the normal `a` x (outline normal) + `b` x Y.
#[derive(Clone, Copy)]
struct Row {
    e: f32,
    y: f32,
    a: f32,
    b: f32,
}

fn row(e: f32, y: f32, a: f32, b: f32) -> Row {
    Row { e, y, a, b }
}

/// A closed shell through rings of one outline (side drawing in X-Z, rings
/// along Y from the +Y cap to the -Y cap), capped flat at both ends.
/// Strips shade from one row's normal to the next, so a narrow bevel
/// between two flat faces reads as a rounded edge and the faces stay flat.
fn loft_rows(outline: &[Vec2], rows: &[Row]) -> MeshData {
    loft(outline, rows, true)
}

/// As `loft_rows`; without caps the rows close on themselves (a ring
/// section swept round the outline: weld beads).
fn loft(outline: &[Vec2], rows: &[Row], caps: bool) -> MeshData {
    let mut rows = rows.to_vec();
    if !caps {
        rows.push(rows[0]);
    }
    let rows = &rows[..];
    let lp = Loop::new(outline);
    let n = lp.p.len();
    let mut m = MeshData::default();
    if n < 3 || rows.len() < 2 {
        return m;
    }
    let pos = |i: usize, r: &Row| xz(lp.p[i] - lp.miter[i] * r.e, r.y);
    for w in rows.windows(2) {
        let (ra, rb) = (&w[0], &w[1]);
        if (ra.e - rb.e).abs() < 1e-7 && (ra.y - rb.y).abs() < 1e-7 {
            continue;
        }
        for i in 0..n {
            let j = (i + 1) % n;
            let ni = if lp.soft[i] { lp.vn[i] } else { lp.en[i] };
            let nj = if lp.soft[j] { lp.vn[j] } else { lp.en[i] };
            let nrm = |v: Vec2, r: &Row| Vec3::new(v.x * r.a, r.b, v.y * r.a).normalize_or(Vec3::Y);
            let q = [pos(i, ra), pos(j, ra), pos(j, rb), pos(i, rb)];
            let nq = [nrm(ni, ra), nrm(nj, ra), nrm(nj, rb), nrm(ni, rb)];
            let face = (q[1] - q[0]).cross(q[3] - q[0]) + (q[2] - q[1]).cross(q[3] - q[1]);
            let want = nq[0] + nq[1] + nq[2] + nq[3];
            let base = m.positions.len() as u32;
            for k in 0..4 {
                m.positions.push(q[k].to_array());
                m.normals.push(nq[k].to_array());
            }
            if face.dot(want) >= 0.0 {
                m.indices
                    .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
            } else {
                m.indices
                    .extend([base, base + 2, base + 1, base, base + 3, base + 2]);
            }
        }
    }
    if !caps {
        return m;
    }
    for (r, up) in [(&rows[0], true), (&rows[rows.len() - 1], false)] {
        let ring = lp.inset(r.e);
        let tris = profile::triangulate(&ring, &[]);
        let base = m.positions.len() as u32;
        let ny = if up { 1.0 } else { -1.0 };
        for p in &ring {
            m.positions.push(xz(*p, r.y).to_array());
            m.normals.push([0.0, ny, 0.0]);
        }
        for t in tris {
            // (x, z) drawn counter-clockwise faces -Y.
            if up {
                m.indices.extend([base + t[0], base + t[2], base + t[1]]);
            } else {
                m.indices.extend([base + t[0], base + t[1], base + t[2]]);
            }
        }
    }
    m
}

/// A plate of the outline from y0 to y1 with bevelled edges.
fn plate_xz(outline: &[Vec2], y0: f32, y1: f32, c: f32) -> MeshData {
    let c = c.min((y1 - y0) * 0.45).max(0.0);
    loft_rows(
        outline,
        &[
            row(c, y1, 0.0, 1.0),
            row(0.0, y1 - c, 1.0, 0.0),
            row(0.0, y0 + c, 1.0, 0.0),
            row(c, y0, 0.0, -1.0),
        ],
    )
}

/// As `plate_xz` with truly rounded edges of radius `r` (castings).
fn cast_xz(outline: &[Vec2], y0: f32, y1: f32, r: f32) -> MeshData {
    let r = r.min((y1 - y0) * 0.45).max(1e-4);
    let steps = 3;
    let mut rows = Vec::new();
    for k in 0..=steps {
        let a = FRAC_PI_2 * k as f32 / steps as f32;
        rows.push(row(
            r * (1.0 - a.sin()),
            y1 - r + r * a.cos(),
            a.sin(),
            a.cos(),
        ));
    }
    for k in (0..=steps).rev() {
        let a = FRAC_PI_2 * k as f32 / steps as f32;
        rows.push(row(
            r * (1.0 - a.sin()),
            y0 + r - r * a.cos(),
            a.sin(),
            -a.cos(),
        ));
    }
    loft_rows(outline, &rows)
}

/// A casting of the outline from y0 to y1 whose face toward `out` (+1:
/// y1, -1: y0) falls away to the edge over a width `e` and height `c` (a
/// crowned face with a large soft edge); the other face has a small radius.
fn cast_soft(outline: &[Vec2], y0: f32, y1: f32, out: f32, e: f32, c: f32) -> MeshData {
    let c = c.min((y1 - y0) * 0.7).max(1e-4);
    let r = (0.25 * c).min((y1 - y0 - c) * 0.45).max(1e-4);
    let steps = 5;
    let mut soft = Vec::new();
    for k in 0..=steps {
        let a = FRAC_PI_2 * k as f32 / steps as f32;
        let nrm = Vec2::new(c * a.sin(), e * a.cos()).normalize_or(Vec2::Y);
        soft.push((e * (1.0 - a.sin()), c * (1.0 - a.cos()), nrm));
    }
    // (inset, distance below the soft face, normal across/along Y)
    let mut prof = soft;
    for k in (0..=2).rev() {
        let a = FRAC_PI_2 * k as f32 / 2.0;
        prof.push((
            r * (1.0 - a.sin()),
            (y1 - y0) - r + r * a.cos(),
            Vec2::new(a.sin(), -a.cos()),
        ));
    }
    let mut rows: Vec<Row> = prof
        .iter()
        .map(|&(inset, down, n)| {
            if out > 0.0 {
                row(inset, y1 - down, n.x, n.y)
            } else {
                row(inset, y0 + down, n.x, -n.y)
            }
        })
        .collect();
    if out < 0.0 {
        rows.reverse();
    }
    loft_rows(outline, &rows)
}

/// A welded box section of the outline, `w` wide, as one shell. Inset: the
/// flange plates (thickness `t`) run the full width and the side plates
/// sit back by `reveal`. Proud: the side plates (thickness `t`) carry the
/// outline and the flanges sit down between them by `reveal`.
fn box_section(
    outline: &[Vec2],
    w: f32,
    t: f32,
    reveal: f32,
    style: SidePlates,
    c: f32,
) -> MeshData {
    let h = w * 0.5;
    let rows = match style {
        SidePlates::Inset => {
            let ys = h - reveal;
            vec![
                row(t, ys, 0.0, 1.0),
                row(t, ys, -1.0, 0.0),
                row(t, h, -1.0, 0.0),
                row(t, h, 0.0, 1.0),
                row(c, h, 0.0, 1.0),
                row(0.0, h - c, 1.0, 0.0),
                row(0.0, -h + c, 1.0, 0.0),
                row(c, -h, 0.0, -1.0),
                row(t, -h, 0.0, -1.0),
                row(t, -h, -1.0, 0.0),
                row(t, -ys, -1.0, 0.0),
                row(t, -ys, 0.0, -1.0),
            ]
        }
        SidePlates::Proud => {
            let yi = h - t;
            vec![
                row(c, h, 0.0, 1.0),
                row(0.0, h - c, 1.0, 0.0),
                row(0.0, yi, 1.0, 0.0),
                row(0.0, yi, 0.0, -1.0),
                row(reveal, yi, 0.0, -1.0),
                row(reveal, yi, 1.0, 0.0),
                row(reveal, -yi, 1.0, 0.0),
                row(reveal, -yi, 0.0, 1.0),
                row(0.0, -yi, 0.0, 1.0),
                row(0.0, -yi, 1.0, 0.0),
                row(0.0, -h + c, 1.0, 0.0),
                row(c, -h, 0.0, -1.0),
            ]
        }
    };
    loft_rows(outline, &rows)
}

/// Fillet welds in the step of a box section (both sides): a three-sided
/// bead lying in the corner, its two toes on the plates.
fn box_welds(outline: &[Vec2], w: f32, t: f32, reveal: f32, style: SidePlates) -> MeshData {
    // No bigger than 5 mm: a bead is a detail on the plate, not a part.
    let r = (reveal * 0.5).min(t * 0.5).min(0.005);
    let mut m = MeshData::default();
    for s in [-1.0f32, 1.0] {
        let rows = match style {
            SidePlates::Inset => {
                let y = w * 0.5 - reveal;
                [
                    row(t + r, s * (y - 0.15 * r), -0.7, 0.7 * s),
                    row(t - 0.15 * r, s * (y + r), -0.7, 0.7 * s),
                    row(t - 0.3 * r, s * (y - 0.3 * r), -0.7, 0.7 * s),
                ]
            }
            SidePlates::Proud => {
                let y = w * 0.5 - t;
                [
                    row(reveal - r, s * (y + 0.15 * r), 0.7, -0.7 * s),
                    row(reveal + 0.15 * r, s * (y - r), 0.7, -0.7 * s),
                    row(reveal + 0.3 * r, s * (y + 0.3 * r), 0.7, -0.7 * s),
                ]
            }
        };
        merge(&mut m, loft(outline, &rows, false));
    }
    m
}

/// A plain round rod about Y at (x, z) `c` from y0 to y1, ends chamfered
/// a little (so the rules know it for a pin).
fn rod_y(c: Vec2, r: f32, y0: f32, y1: f32) -> MeshData {
    let f = 0.06 * r;
    place(
        g::lathe(
            &[
                (0.0, y0),
                (r - f, y0),
                (r, y0 + f),
                (r, y1 - f),
                (r - f, y1),
                (0.0, y1),
            ],
            12,
        ),
        g::q_y(),
        xz(c, 0.0),
    )
}

/// A round boss about Y at (x, z) `c` from y0 to y1, edges rounded.
fn boss(c: Vec2, r: f32, y0: f32, y1: f32) -> MeshData {
    let f = (0.18 * (y1 - y0)).min(r * 0.2).max(5e-4);
    place(
        g::rcyl(r, y0, y1, f, segs(r)),
        g::q_y(),
        Vec3::new(c.x, 0.0, c.y),
    )
}

/// Turns the generator frame (X, Y, Z) onto (`x`, Y x `x`..., Y): a piece
/// built lying on z = 0 then lies on a side face (normal +Y) along `x`.
fn on_side(dir: Vec2, sign: f32) -> Quat {
    let x = Vec3::new(dir.x, 0.0, dir.y).normalize_or(Vec3::X);
    let z = Vec3::Y * sign;
    let y = z.cross(x);
    Quat::from_mat3(&Mat3::from_cols(x, y, z))
}

/// A hinge pin along Y through (x, z) `c`, between the outer faces y0 and
/// y1 of what it holds, as every pin of the front is kept: a flanged head
/// each end with a keeper bar (role `keeper`) across it on two spacers
/// bolted into the boss face (along `keeper`, within `boss_r`).
fn pin_y(o: &mut Out, c: Vec2, y0: f32, y1: f32, d: f32, keeper: Vec2, boss_r: f32) {
    let q = g::q_y();
    let at = Vec3::new(c.x, 0.0, c.y);
    let n = segs(d * 0.5).clamp(20, 32);
    // A plain rod (the rules know it for a pin), ending inside the heads.
    let shaft = g::lathe(
        &[
            (0.0, y0 - 0.1 * d),
            (0.47 * d, y0 - 0.1 * d),
            (0.5 * d, y0 - 0.06 * d),
            (0.5 * d, y1 + 0.06 * d),
            (0.47 * d, y1 + 0.1 * d),
            (0.0, y1 + 0.1 * d),
        ],
        n,
    );
    o.add("pin", place(shaft, q, at));
    let rh = (boss_r - 0.42 * d).clamp(0.56 * d, 0.68 * d);
    let (lo, hi) = (y0 - 0.17 * d, y1 + 0.15 * d);
    for head in [
        [
            (0.0, lo),
            (rh - 0.04 * d, lo),
            (rh, lo + 0.04 * d),
            (rh, y0 + 0.003),
            (0.0, y0 + 0.003),
        ],
        [
            (0.0, y1 - 0.003),
            (rh, y1 - 0.003),
            (rh, hi - 0.04 * d),
            (rh - 0.04 * d, hi),
            (0.0, hi),
        ],
    ] {
        o.add("pin", place(g::lathe(&head, n), q, at));
    }
    // A flag plate welded across each head, held off the boss by a spacer
    // with one bolt: what stops the pin turning.
    let hl = (boss_r - 0.08 * d).clamp(rh + 0.3 * d, 1.25 * d);
    let dir = keeper.normalize_or(Vec2::X);
    let (ra, rb) = (0.34 * d, 0.2 * d);
    let flag = hull(&[(c, ra), (c + dir * (hl - rb), rb)]);
    for (s, face, end) in [(1.0f32, y1, hi), (-1.0, y0, lo)] {
        let qs = on_side(dir, s);
        let (a, b) = (end - s * 0.002, end + s * (0.1 * d - 0.002));
        o.add("keeper", plate_xz(&flag, a.min(b), a.max(b), 0.02 * d));
        let p = c + dir * (hl - rb);
        let post = g::rcyl(0.15 * d, -0.004, 0.16 * d, 0.01 * d, 10);
        o.add("keeper", place(post, qs, xz(p, face)));
        for (_, m) in g::fastener(0.2 * d, BoltStyle::Hex, true) {
            o.add("keeper", place(m, qs, xz(p, end + s * (0.1 * d - 0.003))));
        }
    }
}

/// A closed forged shape through cross-sections (`rings`: the same number
/// of points each, in the same order): shaded smooth along its length and
/// creased across the corners of the section, flat at both ends.
fn loft_sections(rings: &[Vec<Vec3>]) -> MeshData {
    let mut m = MeshData::default();
    let (nr, n) = (rings.len(), rings.first().map_or(0, |r| r.len()));
    if nr < 2 || n < 3 {
        return m;
    }
    let mid = |r: &[Vec3]| r.iter().copied().sum::<Vec3>() / r.len() as f32;
    let axis: Vec<Vec3> = rings.iter().map(|r| mid(r)).collect();
    let quad_n = |j: usize, i: usize| {
        let k = (i + 1) % n;
        let (a, b, c, d) = (rings[j][i], rings[j][k], rings[j + 1][k], rings[j + 1][i]);
        let nrm = ((c - a).cross(d - b)).normalize_or(Vec3::Y);
        let out = (a + b + c + d) * 0.25 - (axis[j] + axis[j + 1]) * 0.5;
        if nrm.dot(out) < 0.0 {
            -nrm
        } else {
            nrm
        }
    };
    for j in 0..nr - 1 {
        for i in 0..n {
            let k = (i + 1) % n;
            let here = quad_n(j, i);
            let blend = |jj: Option<usize>| match jj {
                Some(jj) if quad_n(jj, i).dot(here) > 0.75 => {
                    (quad_n(jj, i) + here).normalize_or(here)
                }
                _ => here,
            };
            let (n0, n1) = (
                blend(j.checked_sub(1)),
                blend((j + 2 < nr).then_some(j + 1)),
            );
            let q = [rings[j][i], rings[j][k], rings[j + 1][k], rings[j + 1][i]];
            let base = m.positions.len() as u32;
            for (p, nn) in q.iter().zip([n0, n0, n1, n1]) {
                m.positions.push(p.to_array());
                m.normals.push(nn.to_array());
            }
            if (q[1] - q[0]).cross(q[3] - q[0]).dot(here) >= 0.0 {
                m.indices
                    .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
            } else {
                m.indices
                    .extend([base, base + 2, base + 1, base, base + 3, base + 2]);
            }
        }
    }
    for (j, other) in [(0, 1), (nr - 1, nr - 2)] {
        let nrm = (axis[j] - axis[other]).normalize_or(Vec3::X);
        let base = m.positions.len() as u32;
        m.positions.push(axis[j].to_array());
        m.normals.push(nrm.to_array());
        for p in &rings[j] {
            m.positions.push(p.to_array());
            m.normals.push(nrm.to_array());
        }
        for i in 0..n as u32 {
            let (a, b) = (base + 1 + i, base + 1 + (i + 1) % n as u32);
            let (pa, pb) = (rings[j][i as usize], rings[j][(i as usize + 1) % n]);
            if (pa - axis[j]).cross(pb - axis[j]).dot(nrm) >= 0.0 {
                m.indices.extend([base, a, b]);
            } else {
                m.indices.extend([base, b, a]);
            }
        }
    }
    m
}

/// Two ear plates of one outline either side of y = 0 (inner faces `gap`
/// apart, each `t` thick).
fn ears(outline: &[Vec2], gap: f32, t: f32, c: f32) -> MeshData {
    let mut m = plate_xz(outline, gap * 0.5, gap * 0.5 + t, c);
    merge(&mut m, plate_xz(outline, -gap * 0.5 - t, -gap * 0.5, c));
    m
}

/// A grease nipple at `p` pointing along `dir`.
fn nipple(p: Vec3, dir: Vec3, af: f32) -> MeshData {
    place(
        g::grease_nipple(af, -0.25 * af),
        Quat::from_rotation_arc(Vec3::Z, dir.normalize_or(Vec3::Z)),
        p,
    )
}

/// A clevis for a cylinder eye: two ears from `base` points (seated into
/// what they stand on) round the pin at `p`, bosses and the pin.
#[allow(clippy::too_many_arguments)]
fn clevis(
    o: &mut Out,
    p: Vec2,
    base: &[(Vec2, f32)],
    r_ear: f32,
    gap: f32,
    t: f32,
    pin_d: f32,
    inner_boss: f32,
    keeper: Vec2,
) {
    let mut c = vec![(p, r_ear)];
    c.extend_from_slice(base);
    let outline = hull(&c);
    o.add("body", ears(&outline, gap, t, t * 0.12));
    let rb = (r_ear * 0.86).max(pin_d * 0.95);
    let bl = (0.3 * pin_d).max(t * 0.25);
    let half = gap * 0.5 + t;
    for s in [-1.0f32, 1.0] {
        let (a, b) = (s * (half - 0.003), s * (half + bl));
        o.add("body", boss(p, rb, a.min(b), a.max(b)));
        if inner_boss > 1e-4 {
            let (a, b) = (s * (gap * 0.5 + 0.003), s * (gap * 0.5 - inner_boss));
            o.add("body", boss(p, rb * 0.8, a.min(b), a.max(b)));
        }
    }
    pin_y(o, p, -half - bl, half + bl, pin_d, keeper, rb);
}

// ---------------------------------------------------------------------------
// Boom

/// The boom's centre line: straight, an arc at the knee, straight.
struct Gooseneck {
    p0: Vec2,
    u1: Vec2,
    a1: f32,
    c: Vec2,
    r: f32,
    th: f32,
    t1: Vec2,
    t2: Vec2,
    u2: Vec2,
    a2: f32,
}

impl Gooseneck {
    fn new(l: f32, kx: f32, rise: f32, r: f32) -> Self {
        let (p0, k, p2) = (Vec2::ZERO, Vec2::new(kx, rise), Vec2::new(l, 0.0));
        let (u1, u2) = ((k - p0).normalize(), (p2 - k).normalize());
        let th = u1.dot(u2).clamp(-1.0, 1.0).acos();
        if th < 1e-3 {
            return Self {
                p0,
                u1,
                a1: k.length(),
                c: k,
                r: 1.0,
                th: 0.0,
                t1: k,
                t2: k,
                u2,
                a2: p2.distance(k),
            };
        }
        let tan = (th * 0.5).tan();
        let tl = (r * tan).min(0.85 * k.length()).min(0.85 * p2.distance(k));
        let r = tl / tan;
        let (t1, t2) = (k - u1 * tl, k + u2 * tl);
        Self {
            p0,
            u1,
            a1: t1.length(),
            c: t1 - left(u1) * r,
            r,
            th,
            t1,
            t2,
            u2,
            a2: p2.distance(t2),
        }
    }

    fn total(&self) -> f32 {
        self.a1 + self.r * self.th + self.a2
    }

    /// Point and unit tangent at arc length `s`.
    fn eval(&self, s: f32) -> (Vec2, Vec2) {
        let arc = self.r * self.th;
        if s <= self.a1 {
            (self.p0 + self.u1 * s, self.u1)
        } else if s < self.a1 + arc {
            let rot = Vec2::from_angle(-(s - self.a1) / self.r);
            (self.c + rot.rotate(self.t1 - self.c), rot.rotate(self.u1))
        } else {
            (self.t2 + self.u2 * (s - self.a1 - arc), self.u2)
        }
    }
}

struct BoomGeom {
    line: Gooseneck,
    total: f32,
    k: f32,
    w: f32,
    t: f32,
    reveal: f32,
    d0: f32,
    dk: f32,
    d1: f32,
    pin_d: f32,
    fork: f32,
    cast: f32,
    r_bc: f32,
    r_sc: f32,
    drop: f32,
}

impl BoomGeom {
    fn new(b: &Boom) -> Self {
        let l = b.length as f32;
        let f = |v: Option<f64>, d: f32| v.map(|v| v as f32).unwrap_or(d);
        let line = Gooseneck::new(
            l,
            b.knee_at as f32 * l,
            b.rise as f32,
            f(b.knee_radius, 0.3 * l),
        );
        let k = l / 2.4;
        let t = f(b.plate, 0.0042 * l);
        let r_bc = f(b.cylinder_radius, 0.018 * l);
        Self {
            total: line.total(),
            line,
            k,
            w: f(b.width, 0.075 * l),
            t,
            reveal: t * 0.7,
            d0: f(b.depth_foot, 0.092 * l),
            dk: f(b.depth_knee, 0.155 * l),
            d1: f(b.depth_tip, 0.075 * l),
            pin_d: f(b.pin_diameter, 0.019 * l),
            fork: f(b.fork_depth, 0.07 * l),
            cast: 0.004 * k,
            r_bc,
            r_sc: f(b.stick_cylinder_radius, 0.016 * l),
            drop: f(b.cylinder_lug_drop, 2.0 * r_bc),
        }
    }

    fn depth(&self, s: f32) -> f32 {
        // Straight tapers to the knee and on to the tip, blended over the
        // bend so the plates stay fair.
        let sk = self.line.a1 + 0.5 * self.line.r * self.line.th;
        let lin = |s: f32| {
            if s < sk {
                self.d0 + (self.dk - self.d0) * (s / sk)
            } else {
                self.dk + (self.d1 - self.dk) * ((s - sk) / (self.total - sk))
            }
        };
        let h = (0.5 * self.line.r * self.line.th).max(0.06 * self.total);
        let n = 6;
        (0..=n)
            .map(|i| lin((s + h * (2.0 * i as f32 / n as f32 - 1.0)).clamp(0.0, self.total)))
            .sum::<f32>()
            / (n + 1) as f32
    }

    /// Centre, tangent, upward normal and depth at arc length `s`.
    fn at(&self, s: f32) -> (Vec2, Vec2, Vec2, f32) {
        let (c, t) = self.line.eval(s);
        (c, t, left(t), self.depth(s))
    }

    fn top(&self, s: f32, out: f32) -> Vec2 {
        let (c, _, n, d) = self.at(s);
        c + n * (d * 0.5 + out)
    }

    fn bot(&self, s: f32, out: f32) -> Vec2 {
        let (c, _, n, d) = self.at(s);
        c - n * (d * 0.5 + out)
    }

    /// Where the box ends and the tip fork begins.
    fn body_end(&self) -> f32 {
        self.total - self.fork
    }

    /// The +Y side face.
    fn face_y(&self, style: SidePlates) -> f32 {
        match style {
            SidePlates::Inset => self.w * 0.5 - self.reveal,
            SidePlates::Proud => self.w * 0.5,
        }
    }

    fn cyl_lug(&self, at: f64) -> Vec2 {
        self.bot(at as f32 * self.total, self.drop)
    }

    fn twin_lug(&self, at: f64) -> Vec2 {
        let (c, _, n, d) = self.at(at as f32 * self.total);
        c - n * d * 0.12
    }

    fn twin_y(&self) -> f32 {
        // The barrel (1.12 x its radius) runs alongside the boom.
        self.w * 0.5 + 0.012 * self.k + 1.2 * self.r_bc
    }

    fn stick_lug(&self, at: f64) -> Vec2 {
        self.top(at as f32 * self.total, 1.55 * self.r_sc)
    }

    fn hose_point(&self, i: usize, n: usize, style: SidePlates) -> Vec3 {
        self.hose_at(
            self.total * (0.1 + 0.72 * i as f32 / (n.max(2) - 1) as f32),
            style,
        )
    }

    /// How far under the top edge the hoses lie at arc length `s`.
    fn hose_drop(&self, s: f32) -> f32 {
        (0.2 * self.depth(s)).max(self.t + 0.03 * self.k)
    }

    fn hose_at(&self, s: f32, style: SidePlates) -> Vec3 {
        xz(self.top(s, -self.hose_drop(s)), self.face_y(style))
    }
}

/// A piece's own hoses: the run's `metal` is the piece's `fitting`.
fn add_hoses(run: &HoseRun, o: &mut Out) -> Result<(), String> {
    let mut h = Out::default();
    hose_run(run, &mut h).map_err(|e| format!("hoses: {e}"))?;
    for (role, m) in h.0 {
        o.add(if role == "metal" { "fitting" } else { &role }, m);
    }
    Ok(())
}

/// A block on a side face where steel lines end in fittings: machine
/// hoses go on from here to a cylinder.
struct PortBlock {
    at: Vec3,
    out: Vec3,
    along: Vec3,
    count: usize,
    d: f32,
}

impl PortBlock {
    fn seats(&self) -> Vec<Vec3> {
        let (n, d) = (self.count, self.d);
        let across = self.out.cross(self.along);
        (0..n)
            .map(|j| {
                let off = (j as f32 - (n as f32 - 1.0) * 0.5) * 1.7 * d;
                self.at + self.out * 0.9 * d + across * off + self.along * 1.4 * d
            })
            .collect()
    }

    /// The ends of the fittings, where the hoses begin.
    fn ports(&self) -> Vec<[f64; 3]> {
        let a3 = |v: Vec3| [v.x as f64, v.y as f64, v.z as f64];
        let l = self.along * 0.9 * self.d;
        self.seats().iter().map(|p| a3(*p + l)).collect()
    }

    fn add(&self, o: &mut Out) {
        let d = self.d;
        let across = self.out.cross(self.along);
        let q = Quat::from_mat3(&Mat3::from_cols(self.along, across, self.out));
        let wide = (self.count as f32 - 1.0) * 1.7 * d + 3.6 * d;
        let block = g::brick(Vec3::new(3.0 * d, wide, 2.6 * d), 0.25 * d);
        o.add("clamp", place(block, q, self.at + self.out * 1.1 * d));
        for p in self.seats() {
            let nut = g::hex(1.45 * d, -0.2 * d, 0.95 * d, 0.08 * d, 0.08 * d);
            o.add(
                "fitting",
                place(nut, Quat::from_rotation_arc(Vec3::Z, self.along), p),
            );
        }
    }
}

/// Hoses from the end of a clamped run out to a swivel block on a hinge
/// pin's own axis: the hoses of the parts on both sides of the joint end
/// in blocks on one axis, so they stay joined at every angle.
struct Swivel {
    /// The run's end at hose height, and the way it leaves the run.
    from: Vec3,
    leave: Vec3,
    /// The way the run's surface faces (across the bundle = facing x run).
    facing: Vec3,
    pin: Vec2,
    y: f32,
    /// How far the hoses arch on the way, and to which side.
    bow: Vec2,
    count: usize,
    d: f32,
    /// A post under the block, back to this y (0 height = none).
    post: Option<f32>,
}

impl Swivel {
    /// The way the hoses come in to the block, on the pin's plane.
    fn to(&self) -> Vec3 {
        let c = xz(self.pin, self.y);
        Vec3::new(c.x - self.from.x, 0.0, c.z - self.from.z).normalize_or(self.leave)
    }

    /// The hose `off` across the bundle from its middle.
    fn line(&self, off: f32) -> (Vec<Vec3>, Vec3) {
        let to = self.to();
        let end = xz(self.pin, self.y) - to * 1.2 * self.d;
        let len = self.from.distance(end);
        let bow = xz(self.bow, 0.0);
        let (t0, t1) = (
            (self.leave * len + bow * 3.0) * 0.9,
            (to * len - bow * 3.0) * 0.9,
        );
        let out = self.facing.normalize_or(Vec3::Y);
        let s0 = out.cross(self.leave).normalize_or(Vec3::Z);
        let mut s1 = (Vec3::Y * self.y.signum()).cross(to).normalize_or(s0);
        if s1.dot(s0) < 0.0 {
            s1 = -s1;
        }
        let (a, b) = (self.from + s0 * off, end + s1 * off);
        let n = 22;
        let line = (0..=n)
            .map(|i| {
                let u = i as f32 / n as f32;
                let (u2, u3) = (u * u, u * u * u);
                a * (2.0 * u3 - 3.0 * u2 + 1.0)
                    + t0 * (u3 - 2.0 * u2 + u)
                    + b * (3.0 * u2 - 2.0 * u3)
                    + t1 * (u3 - u2)
            })
            .collect();
        (line, to)
    }

    fn add(&self, o: &mut Out) {
        let d = self.d;
        let pitch = 1.7 * d;
        let half = pitch * (self.count as f32 - 1.0) * 0.5;
        let c = xz(self.pin, self.y);
        let to = self.to();
        let segs = if d < 0.02 { 8 } else { 10 };
        for j in 0..self.count {
            let off = (j as f32 - (self.count as f32 - 1.0) * 0.5) * pitch;
            let (line, to) = self.line(off);
            let n = line.len() - 1;
            o.add("hose", g::sweep_r(&line, &vec![d * 0.5; line.len()], segs));
            for (p, t) in [
                (line[0] - self.leave * 1.1 * d, self.leave),
                (line[n], (line[n - 1] - line[n]).normalize_or(-to)),
            ] {
                o.add(
                    "metal",
                    place(light_fitting(d), Quat::from_rotation_arc(Vec3::Z, t), p),
                );
            }
        }
        let across = 2.0 * half + 2.6 * d;
        let q = Quat::from_mat3(&Mat3::from_cols(
            to,
            Vec3::Y.cross(to).normalize_or(Vec3::Z),
            to.cross(Vec3::Y.cross(to)).normalize_or(Vec3::Y),
        ));
        let block = g::brick(Vec3::new(2.5 * d, across, 1.45 * d), 0.2 * d);
        o.add("clamp", place(block, q, c));
        if let Some(y0) = self.post {
            let (a, b) = (y0.min(self.y), y0.max(self.y));
            o.add("metal", rod_y(self.pin, 0.62 * d, a, b));
        }
    }
}

/// Adds a hose bundle with its roles named as the piece names them.
fn add_swivel(sw: &Swivel, o: &mut Out) {
    let mut h = Out::default();
    sw.add(&mut h);
    for (role, m) in h.0 {
        o.add(if role == "metal" { "fitting" } else { &role }, m);
    }
}

/// How far out from a joint's outermost pin face its hose swivel sits:
/// the inner part's block, and the outer part's block on top of it.
fn swivel_layers(pin_d: f32, d: f32) -> (f32, f32) {
    let a = 0.55 * pin_d + 0.9 * d;
    (a, a + 1.5 * d)
}

impl Boom {
    pub fn check(&self) -> Result<(), String> {
        let l = self.length;
        within("length", l, 0.6, 14.0)?;
        within("rise", self.rise, 0.0, 0.45 * l)?;
        within("knee_at", self.knee_at, 0.25, 0.75)?;
        opt("knee_radius", self.knee_radius, 0.2 * l, 3.0 * l)?;
        for (what, v) in [
            ("depth_foot", self.depth_foot),
            ("depth_knee", self.depth_knee),
            ("depth_tip", self.depth_tip),
        ] {
            opt(what, v, 0.04 * l, 0.3 * l)?;
        }
        opt("width", self.width, 0.04 * l, 0.25 * l)?;
        opt("plate", self.plate, 0.002 * l, 0.012 * l)?;
        opt("pin_diameter", self.pin_diameter, 0.008 * l, 0.04 * l)?;
        opt("fork_depth", self.fork_depth, 0.03 * l, 0.2 * l)?;
        within("cylinder_lug_at", self.cylinder_lug_at, 0.2, 0.7)?;
        within(
            "stick_cylinder_lug_at",
            self.stick_cylinder_lug_at,
            0.3,
            0.8,
        )?;
        opt("cylinder_radius", self.cylinder_radius, 0.008 * l, 0.05 * l)?;
        opt(
            "stick_cylinder_radius",
            self.stick_cylinder_radius,
            0.008 * l,
            0.05 * l,
        )?;
        opt(
            "cylinder_lug_drop",
            self.cylinder_lug_drop,
            0.01 * l,
            0.15 * l,
        )?;
        count("hose_points", self.hose_points, 2, 8)?;
        count("hose_count", self.hose_count, 1, 6)?;
        opt("hose_diameter", self.hose_diameter, 0.003 * l, 0.008 * l)?;
        let g = BoomGeom::new(self);
        if g.line.th > 1e-3 && g.line.r < g.dk * 1.2 {
            return Err("the knee is too sharp for that depth: lower rise or depth_knee".into());
        }
        if g.w < 2.3 * g.r_sc + 4.0 * g.t {
            return Err("width is too small for the stick cylinder's lug".into());
        }
        if self.hoses {
            for (sign, n) in self.sides() {
                if n > 0 {
                    self.side_run(sign, n)
                        .check()
                        .map_err(|e| format!("hoses: {e}"))?;
                }
            }
        }
        opt("foot_swivel_y", self.foot_swivel_y, g.w as f64 * 0.5, l)?;
        Ok(())
    }

    fn hose_d(&self) -> f32 {
        self.hose_diameter
            .map(|v| v as f32)
            .unwrap_or(0.005 * self.length as f32)
    }

    /// The hoses' swivel blocks on the tip pin and the foot pin, in y.
    fn swivel_y(&self) -> (f32, f32) {
        let g = BoomGeom::new(self);
        let d = self.hose_d();
        let tip = g.w * 0.5 + 0.003 * g.k + 0.3 * g.pin_d + swivel_layers(g.pin_d, d).0;
        let foot = self
            .foot_swivel_y
            .map(|v| v as f32)
            .unwrap_or(g.w * 0.5 + 0.0835 * g.k);
        (tip, foot)
    }

    fn sides(&self) -> [(f32, usize); 2] {
        let n = self.hose_count;
        match self.style {
            BoomStyle::UnderSlung => [(1.0, n.div_ceil(2)), (-1.0, n / 2)],
            // The boom cylinders lie along both sides: one bundle.
            BoomStyle::Twin => [(1.0, n), (-1.0, 0)],
        }
    }

    /// The standard lines (`hoses`): steel tubes in clamps along the sides
    /// under the top edge. On +Y they go on as hoses to a swivel on the tip
    /// pin (for the stick's lines); on -Y they end in a block beside the
    /// stick cylinder's foot. At the foot both sides end in swivels on the
    /// foot pin (twin booms: a loop under the belly).
    fn hose_run(&self) -> HoseRun {
        self.side_run(1.0, self.sides()[0].1)
    }

    fn run_span(&self, sign: f32) -> (f32, f32) {
        let g = BoomGeom::new(self);
        let end = if sign > 0.0 {
            0.78
        } else {
            self.stick_cylinder_lug_at as f32 - 0.07
        };
        (0.19 * g.total, end * g.total)
    }

    fn side_run(&self, sign: f32, count: usize) -> HoseRun {
        let g = BoomGeom::new(self);
        let l = self.length as f32;
        let (s0, s1) = self.run_span(sign);
        let n = 9;
        let a3 = |v: Vec3| [v.x as f64, v.y as f64, v.z as f64];
        let points = (0..n)
            .map(|i| {
                let mut p = g.hose_at(s0 + (s1 - s0) * i as f32 / (n - 1) as f32, self.side_plates);
                p.y *= sign;
                a3(p)
            })
            .collect();
        let up = |s: f32, sign: f32| {
            let (_, _, n, _) = g.at(s);
            a3(xz(n * sign, 0.0))
        };
        let (out, back) = (0.028 * l, 0.016 * l);
        let twin = self.style == BoomStyle::Twin;
        HoseRun {
            points,
            normal: [0.0, sign as f64, 0.0],
            count,
            diameter: self.hose_d() as f64,
            clamp_spacing: (0.13 * l) as f64,
            steel: true,
            ends: HoseEnds::Plain,
            start_loop: twin.then(|| HoseLoop {
                length: (0.075 * l) as f64,
                droop: (g.depth(s0) - g.hose_drop(s0) + out) as f64,
                toward: up(s0, -1.0),
                strap: (out + back) as f64,
            }),
            ..Default::default()
        }
    }

    /// Where the -Y lines end in a block below the stick cylinder's foot.
    fn stick_ports(&self) -> Option<PortBlock> {
        let count = self.sides()[1].1;
        if !self.hoses || count == 0 {
            return None;
        }
        let g = BoomGeom::new(self);
        let (_, s1) = self.run_span(-1.0);
        let mut at = g.hose_at(s1, self.side_plates);
        at.y = -at.y;
        Some(PortBlock {
            at,
            out: -Vec3::Y,
            along: xz(g.at(s1).1, 0.0),
            count,
            d: self.hose_d(),
        })
    }

    fn swivels(&self) -> Vec<Swivel> {
        let g = BoomGeom::new(self);
        let l = self.length as f32;
        let d = self.hose_d();
        let (yt, yf) = self.swivel_y();
        let mut out = Vec::new();
        for (sign, count) in self.sides() {
            if count == 0 {
                continue;
            }
            let (s0, s1) = self.run_span(sign);
            let at = |s: f32| {
                let mut p = g.hose_at(s, self.side_plates) + Vec3::Y * 0.8 * d;
                p.y *= sign;
                let (_, t, n, _) = g.at(s);
                (p, xz(t, 0.0), n)
            };
            let facing = Vec3::Y * sign;
            if sign > 0.0 {
                let (from, leave, n) = at(s1);
                out.push(Swivel {
                    from,
                    leave,
                    facing,
                    pin: Vec2::new(l, 0.0),
                    y: yt,
                    bow: n * 0.03 * l,
                    count,
                    d,
                    post: Some(yt - swivel_layers(g.pin_d, d).0),
                });
            }
            if self.style == BoomStyle::UnderSlung {
                let (from, t, n) = at(s0);
                out.push(Swivel {
                    from,
                    leave: -t,
                    facing,
                    pin: Vec2::ZERO,
                    y: sign * yf,
                    bow: n * 0.02 * l,
                    count,
                    d,
                    post: None,
                });
            }
        }
        out
    }

    /// Points other parts connect to, in the boom's frame.
    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        let g = BoomGeom::new(self);
        let p3 = |p: Vec2, y: f32| [p.x as f64, y as f64, p.y as f64];
        let mut v = vec![("foot_pin", [0.0; 3]), ("tip_pin", [self.length, 0.0, 0.0])];
        match self.style {
            BoomStyle::UnderSlung => v.push((
                "boom_cylinder_lug",
                p3(g.cyl_lug(self.cylinder_lug_at), 0.0),
            )),
            BoomStyle::Twin => {
                let p = g.twin_lug(self.cylinder_lug_at);
                v.push(("boom_cylinder_lug_l", p3(p, g.twin_y())));
                v.push(("boom_cylinder_lug_r", p3(p, -g.twin_y())));
            }
        }
        v.push((
            "stick_cylinder_lug",
            p3(g.stick_lug(self.stick_cylinder_lug_at), 0.0),
        ));
        for (i, name) in HOSE_NAMES.iter().enumerate().take(self.hose_points) {
            let p = g.hose_point(i, self.hose_points, self.side_plates);
            v.push((*name, [p.x as f64, p.y as f64, p.z as f64]));
        }
        for (name, p) in self.hose_run().anchors() {
            match name {
                "start_block" => v.push(("loop_foot", p)),
                _ => continue,
            }
        }
        let (yt, yf) = self.swivel_y();
        v.push(("swivel_tip", [self.length, yt as f64, 0.0]));
        if self.style == BoomStyle::UnderSlung {
            v.push(("swivel_foot", [0.0, yf as f64, 0.0]));
        }
        if let Some(b) = self.stick_ports() {
            v.extend(["stick_port_1", "stick_port_2"].into_iter().zip(b.ports()));
        }
        v
    }
}

pub(crate) fn boom(b: &Boom, o: &mut Out) -> Result<(), String> {
    let g = BoomGeom::new(b);
    let (k, w, t) = (g.k, g.w, g.t);
    let sb = g.body_end();
    // The box: top edge out to the fork, the end cut, the belly back, round
    // the foot.
    let n = 44;
    let mut outline: Vec<Vec2> = (0..=n)
        .map(|i| g.top(sb * i as f32 / n as f32, 0.0))
        .collect();
    outline.extend((0..=n).rev().map(|i| g.bot(sb * i as f32 / n as f32, 0.0)));
    let (_, t0, n0, _) = g.at(0.0);
    let foot_arc = |r: f32, steps: usize| -> Vec<Vec2> {
        (1..steps)
            .map(|i| {
                let a = PI * i as f32 / steps as f32;
                (-n0 * a.cos() - t0 * a.sin()) * r
            })
            .collect()
    };
    outline.extend(foot_arc(g.d0 * 0.5, 14));
    let bevel = (0.25 * t).min(0.003 * k);
    o.add(
        "body",
        box_section(&outline, w, t, g.reveal, b.side_plates, bevel),
    );
    o.add("body", box_welds(&outline, w, t, g.reveal, b.side_plates));

    // Fish plates welded on both sides over the knee, under the hoses.
    if b.knee_plates {
        let (sa, sz) = (0.24 * g.total, 0.64 * g.total);
        let m = 28;
        let edge = |sign: f32, reach: f32| -> Vec<Vec2> {
            (0..=m)
                .map(|i| {
                    let u = i as f32 / m as f32;
                    let (c, _, nn, d) = g.at(sa + (sz - sa) * u);
                    let wide = (PI * u).sin().max(0.0).powf(0.6);
                    c + nn * d * (-0.14 + sign * (0.02 + reach * wide))
                })
                .collect()
        };
        let mut fish = edge(1.0, 0.2);
        fish.extend(edge(-1.0, 0.2).into_iter().rev());
        let fy = g.face_y(b.side_plates);
        let th = 0.55 * t;
        for s in [-1.0f32, 1.0] {
            let (a, c) = (s * (fy - 0.003), s * (fy + th));
            o.add("body", plate_xz(&fish, a.min(c), a.max(c), 0.35 * th));
        }
    }

    // Cast foot: a collar round the heel and the pin boss across it.
    let sn = 0.62 * g.d0;
    let mut collar: Vec<Vec2> = (0..=4)
        .map(|i| g.top(sn * i as f32 / 4.0, g.cast))
        .collect();
    let (cn, tn, nn, dn) = g.at(sn);
    for i in 1..8 {
        let v = 1.0 - 2.0 * i as f32 / 8.0;
        collar.push(cn + nn * v * (dn * 0.5 + g.cast) - tn * (1.0 - v * v) * 0.3 * g.d0);
    }
    collar.extend((0..=4).rev().map(|i| g.bot(sn * i as f32 / 4.0, g.cast)));
    collar.extend(foot_arc(g.d0 * 0.5 + g.cast, 16));
    let hw = w * 0.5 + g.cast;
    o.add("body", cast_xz(&collar, -hw, hw, 0.007 * k));
    let rb = (1.25 * g.pin_d).min(g.d0 * 0.5 - 0.006 * k);
    for s in [-1.0f32, 1.0] {
        let (a, c) = (s * (hw - 0.004 * k), s * (hw + 0.005 * k));
        o.add("body", boss(Vec2::ZERO, rb, a.min(c), a.max(c)));
    }
    o.add(
        "fitting",
        nipple(
            xz(n0 * (g.d0 * 0.5 + g.cast), 0.0),
            xz(n0, 0.0),
            0.009 * k.sqrt(),
        ),
    );

    // Tip fork: two ear plates past the end of the box, bosses, the pin.
    let te = (1.8 * t).max(0.014 * k);
    let yo = w * 0.5 + 0.003 * k;
    let tip = Vec2::new(b.length as f32, 0.0);
    let se = sb - 0.9 * g.d1;
    let (ce, _, _, de) = g.at(se);
    let (cm, _, _, dm) = g.at(0.5 * (se + g.total));
    let ear = hull(&[
        (tip, g.d1 * 0.5 + 0.004 * k),
        (cm, dm * 0.5 + 0.004 * k),
        (ce, de * 0.5 + 0.004 * k),
    ]);
    o.add("body", plate_xz(&ear, yo - te, yo, 0.15 * te));
    o.add("body", plate_xz(&ear, -yo, -yo + te, 0.15 * te));
    let rb = (1.3 * g.pin_d).min(g.d1 * 0.5 - 0.004 * k);
    let bl = 0.3 * g.pin_d;
    for s in [-1.0f32, 1.0] {
        let (a, c) = (s * (yo - 0.003), s * (yo + bl));
        o.add("body", boss(tip, rb, a.min(c), a.max(c)));
    }
    let (_, tt, nt, _) = g.at(g.total);
    pin_y(o, tip, -yo - bl, yo + bl, g.pin_d, -tt, rb);
    o.add(
        "fitting",
        nipple(
            xz(tip + nt * rb * 0.98, yo + bl * 0.5),
            xz(nt, 0.0),
            0.009 * k.sqrt(),
        ),
    );

    // Boom cylinder lug(s).
    let rr = 0.6 * g.r_bc;
    match b.style {
        BoomStyle::UnderSlung => {
            let s = b.cylinder_lug_at as f32 * g.total;
            let p = g.cyl_lug(b.cylinder_lug_at);
            let half = 2.6 * rr;
            let sag = half * half / (2.0 * (g.line.r - g.dk * 0.5).max(0.2));
            let seat = (0.5 * t).max(0.003) + sag;
            let (_, ts, _, _) = g.at(s);
            clevis(
                o,
                p,
                &[
                    (g.bot(s - half, -seat), 0.0),
                    (g.bot(s + half * 0.8, -seat), 0.0),
                ],
                1.55 * rr,
                2.6 * rr + 0.006 * k,
                (0.42 * g.r_bc).max(1.3 * t),
                1.24 * rr,
                0.0,
                -ts,
            );
        }
        BoomStyle::Twin => {
            // A pin tube through the box: a boss and a pin stub each side,
            // the rod eyes ride on the stubs.
            let p = g.twin_lug(b.cylinder_lug_at);
            let fy = g.face_y(b.side_plates);
            let y_eye = g.twin_y();
            let y_end = y_eye + 0.78 * g.r_bc + 0.004 * k;
            for s in [-1.0f32, 1.0] {
                let (a, c) = (
                    s * (fy - 0.004 * k),
                    s * (y_eye - 0.78 * g.r_bc - 0.004 * k),
                );
                o.add("body", boss(p, 2.1 * rr, a.min(c), a.max(c)));
                let (a, c) = (s * (w * 0.5 + 0.002 * k), s * y_end);
                o.add("pin", boss(p, 0.62 * rr, a.min(c), a.max(c)));
                let (a, c) = (s * (y_end - 0.002 * k), s * (y_end + 0.22 * rr));
                o.add("pin", boss(p, 1.3 * rr, a.min(c), a.max(c)));
                for (_, m) in g::fastener(0.45 * rr, BoltStyle::Hex, false) {
                    o.add(
                        "pin",
                        place(m, on_side(Vec2::X, s), xz(p, s * (y_end + 0.22 * rr))),
                    );
                }
            }
        }
    }

    // Stick cylinder lug on the top plate (holds the barrel's base eye).
    let s = b.stick_cylinder_lug_at as f32 * g.total;
    let p = g.stick_lug(b.stick_cylinder_lug_at);
    let r = g.r_sc;
    let seat = (0.5 * t).max(0.003);
    let (_, ts, _, _) = g.at(s);
    clevis(
        o,
        p,
        &[
            (g.top(s - 2.6 * r, -seat), 0.0),
            (g.top(s + 1.5 * r, -seat), 0.0),
        ],
        1.12 * r,
        2.3 * r + 0.004 * k,
        (0.4 * r).max(1.3 * t),
        0.88 * r,
        0.26 * r,
        -ts,
    );
    if b.hoses {
        for (sign, n) in b.sides() {
            if n > 0 {
                add_hoses(&b.side_run(sign, n), o)?;
            }
        }
        for sw in b.swivels() {
            add_swivel(&sw, o);
        }
        if let Some(p) = b.stick_ports() {
            p.add(o);
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Stick

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Stick {
    pub length: f64,
    pub depth: Option<f64>,
    pub depth_tip: Option<f64>,
    pub width: Option<f64>,
    pub plate: Option<f64>,
    pub side_plates: SidePlates,
    pub ear: Option<[f64; 2]>,
    pub stick_cylinder_radius: Option<f64>,
    pub bucket_cylinder_lug: Option<[f64; 2]>,
    pub bucket_cylinder_radius: Option<f64>,
    pub link_pin: Option<[f64; 2]>,
    pub pin_diameter: Option<f64>,
    pub boss_width: Option<f64>,
    pub tip_width: Option<f64>,
    pub hose_points: usize,
    pub hoses: bool,
    pub hose_count: usize,
    pub hose_diameter: Option<f64>,
    pub swivel_y: Option<f64>,
    pub aux: bool,
}

impl Default for Stick {
    fn default() -> Self {
        Self {
            length: 1.4,
            depth: None,
            depth_tip: None,
            width: None,
            plate: None,
            side_plates: SidePlates::Inset,
            ear: None,
            stick_cylinder_radius: None,
            bucket_cylinder_lug: None,
            bucket_cylinder_radius: None,
            link_pin: None,
            pin_diameter: None,
            boss_width: None,
            tip_width: None,
            hose_points: 4,
            hoses: true,
            hose_count: 2,
            hose_diameter: None,
            swivel_y: None,
            aux: false,
        }
    }
}

struct StickGeom {
    l: f32,
    k: f32,
    w: f32,
    t: f32,
    reveal: f32,
    d0: f32,
    d1: f32,
    pin_d: f32,
    ear: Vec2,
    r_sc: f32,
    lug: Vec2,
    r_bc: f32,
    link: Vec2,
    boss_w: f32,
    tip_w: f32,
}

fn v2(p: Option<[f64; 2]>, d: Vec2) -> Vec2 {
    p.map(|p| Vec2::new(p[0] as f32, p[1] as f32)).unwrap_or(d)
}

/// The highest (+z) point of an outline at `x`.
fn top_at(outline: &[Vec2], x: f32) -> f32 {
    let n = outline.len();
    let mut z = f32::MIN;
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        if (a.x - x) * (b.x - x) <= 0.0 && (a.x - b.x).abs() > 1e-7 {
            z = z.max(a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x));
        }
    }
    z
}

impl StickGeom {
    fn new(s: &Stick) -> Self {
        let l = s.length as f32;
        let f = |v: Option<f64>, d: f32| v.map(|v| v as f32).unwrap_or(d);
        let k = l / 1.4;
        let t = f(s.plate, 0.0065 * l);
        let w = f(s.width, 0.1 * l);
        Self {
            l,
            k,
            w,
            t,
            reveal: 0.7 * t,
            d0: f(s.depth, 0.19 * l),
            d1: f(s.depth_tip, 0.09 * l),
            pin_d: f(s.pin_diameter, 0.03 * l),
            ear: v2(s.ear, Vec2::new(-0.2 * l, 0.08 * l)),
            r_sc: f(s.stick_cylinder_radius, 0.027 * l),
            lug: v2(s.bucket_cylinder_lug, Vec2::new(0.2 * l, 0.17 * l)),
            r_bc: f(s.bucket_cylinder_radius, 0.024 * l),
            link: v2(s.link_pin, Vec2::new(0.885 * l, 0.03 * l)),
            boss_w: f(s.boss_width, w + 0.0043 * l),
            tip_w: f(s.tip_width, w + 0.0143 * l),
        }
    }

    /// Direction from the ear's pin into the body.
    fn ear_dir(&self) -> Vec2 {
        (-self.ear).normalize_or(Vec2::X)
    }

    /// Centre of the flat shoulder the ears stand on, its corner radius
    /// and half height.
    fn shoulder(&self) -> (Vec2, f32, f32) {
        let rc = 0.02 * self.k;
        let c = self.ear + self.ear_dir() * (0.93 * self.r_sc + 0.012 * self.k + rc);
        (c, rc, (1.5 * self.r_sc).max(0.05 * self.k))
    }

    fn hump(&self) -> (Vec2, f32) {
        let r = 0.03 * self.k;
        (self.lug - Vec2::Y * (1.5 * self.r_bc + r), r)
    }

    fn link_r(&self) -> f32 {
        1.15 * self.pin_d
    }

    fn outline(&self) -> Vec<Vec2> {
        let (sc, rc, hh) = self.shoulder();
        let p = left(self.ear_dir());
        hull(&[
            (Vec2::ZERO, self.d0 * 0.5),
            (Vec2::new(self.l, 0.0), self.d1 * 0.5),
            self.hump(),
            (sc + p * hh, rc),
            (sc - p * hh, rc),
            (self.link, self.link_r() + 0.008 * self.k),
        ])
    }

    fn face_y(&self, style: SidePlates) -> f32 {
        match style {
            SidePlates::Inset => self.w * 0.5 - self.reveal,
            SidePlates::Proud => self.w * 0.5,
        }
    }

    fn hose_point(&self, i: usize, n: usize, style: SidePlates) -> Vec3 {
        let x = self.l * (0.36 + 0.42 * i as f32 / (n.max(2) - 1) as f32);
        let z = top_at(&self.outline(), x) - (0.04 * self.k).max(self.t + 0.022 * self.k);
        Vec3::new(x, self.face_y(style), z)
    }
}

impl Stick {
    pub fn check(&self) -> Result<(), String> {
        let l = self.length;
        within("length", l, 0.4, 8.0)?;
        opt("depth", self.depth, 0.08 * l, 0.4 * l)?;
        opt("depth_tip", self.depth_tip, 0.04 * l, 0.25 * l)?;
        opt("width", self.width, 0.05 * l, 0.3 * l)?;
        opt("plate", self.plate, 0.003 * l, 0.02 * l)?;
        opt("pin_diameter", self.pin_diameter, 0.012 * l, 0.06 * l)?;
        opt(
            "stick_cylinder_radius",
            self.stick_cylinder_radius,
            0.01 * l,
            0.06 * l,
        )?;
        opt(
            "bucket_cylinder_radius",
            self.bucket_cylinder_radius,
            0.01 * l,
            0.06 * l,
        )?;
        let g = StickGeom::new(self);
        let (w, t) = (g.w as f64, g.t as f64);
        opt("boss_width", self.boss_width, w + 0.5 * t, 2.0 * w)?;
        opt("tip_width", self.tip_width, w + 0.5 * t, 2.0 * w)?;
        count("hose_points", self.hose_points, 2, 8)?;
        count("hose_count", self.hose_count, 1, 3)?;
        opt("hose_diameter", self.hose_diameter, 0.005 * l, 0.012 * l)?;
        if let Some(e) = self.ear {
            within("ear x", e[0], -0.5 * l, -0.08 * l)?;
            within("ear z", e[1], -0.1 * l, 0.3 * l)?;
        }
        if let Some(p) = self.bucket_cylinder_lug {
            within("bucket_cylinder_lug x", p[0], 0.05 * l, 0.6 * l)?;
            within("bucket_cylinder_lug z", p[1], 0.08 * l, 0.4 * l)?;
        }
        if let Some(p) = self.link_pin {
            within("link_pin x", p[0], 0.6 * l, 0.95 * l)?;
            within("link_pin z", p[1], -0.05 * l, 0.15 * l)?;
        }
        if g.w < 2.3 * g.r_bc + 4.0 * g.t || g.w < 1.6 * g.r_sc + 4.0 * g.t {
            return Err("width is too small for the cylinder lugs".into());
        }
        if self.hoses {
            self.hose_run().check().map_err(|e| format!("hoses: {e}"))?;
        }
        opt("swivel_y", self.swivel_y, 0.5 * w, l)?;
        Ok(())
    }

    /// The standard lines (`hoses`): steel tubes along the +Y side under
    /// the cylinder edge in clamps, their hoses turning down toward the
    /// boom pin into a block.
    fn hose_run(&self) -> HoseRun {
        let g = StickGeom::new(self);
        let l = self.length as f32;
        let a3 = |v: Vec3| [v.x as f64, v.y as f64, v.z as f64];
        let d = self.hose_diameter.map(|v| v as f32).unwrap_or(0.0086 * l);
        let (a, b) = (
            g.hose_point(0, 2, self.side_plates),
            g.hose_point(1, 2, self.side_plates),
        );
        HoseRun {
            points: vec![a3(a), a3(b)],
            normal: [0.0, 1.0, 0.0],
            count: self.hose_count,
            diameter: d as f64,
            clamp_spacing: (0.2 * l) as f64,
            steel: true,
            ends: HoseEnds::Plain,
            ..Default::default()
        }
    }

    /// The block on the -Y side where the bucket cylinder's hoses begin.
    fn bucket_ports(&self) -> Option<PortBlock> {
        self.hoses.then(|| {
            let g = StickGeom::new(self);
            let mut at = g.hose_point(0, 2, self.side_plates);
            at.y = -at.y;
            PortBlock {
                at,
                out: -Vec3::Y,
                along: -Vec3::X,
                count: 2,
                d: self.hose_diameter.map(|v| v as f32).unwrap_or(0.0086 * g.l),
            }
        })
    }

    /// The hoses from the lines back to a swivel on the boom pin, outside
    /// the boom's own.
    fn swivel(&self) -> Swivel {
        let g = StickGeom::new(self);
        let d = self.hose_diameter.map(|v| v as f32).unwrap_or(0.0086 * g.l);
        let y = self.swivel_y.map(|v| v as f32).unwrap_or(0.121 * g.l);
        Swivel {
            from: g.hose_point(0, 2, self.side_plates) + Vec3::Y * 0.8 * d,
            leave: -Vec3::X,
            facing: Vec3::Y,
            pin: Vec2::ZERO,
            y,
            bow: Vec2::Y * 0.035 * g.l,
            count: self.hose_count,
            d,
            post: None,
        }
    }

    /// Points other parts connect to, in the stick's frame.
    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        let g = StickGeom::new(self);
        let p3 = |p: Vec2| [p.x as f64, 0.0, p.y as f64];
        let mut v = vec![
            ("boom_pin", [0.0; 3]),
            ("cylinder_ear", p3(g.ear)),
            ("bucket_cylinder_lug", p3(g.lug)),
            ("link_pin", p3(g.link)),
            ("bucket_pin", [self.length, 0.0, 0.0]),
        ];
        for (i, name) in HOSE_NAMES.iter().enumerate().take(self.hose_points) {
            let p = g.hose_point(i, self.hose_points, self.side_plates);
            v.push((*name, [p.x as f64, p.y as f64, p.z as f64]));
        }
        v.push(("swivel", [0.0, self.swivel().y as f64, 0.0]));
        if let Some(b) = self.bucket_ports() {
            v.extend(
                ["bucket_port_1", "bucket_port_2"]
                    .into_iter()
                    .zip(b.ports()),
            );
        }
        v
    }
}

/// Boss stubs about Y at `c` standing out of both side faces to +-half.
fn stubs(c: Vec2, r: f32, face: f32, half: f32) -> MeshData {
    let mut m = boss(c, r, face - 0.004, half);
    merge(&mut m, boss(c, r, -half, -face + 0.004));
    m
}

pub(crate) fn stick(s: &Stick, o: &mut Out) -> Result<(), String> {
    let _cap = seg_cap(48);
    let g = StickGeom::new(s);
    let (k, w, t) = (g.k, g.w, g.t);
    let outline = g.outline();
    let bevel = (0.25 * t).min(0.003 * k);
    o.add(
        "body",
        box_section(&outline, w, t, g.reveal, s.side_plates, bevel),
    );
    o.add("body", box_welds(&outline, w, t, g.reveal, s.side_plates));
    let face = g.face_y(s.side_plates);
    let tip = Vec2::new(g.l, 0.0);
    let af = 0.009 * k.sqrt();

    // Bosses: boom pin, bucket pin, the side links' pivot.
    let rb0 = (1.3 * g.pin_d).min(g.d0 * 0.5 - 0.01 * k);
    o.add("body", stubs(Vec2::ZERO, rb0, face, g.boss_w * 0.5));
    let rb1 = (1.25 * g.pin_d).min(g.d1 * 0.5 - 0.003 * k);
    o.add("body", stubs(tip, rb1, face, g.tip_w * 0.5));
    o.add("body", stubs(g.link, g.link_r(), face, g.tip_w * 0.5));
    // Doubler plates round the tip, under the bosses.
    let doubler = hull(&[
        (tip, g.d1 * 0.5 - t - 0.004 * k),
        (g.link, g.link_r() + 0.002 * k),
        (Vec2::new(g.link.x - 0.1 * g.l, g.link.y * 0.4), g.d1 * 0.3),
    ]);
    let dy = face + 0.4 * t;
    if dy < g.tip_w * 0.5 - 0.002 {
        o.add("body", plate_xz(&doubler, face - 0.003, dy, 0.1 * t));
        o.add("body", plate_xz(&doubler, -dy, -face + 0.003, 0.1 * t));
    }
    for (c, r) in [(Vec2::ZERO, rb0), (tip, rb1), (g.link, g.link_r())] {
        let y = 0.5 * (face + if c == Vec2::ZERO { g.boss_w } else { g.tip_w } * 0.5);
        o.add(
            "fitting",
            nipple(xz(c + Vec2::Y * r * 0.98, y), Vec3::Z, af),
        );
    }

    // Ear for the stick cylinder's rod eye, on the shoulder.
    let rr = 0.6 * g.r_sc;
    let (sc, rc, hh) = g.shoulder();
    let (v, p) = (g.ear_dir(), left(g.ear_dir()));
    let seat = (0.5 * t).max(0.003);
    let foot = sc - v * (rc - seat);
    clevis(
        o,
        g.ear,
        &[(foot + p * hh * 0.95, 0.0), (foot - p * hh * 0.95, 0.0)],
        1.6 * rr,
        2.6 * rr + 0.006 * k,
        (0.42 * g.r_sc).max(1.3 * t),
        1.24 * rr,
        0.0,
        v,
    );

    // Bucket cylinder lug on the back (holds the barrel's base eye).
    let r = g.r_bc;
    let (hc, hr) = g.hump();
    let back = hc.y + hr - seat - 0.004 * k;
    clevis(
        o,
        g.lug,
        &[
            (Vec2::new(g.lug.x - 2.4 * r, back), 0.0),
            (Vec2::new(g.lug.x + 1.6 * r, back), 0.0),
        ],
        1.12 * r,
        2.3 * r + 0.004 * k,
        (0.4 * r).max(1.3 * t),
        0.88 * r,
        0.26 * r,
        -Vec2::X,
    );
    if s.hoses {
        let run = s.hose_run();
        add_hoses(&run, o)?;
        add_swivel(&s.swivel(), o);
        if let Some(p) = s.bucket_ports() {
            p.add(o);
        }
        if s.aux {
            // The return lines on the other side, from a bulkhead through
            // the stick, and a pair of quick couplers at the end of each.
            let far = HoseRun {
                points: run.points.iter().map(|p| [p[0], -p[1], p[2]]).collect(),
                normal: [0.0, -1.0, 0.0],
                ..run.clone()
            };
            add_hoses(&far, o)?;
            let d = run.diameter as f32;
            for h in [&run, &far] {
                let n = g::v3(h.normal);
                let (p0, p1) = (g::v3(h.points[0]), g::v3(h.points[1]));
                let u = (p1 - p0).normalize_or(Vec3::X);
                let across = n.cross(u);
                let q = Quat::from_mat3(&Mat3::from_cols(u, across, n));
                let wide = (s.hose_count as f32 - 1.0) * 1.7 * d + 3.6 * d;
                let block = g::brick(Vec3::new(3.0 * d, wide, 2.6 * d), 0.25 * d);
                o.add("clamp", place(block, q, p1 + n * 1.1 * d));
                for j in 0..s.hose_count {
                    let off = (j as f32 - (s.hose_count as f32 - 1.0) * 0.5) * 1.7 * d;
                    let at = p1 + n * 0.9 * d + across * off + u * 1.4 * d;
                    let body = g::lathe(
                        &[
                            (0.0, -0.2 * d),
                            (0.62 * d, -0.2 * d),
                            (0.62 * d, 0.5 * d),
                            (0.8 * d, 0.6 * d),
                            (0.8 * d, 1.7 * d),
                            (0.68 * d, 1.8 * d),
                            (0.0, 1.8 * d),
                        ],
                        16,
                    );
                    let cap = g::rcyl(0.78 * d, 1.75 * d, 2.8 * d, 0.2 * d, 16);
                    let along = Quat::from_rotation_arc(Vec3::Z, u);
                    o.add("tube", place(body, along, at));
                    o.add("hose", place(cap, along, at));
                }
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Bucket

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ToothStyle {
    #[default]
    Chisel,
    Tiger,
    Wide,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Bucket {
    pub width: f64,
    pub tip_radius: f64,
    pub depth: Option<f64>,
    pub teeth: usize,
    pub tooth_style: ToothStyle,
    pub tooth_length: Option<f64>,
    pub ear_gap: Option<f64>,
    pub pin_spacing: Option<f64>,
    pub pin_diameter: Option<f64>,
    pub side_cutters: bool,
    pub wear_plate: bool,
    pub wear_strips: usize,
    pub plate: Option<f64>,
}

impl Default for Bucket {
    fn default() -> Self {
        Self {
            width: 0.45,
            tip_radius: 0.62,
            depth: None,
            teeth: 4,
            tooth_style: ToothStyle::Chisel,
            tooth_length: None,
            ear_gap: None,
            pin_spacing: None,
            pin_diameter: None,
            side_cutters: true,
            wear_plate: true,
            wear_strips: 3,
            plate: None,
        }
    }
}

/// Round the inner corners of an open path with the given radii.
fn round_path(pts: &[Vec2], radii: &[f32]) -> Vec<Vec2> {
    let n = pts.len();
    let mut out = vec![pts[0]];
    for i in 1..n - 1 {
        let (a, c, b) = (pts[i - 1], pts[i], pts[i + 1]);
        let (u, v) = ((a - c).normalize_or_zero(), (b - c).normalize_or_zero());
        let th = u.dot(v).clamp(-1.0, 1.0).acos();
        if !(1e-3..=PI - 1e-3).contains(&th) {
            out.push(c);
            continue;
        }
        let lim = |j: usize, p: Vec2| c.distance(p) * if j == 0 || j == n - 1 { 0.9 } else { 0.48 };
        let tl = (radii[i - 1] / (th * 0.5).tan())
            .min(lim(i - 1, a))
            .min(lim(i + 1, b));
        let r = tl * (th * 0.5).tan();
        let centre = c + (u + v).normalize() * (r / (th * 0.5).sin());
        let (a1, a2) = (c + u * tl - centre, c + v * tl - centre);
        let ang = a1.perp_dot(a2).atan2(a1.dot(a2));
        let steps = ((ang.abs() / 0.1).ceil() as usize).max(2);
        for k in 0..=steps {
            out.push(centre + Vec2::from_angle(ang * k as f32 / steps as f32).rotate(a1));
        }
    }
    out.push(pts[n - 1]);
    out
}

/// An open path moved sideways by `d` (to the left of its direction).
fn offset_path(path: &[Vec2], d: f32) -> Vec<Vec2> {
    let n = path.len();
    (0..n)
        .map(|i| {
            let a = path[i.saturating_sub(1)];
            let b = path[(i + 1).min(n - 1)];
            let e1 = (path[i] - a).normalize_or_zero();
            let e2 = (b - path[i]).normalize_or_zero();
            let (n1, n2) = (left(e1), left(e2));
            let m = if e1 == Vec2::ZERO {
                n2
            } else if e2 == Vec2::ZERO {
                n1
            } else {
                (n1 + n2) / (1.0 + n1.dot(n2)).max(0.3)
            };
            path[i] + m * d
        })
        .collect()
}

/// A band along an open path: from `inner` to `outer` to its left.
fn band(path: &[Vec2], inner: f32, outer: f32) -> Vec<Vec2> {
    let mut o = offset_path(path, outer);
    o.extend(offset_path(path, inner).into_iter().rev());
    o
}

fn path_length(p: &[Vec2]) -> f32 {
    p.windows(2).map(|w| w[0].distance(w[1])).sum()
}

/// The part of a path between arc lengths s0 and s1.
fn sub_path(p: &[Vec2], s0: f32, s1: f32) -> Vec<Vec2> {
    let mut out = Vec::new();
    let mut acc = 0.0;
    for w in p.windows(2) {
        let l = w[0].distance(w[1]);
        if l < 1e-9 {
            continue;
        }
        for s in [s0, s1] {
            if s >= acc && s <= acc + l {
                out.push(w[0].lerp(w[1], (s - acc) / l));
            }
        }
        if acc + l > s0 && acc + l < s1 {
            out.push(w[1]);
        }
        acc += l;
    }
    out.sort_by(|a, b| {
        let key = |q: &Vec2| {
            let mut acc = 0.0;
            let mut best = (f32::MAX, 0.0);
            for w in p.windows(2) {
                let l = w[0].distance(w[1]).max(1e-9);
                let t = ((*q - w[0]).dot(w[1] - w[0]) / (l * l)).clamp(0.0, 1.0);
                let d = q.distance(w[0].lerp(w[1], t));
                if d < best.0 {
                    best = (d, acc + t * l);
                }
                acc += l;
            }
            best.1
        };
        key(a).total_cmp(&key(b))
    });
    out.dedup_by(|a, b| a.distance(*b) < 1e-6);
    out
}

struct BucketGeom {
    r: f32,
    k: f32,
    w: f32,
    t: f32,
    pin_d: f32,
    gap: f32,
    q: Vec2,
    e: Vec2,
    u: Vec2,
    /// Outer surface of the shell from the lip round the back to the top
    /// front (drawn with the mouth toward -X, floor down).
    path: Vec<Vec2>,
    eye: Vec2,
    eye_dir: Vec2,
}

impl BucketGeom {
    fn new(b: &Bucket) -> Self {
        let r = b.tip_radius as f32;
        let f = |v: Option<f64>, d: f32| v.map(|v| v as f32).unwrap_or(d);
        let depth = f(b.depth, 0.62 * r);
        let e = Vec2::new(-0.29 * r, -0.957 * r);
        let u = Vec2::new(-0.1 * r, -0.135 * r);
        let xb = u.x + depth;
        let c1 = Vec2::new(xb, e.y - 0.02 * r);
        let c2 = Vec2::new(xb - 0.07 * r, -0.105 * r);
        let path = round_path(&[e, c1, c2, u], &[0.42 * r, 0.09 * r]);
        // The lifting eye: on the back, under the top corner.
        let z_eye = -0.36 * r;
        let mut eye = c2;
        let mut eye_dir = Vec2::X;
        for w in path.windows(2) {
            if w[0].x > 0.0 && (w[0].y - z_eye) * (w[1].y - z_eye) <= 0.0 && w[0].y != w[1].y {
                eye = w[0].lerp(w[1], (z_eye - w[0].y) / (w[1].y - w[0].y));
                eye_dir = -left((w[1] - w[0]).normalize());
            }
        }
        let s = f(b.pin_spacing, 0.3 * r);
        Self {
            r,
            k: r / 0.62,
            w: b.width as f32,
            t: f(b.plate, 0.013 * r),
            pin_d: f(b.pin_diameter, 0.068 * r),
            gap: f(b.ear_gap, 0.265 * r),
            q: Vec2::new(s * 0.995, s * 0.1),
            e,
            u,
            path,
            eye,
            eye_dir,
        }
    }

    /// Direction of the floor at the lip, toward the teeth, and up into
    /// the bucket.
    fn lip(&self) -> (Vec2, Vec2) {
        let f = (self.path[0] - self.path[1]).normalize();
        (f, -left(f))
    }

    fn eye_centre(&self) -> Vec2 {
        self.eye + self.eye_dir * 0.04 * self.r
    }
}

/// Drawn with the mouth toward -X and the floor down; the bucket's frame
/// has the floor toward +X (in line with the stick) and the mouth to -Z.
fn bucket_frame(p: Vec2, y: f32) -> [f64; 3] {
    [-p.y as f64, y as f64, p.x as f64]
}

impl Bucket {
    pub fn check(&self) -> Result<(), String> {
        let r = self.tip_radius;
        within("tip_radius", r, 0.25, 4.0)?;
        within("width", self.width, 0.3 * r, 6.0 * r)?;
        opt("depth", self.depth, 0.4 * r, 1.0 * r)?;
        opt("plate", self.plate, 0.006 * r, 0.04 * r)?;
        opt("pin_diameter", self.pin_diameter, 0.035 * r, 0.12 * r)?;
        opt("pin_spacing", self.pin_spacing, 0.2 * r, 0.5 * r)?;
        opt("tooth_length", self.tooth_length, 0.12 * r, 0.5 * r)?;
        let g = BucketGeom::new(self);
        opt(
            "ear_gap",
            self.ear_gap,
            2.0 * g.pin_d as f64,
            self.width - 5.0 * g.t as f64,
        )?;
        if (g.gap + 3.2 * g.t) > g.w - 2.0 * g.t {
            return Err("width is too small for the ears: lower ear_gap".into());
        }
        count("teeth", self.teeth, 0, 12)?;
        if self.teeth == 1 {
            return Err("teeth must be 0 or 2 to 12".into());
        }
        if self.teeth > 1 && (self.width - 0.1 * r) / (self.teeth as f64 - 1.0) < 0.09 * r {
            return Err("too many teeth for the width".into());
        }
        count("wear_strips", self.wear_strips, 0, 8)
    }

    /// Points other parts connect to, in the bucket's frame.
    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        let g = BucketGeom::new(self);
        let (f, _) = g.lip();
        vec![
            ("bucket_pin", [0.0; 3]),
            ("link_pin", bucket_frame(g.q, 0.0)),
            ("cutting_edge", bucket_frame(g.e + f * 0.06 * g.r, 0.0)),
            ("lifting_eye", bucket_frame(g.eye_centre(), 0.0)),
        ]
    }
}

impl Bucket {
    /// The lip and floor cut the ground.
    pub(crate) fn rub(&self) -> vs_scene::Rub {
        let g = BucketGeom::new(self);
        let back = g.path.iter().fold(f32::MIN, |m, p| m.max(p.x));
        let (f, up) = g.lip();
        let v = |p: Vec2| bucket_frame(p, 0.0).map(|c| c as f32);
        vs_scene::Rub {
            node: 0,
            origin: v(g.e),
            along: v(f),
            up: v(up),
            reach: 0.95 * g.r,
            height: 0.75 * g.r,
            bed: None,
            hollow: Some((
                v(0.5 * (g.e + Vec2::new(back, g.u.y))),
                0.6 * (back - g.e.x).hypot(g.u.y - g.e.y),
            )),
        }
    }
}

impl DozerBlade {
    /// The bottom edge cuts the ground.
    pub(crate) fn rub(&self) -> vs_scene::Rub {
        let g = BladeGeom::new(self);
        let p = g.path[0];
        vs_scene::Rub {
            node: 0,
            origin: [p.x, 0.0, p.y],
            along: [0.0, 0.0, -1.0],
            up: [-1.0, 0.0, 0.0],
            reach: 1.1 * self.height as f32,
            height: 0.8 * self.height as f32,
            bed: None,
            hollow: None,
        }
    }
}

pub(crate) fn bucket(b: &Bucket, out: &mut Out) -> Result<(), String> {
    let g = BucketGeom::new(b);
    let (r, k, w, t) = (g.r, g.k, g.w, g.t);
    let mut o = Out::default();
    let half = w * 0.5;
    let ts = t;
    // The rolled shell between the side plates.
    let shell = band(&g.path, 0.0, t);
    o.add(
        "body",
        plate_xz(&shell, -half + ts - 0.003, half - ts + 0.003, 0.15 * t),
    );
    // Side plates stand a little proud of the shell all round; the mouth
    // edge is cut back between the top and the lip.
    let lipw = 0.008 * r;
    let (f, up) = g.lip();
    let mut side = offset_path(&g.path, -lipw);
    side.push(g.u.lerp(g.e, 0.45) + Vec2::new(0.07 * r, 0.0));
    side.push(g.e + up * 0.2 * r + f * 0.01 * r);
    // A doubler strip along the mouth edge of each side plate.
    let n_side = side.len();
    let mouth = [
        side[n_side - 3],
        side[n_side - 2],
        side[n_side - 1],
        side[0],
    ];
    let rim = band(&mouth, 0.004 * r, 0.06 * r);
    for s in [-1.0f32, 1.0] {
        let (a, c) = (s * (half - ts), s * half);
        o.add("body", plate_xz(&side, a.min(c), a.max(c), 0.2 * ts));
        let (a, c) = (s * (half - 0.0035), s * (half + 0.32 * ts));
        o.add("body", plate_xz(&rim, a.min(c), a.max(c), 0.12 * ts));
    }
    // Weld beads where the shell meets the side plates (outside).
    for s in [-1.0f32, 1.0] {
        let bead: Vec<Vec3> = g.path.iter().map(|p| xz(*p, s * (half - ts))).collect();
        let radii = vec![0.0035 * k; bead.len()];
        o.add("body", g::sweep_r(&bead, &radii, 4));
    }

    // Cutting edge: a thick bare bar across the lip, bevelled to the front.
    let tb = 2.3 * t;
    let at = |a: f32, bz: f32| g.e + f * a + up * bz;
    let edge = [
        at(0.07 * r, 0.22 * tb),
        at(0.07 * r, 0.4 * tb),
        at(0.015 * r, tb),
        at(-0.17 * r, tb),
        at(-0.17 * r, -0.14 * tb),
        at(0.04 * r, -0.14 * tb),
    ];
    o.add(
        "edge",
        plate_xz(&edge, -half + ts - 0.002, half - ts + 0.002, 0.0),
    );

    // Forged teeth on welded shanks that wrap the lip.
    if b.teeth >= 2 {
        let n = b.teeth;
        let margin = 0.055 * r;
        let pitch = (w - 2.0 * margin) / (n as f32 - 1.0);
        let tw = (0.1 * r).min(0.5 * pitch);
        // Shank thickness at the nose and the middle of the edge bar.
        let th = 0.08 * r;
        let hz = 0.5 * tb;
        let shank = [
            at(-0.2 * r, tb + 0.1 * th),
            at(-0.06 * r, hz + 0.6 * th),
            at(0.02 * r, hz + 0.62 * th),
            at(0.11 * r, hz + 0.34 * th),
            at(0.11 * r, hz - 0.34 * th),
            at(0.03 * r, hz - 0.62 * th),
            at(-0.1 * r, hz - 0.58 * th),
            at(-0.1 * r, 0.3 * tb),
            at(-0.2 * r, 0.3 * tb),
        ];
        let (len, taper, nose) = match b.tooth_style {
            ToothStyle::Chisel => (0.25 * r, 0.86, 0.1),
            ToothStyle::Tiger => (0.3 * r, 0.16, 0.05),
            ToothStyle::Wide => (0.23 * r, 1.4, 0.07),
        };
        let len = b.tooth_length.map(|v| v as f32).unwrap_or(len);
        let a0 = 0.045 * r;
        // Stations along the tooth: (length, height, width, centre) in
        // units of len, th, tw, th. A socket collar over the shank's
        // nose, a waist, then the hollow-ground taper to the point.
        let stations = [
            (0.0, 1.5, 1.2, 0.0),
            (0.2, 1.5, 1.2, 0.0),
            (0.26, 1.34, 1.1, -0.02),
            (0.45, 0.98, 0.5 + 0.5 * (1.1 + taper), -0.08),
            (0.72, 0.5, 0.25 + 0.75 * taper, -0.2),
            (0.92, 0.2, 0.05 + 0.95 * taper, -0.28),
            (1.0, nose * 1.3, taper, -0.3),
        ];
        for i in 0..n {
            let y = -half + margin + pitch * i as f32;
            o.add(
                "edge",
                plate_xz(&shank, y - tw * 0.5, y + tw * 0.5, 0.08 * tw),
            );
            let rings: Vec<Vec<Vec3>> = stations
                .iter()
                .map(|&(s, h, wd, c)| {
                    let (hh, hw) = (0.5 * h * th, 0.5 * wd * tw);
                    let ch = 0.3 * hh.min(hw);
                    let ctr = at(a0 + s * len, hz + c * th);
                    [
                        (hw - ch, hh),
                        (-hw + ch, hh),
                        (-hw, hh - ch),
                        (-hw, -hh + ch),
                        (-hw + ch, -hh),
                        (hw - ch, -hh),
                        (hw, -hh + ch),
                        (hw, hh - ch),
                    ]
                    .iter()
                    .map(|&(dy, dz)| xz(ctr + up * dz, y + dy))
                    .collect()
                })
                .collect();
            o.add("teeth", loft_sections(&rings));
            // Retaining pin through the socket and the shank's nose.
            o.add(
                "bolt",
                rod_y(
                    at(a0 + 0.12 * len, hz),
                    (0.17 * th).max(tw * 0.07),
                    y - tw * 0.66,
                    y + tw * 0.66,
                ),
            );
        }
    }

    // Side cutters bolted outside the side plates at the lip.
    if b.side_cutters {
        let cutter = [
            at(-0.15 * r, -0.02 * r),
            at(0.045 * r, -0.02 * r),
            at(0.07 * r, 0.03 * r),
            at(0.085 * r, 0.2 * r),
            at(0.015 * r, 0.35 * r),
            at(-0.13 * r, 0.27 * r),
        ];
        let tc = 1.3 * t;
        for s in [-1.0f32, 1.0] {
            let (a, c) = (s * (half - 0.002), s * (half + tc));
            o.add("edge", plate_xz(&cutter, a.min(c), a.max(c), 0.2 * tc));
            for p in [
                at(-0.07 * r, 0.06 * r),
                at(0.025 * r, 0.1 * r),
                at(-0.03 * r, 0.23 * r),
            ] {
                for (role, m) in g::fastener(0.026 * r, BoltStyle::Hex, true) {
                    let _ = role;
                    o.add(
                        "bolt",
                        place(m, on_side(Vec2::X, s), xz(p, s * (half + tc))),
                    );
                }
            }
        }
    }

    // A wear plate under the heel, between the side plates, and wear
    // strips under the floor and round the heel.
    let total = path_length(&g.path);
    if b.wear_plate {
        let heel = sub_path(&g.path, 0.2 * total, 0.47 * total);
        let hy = half - 0.4 * ts;
        o.add(
            "edge",
            plate_xz(&band(&heel, -1.3 * lipw, 0.002), -hy, hy, 0.3 * lipw),
        );
    }
    if b.wear_strips > 0 {
        let strip = sub_path(&g.path, 0.1 * total, 0.5 * total);
        let outline = band(&strip, -if b.wear_plate { 1.9 } else { 0.75 } * lipw, 0.002);
        let n = b.wear_strips;
        let sw = (0.075 * r).min(0.6 * (w - 2.0 * ts) / n as f32);
        let room = w - 2.0 * ts - 0.02 * r - sw;
        for i in 0..n {
            let y = if n == 1 {
                0.0
            } else {
                -room * 0.5 + room * i as f32 / (n as f32 - 1.0)
            };
            o.add(
                "edge",
                plate_xz(&outline, y - sw * 0.5, y + sw * 0.5, 0.15 * lipw),
            );
        }
    }

    // Ears with the bucket pin and the link pin.
    let te = 1.7 * t;
    let re = 1.45 * g.pin_d;
    let top_z = |x: f32| {
        let n = g.path.len();
        let (a, c) = (g.path[n - 2], g.path[n - 1]);
        a.y + (c.y - a.y) * (x - a.x) / (c.x - a.x)
    };
    let seat = 0.5 * t;
    let n_path = g.path.len();
    let x_back = g.path[n_path - 2].x.min(g.q.x + 1.2 * re);
    let x_front = g.u.x + 0.035 * r;
    let ear = hull(&[
        (Vec2::ZERO, re),
        (g.q, re),
        (Vec2::new(x_front, top_z(x_front) - seat), 0.0),
        (Vec2::new(x_back, top_z(x_back) - seat), 0.0),
    ]);
    o.add("body", ears(&ear, g.gap, te, 0.15 * te));
    let rb = 1.2 * g.pin_d;
    let bl = 0.3 * g.pin_d;
    let eh = g.gap * 0.5 + te;
    for c in [Vec2::ZERO, g.q] {
        for s in [-1.0f32, 1.0] {
            let (a, d) = (s * (eh - 0.003), s * (eh + bl));
            o.add("body", boss(c, rb, a.min(d), a.max(d)));
        }
        pin_y(
            &mut o,
            c,
            -eh - bl,
            eh + bl,
            g.pin_d,
            Vec2::new(0.9, -0.44),
            rb,
        );
    }
    // A doubler plate on the top between and beside the ears.
    let top = sub_path(
        &g.path,
        path_length(&g.path) - (g.path[n_path - 1].x - x_back).abs() * 1.02,
        path_length(&g.path),
    );
    if top.len() >= 2 {
        let dw = (eh + 0.06 * r).min(half - ts - 0.004);
        o.add(
            "body",
            plate_xz(&band(&top, -0.55 * t, 0.002), -dw, dw, 0.12 * t),
        );
    }

    // Lifting eye on the back.
    let c = g.eye_centre();
    let along = left(g.eye_dir);
    let eye = hull(&[
        (c, 0.036 * r),
        (g.eye - g.eye_dir * seat + along * 0.06 * r, 0.0),
        (g.eye - g.eye_dir * seat - along * 0.06 * r, 0.0),
    ]);
    let hole = circle_pts(c, 0.017 * r);
    o.add(
        "body",
        place(
            profile::prism(&eye, &[hole], 1.4 * t, 0.2 * t),
            Quat::from_rotation_x(FRAC_PI_2),
            Vec3::ZERO,
        ),
    );

    let turn = Quat::from_rotation_y(-FRAC_PI_2);
    for (role, m) in o.0 {
        out.add(&role, place(m, turn, Vec3::ZERO));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Bucket links

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum LinkPart {
    #[default]
    HLink,
    SideLinks,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct BucketLink {
    pub part: LinkPart,
    pub length: f64,
    pub width: Option<f64>,
    pub cylinder_radius: Option<f64>,
    pub pin_diameter: Option<f64>,
    pub depth: Option<f64>,
}

impl Default for BucketLink {
    fn default() -> Self {
        Self {
            part: LinkPart::HLink,
            length: 0.3,
            width: None,
            cylinder_radius: None,
            pin_diameter: None,
            depth: None,
        }
    }
}

struct LinkGeom {
    l: f32,
    k: f32,
    pin_d: f32,
    depth: f32,
    /// The H-link's fork: inner gap and arm thickness.
    fork_gap: f32,
    arm_t: f32,
    rr: f32,
    width: f32,
}

impl LinkGeom {
    fn new(b: &BucketLink) -> Self {
        let l = b.length as f32;
        let f = |v: Option<f64>, d: f32| v.map(|v| v as f32).unwrap_or(d);
        let k = l / 0.3;
        let pin_d = f(b.pin_diameter, 0.14 * l);
        let rr = 0.6 * f(b.cylinder_radius, 0.113 * l);
        let (fork_gap, arm_t) = (3.2 * rr + 0.004 * k, 0.32 * pin_d);
        Self {
            l,
            k,
            pin_d,
            depth: f(b.depth, 2.3 * pin_d),
            fork_gap,
            arm_t,
            rr,
            width: f(
                b.width,
                match b.part {
                    LinkPart::HLink => 0.523 * l,
                    LinkPart::SideLinks => 0.547 * l,
                },
            ),
        }
    }
}

impl BucketLink {
    pub fn check(&self) -> Result<(), String> {
        let l = self.length;
        within("length", l, 0.1, 3.0)?;
        opt("pin_diameter", self.pin_diameter, 0.06 * l, 0.3 * l)?;
        opt("cylinder_radius", self.cylinder_radius, 0.04 * l, 0.3 * l)?;
        let g = LinkGeom::new(self);
        opt(
            "depth",
            self.depth,
            1.6 * g.pin_d as f64,
            (4.0 * g.pin_d as f64).min(0.8 * l),
        )?;
        let fork = (g.fork_gap + 2.0 * g.arm_t) as f64;
        opt("width", self.width, fork + 0.004, 12.0 * l)
    }

    /// Points other parts connect to, in the link's frame.
    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        vec![("pin_a", [0.0; 3]), ("pin_b", [self.length, 0.0, 0.0])]
    }
}

/// A forged link bar between two eyes, `t` thick about the plane `y`: a
/// waisted outline with round eyes, thick rims and a thinner web between
/// them, every edge rolled.
fn forged_bar(o: &mut Out, a: (Vec2, f32), b: (Vec2, f32), y: f32, t: f32) {
    let d = b.0 - a.0;
    let l = d.length().max(1e-4);
    let u = d / l;
    let n = left(u);
    // Half depth along the bar: the eyes, blending into a slimmer waist.
    let waist = 0.72 * a.1.min(b.1);
    let half = |x: f32| {
        let k = |c: f32, r: f32| {
            let v = 1.0 - ((x - c).abs() / (2.1 * r)).min(1.0);
            let v = v * v * (3.0 - 2.0 * v);
            waist + (r - waist) * (1.6 * v).min(1.0)
        };
        k(0.0, a.1).max(k(l, b.1))
    };
    let mut outline = Vec::new();
    let arc = |out: &mut Vec<Vec2>, c: Vec2, r: f32, a0: f32| {
        for k in 0..=8 {
            let w = a0 + PI * k as f32 / 8.0;
            out.push(c + (u * w.cos() + n * w.sin()) * r);
        }
    };
    let side = |x0: f32, x1: f32, s: f32, inset: f32, out: &mut Vec<Vec2>| {
        for k in 0..=8 {
            let x = x0 + (x1 - x0) * k as f32 / 8.0;
            out.push(a.0 + u * x + n * (s * (half(x) - inset)));
        }
    };
    arc(&mut outline, a.0, a.1, FRAC_PI_2);
    side(0.04 * l, 0.96 * l, -1.0, 0.0, &mut outline);
    arc(&mut outline, b.0, b.1, -FRAC_PI_2);
    side(0.96 * l, 0.04 * l, 1.0, 0.0, &mut outline);
    // The pocket between the rims.
    let rim = 0.3 * waist;
    let (x0, x1) = (1.12 * a.1, l - 1.12 * b.1);
    let mut holes = Vec::new();
    if x1 - x0 > 0.5 * a.1 {
        let mut p = Vec::new();
        side(x0, x1, -1.0, rim, &mut p);
        side(x1, x0, 1.0, rim, &mut p);
        holes.push(g::round_poly(&p, 0.35 * waist, 4));
    }
    let flat = Quat::from_rotation_x(FRAC_PI_2);
    if holes.is_empty() {
        let m = profile::prism(&outline, &[], t, 0.28 * t);
        o.add("body", place(m, flat, Vec3::Y * y));
        return;
    }
    // The web runs through as the forging's middle, a rim on each face.
    let core = 0.4 * t;
    let m = profile::prism(&outline, &[], core, 0.0);
    o.add("body", place(m, flat, Vec3::Y * y));
    let h = 0.5 * (t - core) + 0.001;
    for s in [-1.0f32, 1.0] {
        let m = profile::prism(&outline, &holes, h, 0.45 * h);
        let at = y + s * (0.5 * t - 0.5 * h);
        o.add("body", place(m, flat, Vec3::Y * at));
    }
}

pub(crate) fn bucket_link(b: &BucketLink, o: &mut Out) -> Result<(), String> {
    let _cap = seg_cap(match b.part {
        LinkPart::HLink => 24,
        LinkPart::SideLinks => 12,
    });
    let g = LinkGeom::new(b);
    let (a, c) = (Vec2::ZERO, Vec2::new(g.l, 0.0));
    let r = g.depth * 0.5;
    let fork_w = g.fork_gap + 2.0 * g.arm_t;
    match b.part {
        LinkPart::HLink => {
            for s in [-1.0f32, 1.0] {
                let y = s * 0.5 * (g.fork_gap + g.arm_t);
                forged_bar(o, (a, r), (c, 0.92 * r), y, g.arm_t);
            }
            // The boss between the bucket's ears.
            let hw = g.width * 0.5;
            o.add("body", boss(a, 0.84 * r, -hw, hw));
            // Dust seals against the bucket's ears.
            for s in [-1.0f32, 1.0] {
                let (u, v) = (s * (hw - 0.22 * g.pin_d), s * (hw - 0.04 * g.pin_d));
                o.add("seal", rod_y(a, 0.9 * r, u.min(v), u.max(v)));
            }
            // The web that makes it an H.
            let web = [
                Vec2::new(0.2 * g.l, -0.3 * r),
                Vec2::new(0.55 * g.l, -0.3 * r),
                Vec2::new(0.55 * g.l, 0.3 * r),
                Vec2::new(0.2 * g.l, 0.3 * r),
            ];
            let y = g.fork_gap * 0.5 + 0.003;
            o.add("body", plate_xz(&web, -y, y, 0.004 * g.k));
            o.add(
                "pin",
                nipple(Vec3::new(0.0, 0.0, 0.83 * r), Vec3::Z, 0.2 * g.pin_d),
            );
        }
        LinkPart::SideLinks => {
            let tb = 0.3 * g.pin_d;
            for s in [-1.0f32, 1.0] {
                forged_bar(o, (a, r), (c, r), s * 0.5 * (g.width + tb), tb);
            }
            let half = g.width * 0.5 + tb;
            let bl = 0.25 * g.pin_d;
            let rb = 0.88 * r;
            let d_b = g.pin_d.min(2.2 * g.rr).max(1.26 * g.rr);
            for (p, d) in [(a, g.pin_d), (c, d_b)] {
                for s in [-1.0f32, 1.0] {
                    let (u, v) = (s * (half - 0.003), s * (half + bl));
                    o.add("body", boss(p, rb, u.min(v), u.max(v)));
                }
                pin_y(
                    o,
                    p,
                    -half - bl,
                    half + bl,
                    d,
                    Vec2::X * if p == a { 1.0 } else { -1.0 },
                    rb,
                );
            }
            // Seal rings in the joints, against the stick and the fork.
            for s in [-1.0f32, 1.0] {
                let (u, v) = (s * (half - tb - 0.0012), s * (half - tb + 0.004));
                for p in [a, c] {
                    o.add("seal", rod_y(p, 0.94 * r, u.min(v), u.max(v)));
                }
            }
            // Spacers from the bars in to the H-link's fork.
            let inner = fork_w * 0.5 + 0.002 * g.k;
            if g.width * 0.5 - inner > 0.004 {
                for s in [-1.0f32, 1.0] {
                    let (u, v) = (s * (g.width * 0.5 + 0.003), s * inner);
                    o.add("body", boss(c, 0.8 * rb, u.min(v), u.max(v)));
                }
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Swing bracket (king post)

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct SwingBracket {
    pub height: f64,
    pub boom_foot: [f64; 2],
    pub foot_gap: Option<f64>,
    pub cylinder_base: [f64; 2],
    pub cylinder_radius: Option<f64>,
    pub pin_diameter: Option<f64>,
    pub swing_pin_diameter: Option<f64>,
    pub swing_lug: Option<[f64; 3]>,
    pub swing_cylinder_radius: Option<f64>,
    pub plate: Option<f64>,
    pub hoses: bool,
    pub hose_diameter: Option<f64>,
    pub swivel_y: Option<f64>,
}

impl Default for SwingBracket {
    fn default() -> Self {
        Self {
            height: 0.21,
            boom_foot: [0.2, 0.27],
            foot_gap: None,
            cylinder_base: [0.3, -0.03],
            cylinder_radius: None,
            pin_diameter: None,
            swing_pin_diameter: None,
            swing_lug: None,
            swing_cylinder_radius: None,
            plate: None,
            hoses: true,
            hose_diameter: None,
            swivel_y: None,
        }
    }
}

struct BracketGeom {
    h: f32,
    k: f32,
    foot: Vec2,
    gap: f32,
    base: Vec2,
    r_c: f32,
    pin_d: f32,
    rs: f32,
    tc: f32,
}

impl BracketGeom {
    fn new(b: &SwingBracket) -> Self {
        let h = b.height as f32;
        // The casting's own sizes don't shrink with a short post.
        let s = h.max(0.34);
        let f = |v: Option<f64>, d: f32| v.map(|v| v as f32).unwrap_or(d);
        Self {
            h,
            k: s / 0.34,
            foot: Vec2::new(b.boom_foot[0] as f32, b.boom_foot[1] as f32),
            gap: f(b.foot_gap, 0.594 * s),
            base: Vec2::new(b.cylinder_base[0] as f32, b.cylinder_base[1] as f32),
            r_c: f(b.cylinder_radius, 0.127 * s),
            pin_d: f(b.pin_diameter, 0.132 * s),
            rs: 1.25 * f(b.swing_pin_diameter, 0.176 * s),
            tc: f(b.plate, 0.065 * s),
        }
    }
}

impl SwingBracket {
    pub fn check(&self) -> Result<(), String> {
        let h = self.height;
        within("height", h, 0.12, 2.0)?;
        within("boom_foot x", self.boom_foot[0], 0.3 * h, 2.0 * h)?;
        within("boom_foot z", self.boom_foot[1], -0.2 * h, 2.0 * h)?;
        within("cylinder_base x", self.cylinder_base[0], 0.3 * h, 2.0 * h)?;
        within("cylinder_base z", self.cylinder_base[1], -h, h)?;
        opt("foot_gap", self.foot_gap, 0.25 * h, 1.5 * h)?;
        opt("cylinder_radius", self.cylinder_radius, 0.05 * h, 0.25 * h)?;
        opt("pin_diameter", self.pin_diameter, 0.06 * h, 0.3 * h)?;
        opt(
            "swing_pin_diameter",
            self.swing_pin_diameter,
            0.08 * h,
            0.4 * h,
        )?;
        opt("plate", self.plate, 0.03 * h, 0.15 * h)?;
        opt(
            "swing_cylinder_radius",
            self.swing_cylinder_radius,
            0.05 * h,
            0.24 * h,
        )?;
        if let Some(lug) = self.swing_lug {
            for (i, v) in lug.iter().enumerate() {
                within(&format!("swing_lug[{i}]"), *v, -1.5 * h, 1.5 * h)?;
            }
            within("swing_lug z", lug[2], -0.3 * h, 0.3 * h)?;
        }
        let g = BracketGeom::new(self);
        if g.gap < 2.3 * g.r_c + 0.9 * g.r_c + 0.01 {
            return Err("foot_gap is too small for the boom cylinder's lug".into());
        }
        let lug = self.swing_lug.map(|l| Vec2::new(l[0] as f32, l[1] as f32));
        if lug.is_some_and(|lug| lug.y.abs() < g.gap * 0.5 + g.tc + 0.7 * g.pin_d) {
            return Err("swing_lug is inside the bracket: move it out sideways (y)".into());
        }
        if g.foot.distance(g.base) < 0.56 * g.gap + 1.1 * g.r_c {
            return Err("cylinder_base is too close to boom_foot".into());
        }
        Ok(())
    }

    /// Points other parts connect to, in the bracket's frame.
    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        let h = self.height;
        let mut out = vec![
            ("swing_pin_top", [0.0, 0.0, h * 0.5]),
            ("swing_pin_bottom", [0.0, 0.0, -h * 0.5]),
            ("boom_foot_pin", [self.boom_foot[0], 0.0, self.boom_foot[1]]),
            (
                "boom_cylinder_base",
                [self.cylinder_base[0], 0.0, self.cylinder_base[1]],
            ),
        ];
        if self.hoses {
            out.push((
                "swivel",
                [self.boom_foot[0], self.swivel_y() as f64, self.boom_foot[1]],
            ));
        }
        if let Some(lug) = self.swing_lug {
            out.push(("swing_cylinder_lug", lug));
        }
        out
    }
}

impl SwingBracket {
    fn hose_d(&self) -> f32 {
        self.hose_diameter
            .map(|v| v as f32)
            .unwrap_or(0.012 * BracketGeom::new(self).k)
    }

    /// The hose swivels' blocks on the boom foot pin, outside the boom's.
    fn swivel_y(&self) -> f32 {
        let g = BracketGeom::new(self);
        self.swivel_y.map(|v| v as f32).unwrap_or(
            g.gap * 0.5
                + g.tc
                + 0.3 * g.pin_d
                + swivel_layers(g.pin_d, self.hose_d()).0
                + 1.5 * self.hose_d(),
        )
    }
}

pub(crate) fn swing_bracket(b: &SwingBracket, o: &mut Out) -> Result<(), String> {
    let _cap = seg_cap(20);
    let g = BracketGeom::new(b);
    let (h, k, rs) = (g.h, g.k, g.rs);
    let hh = h * 0.5;
    let af = 0.009 * k.sqrt();
    // The post: knuckles top and bottom round the swing pin, a waist
    // between, every step a cast radius.
    let c = 0.016 * k;
    let mut prof = vec![(0.0, -hh)];
    let arc = |prof: &mut Vec<(f32, f32)>, cx: f32, cz: f32, a0: f32, a1: f32| {
        for i in 0..=4 {
            let a = a0 + (a1 - a0) * i as f32 / 4.0;
            prof.push((cx + c * a.cos(), cz + c * a.sin()));
        }
    };
    let (z0, z1) = (hh - 0.3 * h, hh - 0.36 * h);
    let rw = 0.84 * rs;
    arc(&mut prof, rs - c, -hh + c, -FRAC_PI_2, 0.0);
    prof.extend([(rs, -z0), (rw, -z1), (rw, z1), (rs, z0)]);
    arc(&mut prof, rs - c, hh - c, 0.0, FRAC_PI_2);
    prof.push((0.0, hh));
    o.add("body", g::lathe(&prof, segs(rs)));
    for z in [-0.3 * h, 0.3 * h] {
        o.add(
            "fitting",
            nipple(Vec3::new(-rs * 0.98, 0.0, z), -Vec3::X, af),
        );
    }
    // Cheeks, cast: a base round the post and out beside the web, and
    // over it an arm up and forward to the boom foot pin. Faces crowned
    // to large soft edges.
    let rf = 1.45 * g.pin_d;
    let rk = 0.04 * k;
    let zc = hh - rk - 0.004 * k;
    let (y0, y1) = (g.gap * 0.5, g.gap * 0.5 + g.tc);
    // The web between the cheeks, clear of the boom's foot and the
    // cylinder's eye.
    let xw = (g.foot.x - 0.56 * g.gap - 0.012 * k)
        .min(g.base.x - 1.3 * g.r_c)
        .max(0.5 * rs);
    let xb = (xw - 0.5 * rk).max(0.9 * rs);
    let base = hull(&[
        (Vec2::new(0.25 * rs, zc), rk),
        (Vec2::new(0.25 * rs, -zc), rk),
        (Vec2::new(xb, -zc), rk),
        (Vec2::new(xb, zc), rk),
    ]);
    let arm = hull(&[
        (g.foot, rf),
        (Vec2::new(0.25 * rs, zc - 0.5 * rk), 0.5 * rk),
        (Vec2::new(0.25 * rs, -0.2 * zc), 0.5 * rk),
        (Vec2::new(xb, -0.55 * zc), 0.5 * rk),
    ]);
    let step = 0.3 * g.tc;
    for s in [-1.0f32, 1.0] {
        let (a, b) = (s * y0, s * (y1 - step));
        o.add(
            "body",
            cast_soft(&base, a.min(b), a.max(b), s, 0.55 * g.tc, 0.3 * g.tc),
        );
        let (a, b) = (s * (y0 + 0.002), s * y1);
        o.add(
            "body",
            cast_soft(&arm, a.min(b), a.max(b), s, 0.9 * g.tc, 0.45 * g.tc),
        );
    }
    let web = hull(&[
        (Vec2::new(0.55 * rs, zc), rk),
        (Vec2::new(0.55 * rs, -zc), rk),
        (Vec2::new(xw - 0.5 * rk, zc + 0.5 * rk), 0.5 * rk),
        (Vec2::new(xw - 0.5 * rk, -zc - 0.5 * rk), 0.5 * rk),
    ]);
    o.add("body", plate_xz(&web, -y0 - 0.004, y0 + 0.004, 0.0));
    // Boom foot fork: bosses and the pin.
    let rb = 1.25 * g.pin_d;
    let bl = 0.3 * g.pin_d;
    for s in [-1.0f32, 1.0] {
        let (u, v) = (s * (y1 - 0.45 * g.tc), s * (y1 + bl));
        o.add("body", boss(g.foot, rb, u.min(v), u.max(v)));
    }
    let back = (Vec2::new(0.25 * rs, 0.0) - g.foot).normalize_or(-Vec2::X);
    // A raised rib down each arm from the pin boss.
    let rib = hull(&[
        (g.foot, 0.8 * rb),
        (
            g.foot + back * (g.foot.y + 0.2 * zc).max(2.0 * rb),
            0.35 * rb,
        ),
    ]);
    for s in [-1.0f32, 1.0] {
        let (u, v) = (s * (y1 - 0.3 * g.tc), s * (y1 + 0.55 * bl));
        o.add(
            "body",
            cast_soft(&rib, u.min(v), u.max(v), s, 0.3 * rb, 0.5 * bl),
        );
    }
    pin_y(o, g.foot, -y1 - bl, y1 + bl, g.pin_d, back, rb);
    o.add(
        "fitting",
        nipple(xz(g.foot + Vec2::Y * rb * 0.98, y1 + bl * 0.5), Vec3::Z, af),
    );
    // Hoses each side: from a bulkhead on the cheek up to the swivel on
    // the boom foot pin, where the boom's own hoses begin.
    if b.hoses {
        let d = b.hose_d();
        let foot = Vec2::new(0.35 * rs, -0.45 * zc);
        for s in [-1.0f32, 1.0] {
            let y = s * (y1 + 0.9 * d);
            let back = g::brick(Vec3::new(2.4 * d, 2.4 * d, 4.4 * d), 0.2 * d);
            o.add("clamp", place(back, Quat::IDENTITY, xz(foot, y)));
            // The pair is one over the other across the bracket.
            add_swivel(
                &Swivel {
                    from: Vec3::new(foot.x + 2.0 * d, y, foot.y),
                    leave: Vec3::X,
                    facing: Vec3::Y * s,
                    pin: g.foot,
                    y: s * b.swivel_y(),
                    bow: Vec2::new(0.09 * k, -0.05 * k),
                    count: 2,
                    d,
                    post: None,
                },
                o,
            );
        }
    }
    // Boom cylinder base lug, on the front of the web.
    let r = g.r_c;
    clevis(
        o,
        g.base,
        &[
            (Vec2::new(xw - 0.004, (g.base.y + 1.5 * r).min(zc)), 0.0),
            (Vec2::new(xw - 0.004, (g.base.y - 1.5 * r).max(-zc)), 0.0),
        ],
        1.12 * r,
        2.3 * r + 0.004 * k,
        (0.4 * r).max(0.012 * k),
        0.88 * r,
        0.26 * r,
        -Vec2::X,
    );
    // Ears for the swing cylinder, out of the side of a cheek: a clevis on
    // an upright pin, its rod eye between them.
    let Some(swing_lug) = b.swing_lug else {
        return Ok(());
    };
    let lug = Vec2::new(swing_lug[0] as f32, swing_lug[1] as f32);
    let zl = swing_lug[2] as f32;
    let r = b
        .swing_cylinder_radius
        .map(|v| v as f32)
        .unwrap_or(0.72 * g.r_c);
    let sy = lug.y.signum();
    let yf = sy * (y1 - 0.35 * g.tc);
    let out = (lug - Vec2::new(0.6 * lug.x, yf)).normalize_or(Vec2::new(0.0, sy));
    let ear = hull(&[
        (lug, 1.12 * r),
        (Vec2::new(0.3 * rs, yf), 0.0),
        (Vec2::new((0.3 * rs + 3.4 * r).min(xw), yf), 0.0),
    ]);
    // (Built with its pin along Y, then stood up: Y -> Z.)
    let up = Quat::from_rotation_x(FRAC_PI_2);
    let flip = |p: Vec2| Vec2::new(p.x, -p.y);
    let ear: Vec<Vec2> = ear.iter().rev().map(|p| flip(*p)).collect();
    let mut e = Out::default();
    let gap = 2.3 * r + 0.004 * k;
    let t = (0.42 * r).max(0.012 * k);
    e.add("body", ears(&ear, gap, t, 0.18 * t));
    let half = 0.5 * gap + t;
    for s in [-1.0f32, 1.0] {
        let (u, v) = (s * (half - 0.003), s * (half + 0.2 * r));
        e.add("body", boss(flip(lug), 0.88 * r, u.min(v), u.max(v)));
    }
    pin_y(
        &mut e,
        flip(lug),
        -half - 0.2 * r,
        half + 0.2 * r,
        (1.26 * 0.6 * r).max(0.02 * k),
        flip(out),
        0.88 * r,
    );
    for (role, m) in e.0 {
        o.add(&role, place(m, up, Vec3::Z * zl));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Dozer blade

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct DozerBlade {
    pub width: f64,
    pub height: f64,
    pub reach: f64,
    pub drop: f64,
    pub curve: f64,
    pub arm_spacing: f64,
    pub arm_depth: Option<f64>,
    pub ribs: usize,
    pub edge_segments: usize,
    pub bolts: usize,
    pub cylinder_lug: Option<[f64; 2]>,
    pub cylinder_radius: Option<f64>,
    pub pin_diameter: Option<f64>,
    pub plate: Option<f64>,
}

impl Default for DozerBlade {
    fn default() -> Self {
        Self {
            width: 1.55,
            height: 0.32,
            reach: 0.62,
            drop: 0.2,
            curve: 0.045,
            arm_spacing: 0.4,
            arm_depth: None,
            ribs: 4,
            edge_segments: 2,
            bolts: 5,
            cylinder_lug: None,
            cylinder_radius: None,
            pin_diameter: None,
            plate: None,
        }
    }
}

struct BladeGeom {
    k: f32,
    w: f32,
    t: f32,
    /// The moldboard's centre line from the bottom up (x, z).
    path: Vec<Vec2>,
    arm_d: f32,
    arm_w: f32,
    lug: Vec2,
    r_c: f32,
    pin_d: f32,
    spacing: f32,
    drop: f32,
}

/// x of an open path at height z.
fn x_at_z(path: &[Vec2], z: f32) -> f32 {
    for w in path.windows(2) {
        if (w[0].y - z) * (w[1].y - z) <= 0.0 && (w[0].y - w[1].y).abs() > 1e-7 {
            return w[0].x + (w[1].x - w[0].x) * (z - w[0].y) / (w[1].y - w[0].y);
        }
    }
    if z < path[0].y {
        path[0].x
    } else {
        path[path.len() - 1].x
    }
}

impl BladeGeom {
    fn new(b: &DozerBlade) -> Self {
        let h = b.height as f32;
        let k = h / 0.32;
        let f = |v: Option<f64>, d: f32| v.map(|v| v as f32).unwrap_or(d);
        let (reach, drop, curve) = (b.reach as f32, b.drop as f32, b.curve as f32);
        let lo = Vec2::new(reach, -drop + 0.03 * k);
        let hi = Vec2::new(reach - 0.1 * h, -drop + h);
        let n = 14;
        let path: Vec<Vec2> = (0..=n)
            .map(|i| {
                let u = i as f32 / n as f32;
                lo.lerp(hi, u) - Vec2::X * curve * 4.0 * u * (1.0 - u)
            })
            .collect();
        let t = f(b.plate, 0.025 * h);
        let top_rail_back = x_at_z(&path, -drop + 0.88 * h) - t * 0.5 - 0.05 * k;
        Self {
            k,
            w: b.width as f32,
            t,
            arm_d: f(b.arm_depth, 0.28 * h),
            arm_w: 0.07 * k,
            lug: v2(
                b.cylinder_lug,
                Vec2::new(top_rail_back - 0.06 * k, -drop + 0.88 * h),
            ),
            r_c: f(b.cylinder_radius, 0.112 * h),
            pin_d: f(b.pin_diameter, 0.125 * h),
            spacing: b.arm_spacing as f32,
            drop,
            path,
        }
    }

    fn len(&self) -> f32 {
        path_length(&self.path)
    }

    fn edge_front(&self) -> Vec2 {
        let d0 = (self.path[1] - self.path[0]).normalize();
        let nf = -left(d0);
        self.path[0] + nf * (self.t * 0.5 + 0.014 * self.k) - d0 * 0.03 * self.k
    }
}

impl DozerBlade {
    pub fn check(&self) -> Result<(), String> {
        let h = self.height;
        within("height", h, 0.15, 2.5)?;
        within("width", self.width, 2.0 * h, 12.0 * h)?;
        within("reach", self.reach, 0.8 * h, 6.0 * h)?;
        within("drop", self.drop, -0.5 * h, 2.0 * h)?;
        within("curve", self.curve, 0.0, 0.3 * h)?;
        within(
            "arm_spacing",
            self.arm_spacing,
            0.6 * h,
            self.width - 0.5 * h,
        )?;
        opt("arm_depth", self.arm_depth, 0.12 * h, 0.36 * h)?;
        opt("cylinder_radius", self.cylinder_radius, 0.05 * h, 0.3 * h)?;
        opt("pin_diameter", self.pin_diameter, 0.05 * h, 0.3 * h)?;
        opt("plate", self.plate, 0.012 * h, 0.08 * h)?;
        count("ribs", self.ribs, 0, 12)?;
        count("edge_segments", self.edge_segments, 1, 6)?;
        count("bolts", self.bolts, 0, 12)?;
        if let Some(p) = self.cylinder_lug {
            within("cylinder_lug x", p[0], 0.1 * self.reach, self.reach)?;
            within("cylinder_lug z", p[1], -self.drop, -self.drop + 1.5 * h)?;
        }
        Ok(())
    }

    /// Points other parts connect to, in the blade's frame.
    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        let g = BladeGeom::new(self);
        let e = g.edge_front();
        vec![
            ("arm_pin_l", [0.0, self.arm_spacing * 0.5, 0.0]),
            ("arm_pin_r", [0.0, -self.arm_spacing * 0.5, 0.0]),
            ("cylinder_lug", [g.lug.x as f64, 0.0, g.lug.y as f64]),
            ("cutting_edge", [e.x as f64, 0.0, -self.drop]),
        ]
    }
}

pub(crate) fn dozer_blade(b: &DozerBlade, o: &mut Out) -> Result<(), String> {
    let g = BladeGeom::new(b);
    let (k, w, t) = (g.k, g.w, g.t);
    let half = w * 0.5;
    let te = 0.012 * k;
    let inner = half - te + 0.003;
    let len = g.len();
    // Moldboard: a rolled plate, hollow to the front.
    o.add(
        "body",
        plate_xz(&band(&g.path, -t * 0.5, t * 0.5), -inner, inner, 0.2 * t),
    );
    // End plates, standing forward of the moldboard.
    let mut end = offset_path(&g.path, -(t * 0.5 + 0.014 * k));
    let (lo, hi) = (g.path[0], g.path[g.path.len() - 1]);
    end.push(hi + Vec2::new(-0.085 * k, 0.006 * k));
    end.push(lo + Vec2::new(-0.1 * k, -0.012 * k));
    for s in [-1.0f32, 1.0] {
        let (a, c) = (s * (half - te), s * half);
        o.add("body", plate_xz(&end, a.min(c), a.max(c), 0.2 * te));
    }
    // Box rails along the back, top and bottom, and ribs between them.
    let back = t * 0.5 - 0.002;
    let top = band(
        &sub_path(&g.path, 0.8 * len, 0.97 * len),
        back,
        back + 0.05 * k,
    );
    o.add("body", plate_xz(&top, -inner, inner, 0.004 * k));
    let bottom = band(
        &sub_path(&g.path, 0.03 * len, 0.17 * len),
        back,
        back + 0.04 * k,
    );
    o.add("body", plate_xz(&bottom, -inner, inner, 0.004 * k));
    let rib = band(
        &sub_path(&g.path, 0.16 * len, 0.81 * len),
        back,
        back + 0.03 * k,
    );
    for i in 0..b.ribs {
        let y = (inner - 0.05 * k) * (2.0 * (i as f32 + 0.5) / b.ribs as f32 - 1.0);
        // Keep clear of the push arms.
        if (y.abs() - g.spacing * 0.5).abs() < g.arm_w * 0.5 + 0.012 * k {
            continue;
        }
        o.add(
            "body",
            plate_xz(&rib, y - 0.005 * k, y + 0.005 * k, 0.0015 * k),
        );
    }

    // Cutting edge: flat bars bolted across the bottom of the front.
    let d0 = (g.path[1] - g.path[0]).normalize();
    let nf = -left(d0);
    let a = g.path[0] + nf * (t * 0.5 - 0.002);
    let tb = 0.014 * k;
    let he = 0.085 * k;
    let bar = [
        a - d0 * 0.03 * k,
        a - d0 * 0.03 * k + nf * 0.4 * tb,
        a - d0 * 0.01 * k + nf * tb,
        a + d0 * he + nf * tb,
        a + d0 * he,
    ];
    let n = b.edge_segments;
    let gap = 0.006 * k;
    let seg = (2.0 * inner - gap * (n as f32 - 1.0)) / n as f32;
    let face = Quat::from_rotation_arc(Vec3::Z, xz(nf, 0.0));
    for i in 0..n {
        let y0 = -inner + (seg + gap) * i as f32;
        o.add("edge", plate_xz(&bar, y0, y0 + seg, 0.0015 * k));
        for j in 0..b.bolts {
            let y = y0 + seg * (j as f32 + 0.5) / b.bolts as f32;
            for (_, m) in g::fastener(0.014 * k, BoltStyle::Rivet, false) {
                o.add("bolt", place(m, face, xz(a + d0 * 0.5 * he + nf * tb, y)));
            }
        }
    }

    // Push arms from the pins to the back of the moldboard, between the
    // rails, with a cross tube.
    let ra = g.arm_d * 0.5;
    let za = g.path[0].y + (g.path[g.path.len() - 1].y - g.path[0].y) * 0.4;
    let xa = x_at_z(&g.path, za) - t * 0.5 - ra + 0.006 * k;
    let arm = hull(&[(Vec2::ZERO, ra), (Vec2::new(xa, za), ra)]);
    let rb = (1.2 * g.pin_d).min(ra - 0.004 * k);
    let cross = Vec2::new(xa * 0.62, za * 0.62);
    for s in [-1.0f32, 1.0] {
        let y = s * g.spacing * 0.5;
        o.add(
            "body",
            box_section(
                &arm,
                g.arm_w,
                0.2 * g.arm_w,
                0.004 * k,
                SidePlates::Inset,
                0.002 * k,
            )
            .translated(y),
        );
        for e in [-1.0f32, 1.0] {
            let (u, v) = (
                y + e * (g.arm_w * 0.5 - 0.008 * k),
                y + e * (g.arm_w * 0.5 + 0.008 * k),
            );
            o.add("body", boss(Vec2::ZERO, rb, u.min(v), u.max(v)));
        }
    }
    let yc = g.spacing * 0.5 - g.arm_w * 0.5 + 0.008 * k;
    o.add("body", boss(cross, 0.6 * ra, -yc, yc));

    // Lug for the blade cylinder's rod eye, on the top rail.
    let rr = 0.6 * g.r_c;
    let top_back = |z: f32| x_at_z(&g.path, z) - t * 0.5 - 0.05 * k + 0.004;
    let zt = -g.drop + b.height as f32;
    let (z1, z2) = (
        (g.lug.y + 1.6 * rr).min(zt - 0.02 * k),
        (g.lug.y - 1.6 * rr).max(zt - 0.2 * b.height as f32),
    );
    clevis(
        o,
        g.lug,
        &[
            (Vec2::new(top_back(z1), z1), 0.0),
            (Vec2::new(top_back(z2), z2), 0.0),
        ],
        1.55 * rr,
        2.6 * rr + 0.006 * k,
        (0.42 * g.r_c).max(0.01 * k),
        1.24 * rr,
        0.0,
        Vec2::X,
    );
    Ok(())
}

trait Translated {
    fn translated(self, y: f32) -> Self;
}

impl Translated for MeshData {
    fn translated(self, y: f32) -> Self {
        place(self, Quat::IDENTITY, Vec3::new(0.0, y, 0.0))
    }
}

// ---------------------------------------------------------------------------
// Hose run

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum HoseEnds {
    #[default]
    Fitting,
    Block,
    Plain,
}

/// A hose loop past the end of a run: the lines go on `length` along the
/// run's direction, turn toward `toward` and end `droop` to that side in a
/// bulkhead block (rigid: it belongs to the part the run is on).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct HoseLoop {
    pub length: f64,
    pub droop: f64,
    pub toward: [f64; 3],
    pub strap: f64,
}

impl Default for HoseLoop {
    fn default() -> Self {
        Self {
            length: 0.3,
            droop: 0.2,
            toward: [0.0, 0.0, -1.0],
            strap: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct HoseRun {
    pub points: Vec<[f64; 3]>,
    pub normal: [f64; 3],
    pub count: usize,
    pub diameter: f64,
    pub pitch: Option<f64>,
    pub clamp_spacing: f64,
    pub ends: HoseEnds,
    pub steel: bool,
    pub start_loop: Option<HoseLoop>,
    pub end_loop: Option<HoseLoop>,
}

impl Default for HoseRun {
    fn default() -> Self {
        Self {
            points: Vec::new(),
            normal: [0.0, 0.0, 1.0],
            count: 4,
            diameter: 0.012,
            pitch: None,
            clamp_spacing: 0.3,
            ends: HoseEnds::Fitting,
            steel: false,
            start_loop: None,
            end_loop: None,
        }
    }
}

/// A run's centre line: the control points (loops included), the rounded
/// path, across-the-bundle vectors along it, and the arc lengths between
/// which it lies clamped on the surface.
struct RunPath {
    path: Vec<Vec3>,
    side: Vec<Vec3>,
    cum: Vec<f32>,
    clamped: (f32, f32),
}

impl RunPath {
    fn total(&self) -> f32 {
        self.cum[self.cum.len() - 1]
    }

    /// Point, frame (X along the run, Y across the bundle, Z off the
    /// surface) at arc length `s`.
    fn frame_at(&self, s: f32) -> (Vec3, Quat) {
        let i = self
            .cum
            .partition_point(|c| *c < s)
            .clamp(1, self.path.len() - 1);
        let (a, b) = (self.path[i - 1], self.path[i]);
        let l = (self.cum[i] - self.cum[i - 1]).max(1e-9);
        let t = (b - a) / l;
        let u = ((s - self.cum[i - 1]) / l).clamp(0.0, 1.0);
        let sd = self.side[i - 1].lerp(self.side[i], u);
        let sd = (sd - t * sd.dot(t)).normalize_or(self.side[i]);
        (
            a.lerp(b, u),
            Quat::from_mat3(&Mat3::from_cols(t, sd, t.cross(sd))),
        )
    }

    /// Adds a vertex at arc length `s`; its index.
    fn split(&mut self, s: f32) -> usize {
        let i = self
            .cum
            .partition_point(|c| *c < s - 1e-5)
            .min(self.path.len() - 1);
        if (self.cum[i] - s).abs() <= 1e-5 || i == 0 {
            return i;
        }
        let u = (s - self.cum[i - 1]) / (self.cum[i] - self.cum[i - 1]).max(1e-9);
        self.path.insert(i, self.path[i - 1].lerp(self.path[i], u));
        self.side.insert(
            i,
            self.side[i - 1]
                .lerp(self.side[i], u)
                .normalize_or(self.side[i]),
        );
        self.cum.insert(i, s);
        i
    }
}

impl HoseRun {
    pub fn check(&self) -> Result<(), String> {
        if self.points.len() < 2 {
            return Err("needs 2+ points".into());
        }
        if self
            .points
            .iter()
            .flatten()
            .chain(&self.normal)
            .any(|v| !v.is_finite() || v.abs() > 100.0)
        {
            return Err("points and normal must be finite (metres)".into());
        }
        if g::v3(self.normal).length() < 1e-3 {
            return Err("normal must not be zero".into());
        }
        let d = self.diameter;
        within("diameter", d, 0.005, 0.08)?;
        count("count", self.count, 1, 8)?;
        opt("pitch", self.pitch, 1.3 * d, 6.0 * d)?;
        within("clamp_spacing", self.clamp_spacing, 5.0 * d, 5.0)?;
        for (what, l) in [
            ("start_loop", &self.start_loop),
            ("end_loop", &self.end_loop),
        ] {
            let Some(l) = l else { continue };
            within(&format!("{what} length"), l.length, 6.0 * d, 5.0)?;
            within(&format!("{what} droop"), l.droop, 6.0 * d, 5.0)?;
            within(&format!("{what} strap"), l.strap, 0.0, 2.0)?;
            if l.toward.iter().any(|v| !v.is_finite()) || g::v3(l.toward).length() < 1e-3 {
                return Err(format!("{what} toward must be a direction"));
            }
        }
        self.path().map(|_| ())
    }

    fn sizes(&self) -> (f32, f32, f32, Vec3) {
        let d = self.diameter as f32;
        let pitch = self.pitch.map(|p| p as f32).unwrap_or(1.7 * d);
        (
            d,
            pitch,
            pitch * (self.count as f32 - 1.0) * 0.5,
            g::v3(self.normal).normalize(),
        )
    }

    /// The centre line at hose height, loops included, corners rounded.
    fn path(&self) -> Result<RunPath, String> {
        let (d, _, half_w, n) = self.sizes();
        let h0 = 0.8 * d;
        let mut ctrl: Vec<Vec3> = self.points.iter().map(|p| g::v3(*p) + n * h0).collect();
        let r_min = 6.0 * d + half_w;
        let hook = |p: Vec3, from: Vec3, l: &HoseLoop, what: &str| {
            let t = (p - from).normalize_or(Vec3::X);
            let to = g::v3(l.toward).normalize();
            let side = to - t * to.dot(t);
            if side.length() < 0.2 {
                return Err(format!(
                    "{what}: `toward` points along the run; give the way the loop turns"
                ));
            }
            let c = p + t * l.length as f32;
            Ok([c, c + side.normalize() * l.droop as f32])
        };
        let np = ctrl.len();
        let (first, last) = (ctrl[0], ctrl[np - 1]);
        let mut lead = 0;
        // A loop's first leg carries the end segment straight on, so the
        // end point moves out to the corner (and is found again below).
        if let Some(l) = &self.start_loop {
            let [c, e] = hook(first, ctrl[1], l, "start_loop")?;
            ctrl[0] = c;
            ctrl.insert(0, e);
            lead = 1;
        }
        if let Some(l) = &self.end_loop {
            let [c, e] = hook(last, ctrl[np - 2 + lead], l, "end_loop")?;
            ctrl[np - 1 + lead] = c;
            ctrl.push(e);
        }
        let keep = 2.6 * d;
        let path = g::fillet(&ctrl, r_min, [keep, keep]).map_err(|e| match e {
            g::FilletErr::EndTooShort(end) => format!(
                "the {} segment is shorter than its end fittings need straight ({keep:.3} m)",
                if end { "last" } else { "first" }
            ),
            g::FilletErr::TooTight(i, r)
                if (lead == 1 && i <= 1) || (self.end_loop.is_some() && i + 1 >= lead + np) =>
            {
                format!(
                    "the {} bends tighter than 6x the hose diameter ({r_min:.3} m radius for the bundle; only {r:.3} m fits): make its length and droop larger",
                    if lead == 1 && i <= 1 {
                        "start_loop"
                    } else {
                        "end_loop"
                    }
                )
            }
            g::FilletErr::TooTight(i, r) => format!(
                "bends tighter than 6x the hose diameter ({r_min:.3} m radius for the bundle) at point {}: only {r:.3} m fits; move the points apart or soften the corner",
                i - lead
            ),
        })?;
        // Across the bundle: along the surface and square to the run at
        // the start, then carried along without twisting (a loop that
        // lifts off the surface keeps its hoses side by side).
        let np = path.len();
        let mut cum = vec![0.0f32];
        for w in path.windows(2) {
            cum.push(cum[cum.len() - 1] + w[0].distance(w[1]));
        }
        // Where the run's own end points lie along the path: a vertex is
        // put there.
        let mut rp = RunPath {
            side: vec![Vec3::ZERO; np],
            clamped: (0.0, cum[np - 1]),
            path,
            cum,
        };
        let along = |rp: &RunPath, p: Vec3| {
            let mut best = (f32::MAX, 0.0);
            for (i, w) in rp.path.windows(2).enumerate() {
                let l = w[0].distance(w[1]).max(1e-9);
                let u = ((p - w[0]).dot(w[1] - w[0]) / (l * l)).clamp(0.0, 1.0);
                let gap = p.distance(w[0].lerp(w[1], u));
                if gap < best.0 {
                    best = (gap, rp.cum[i] + u * l);
                }
            }
            best.1
        };
        let (sa, sb) = (along(&rp, first), along(&rp, last));
        let ia = if self.start_loop.is_some() {
            rp.split(sa)
        } else {
            0
        };
        let ib = if self.end_loop.is_some() {
            rp.split(sb)
        } else {
            rp.path.len() - 1
        };
        let RunPath { path, cum, .. } = rp;
        let np = path.len();
        let tan = |i: usize| {
            (path[(i + 1).min(np - 1)] - path[i.saturating_sub(1)]).normalize_or(Vec3::X)
        };
        let on_surface = |i: usize| {
            let s = n.cross(tan(i));
            (s.length() >= 0.2).then(|| s.normalize())
        };
        let mut side = vec![Vec3::ZERO; np];
        side[ia] = on_surface(ia).ok_or(
            "the run goes straight along its normal: give the normal of the surface it lies on",
        )?;
        for i in ia + 1..np {
            side[i] = match on_surface(i) {
                Some(s) if i <= ib => s,
                _ => {
                    let q = Quat::from_rotation_arc(tan(i - 1), tan(i));
                    (q * side[i - 1]).normalize_or(side[i - 1])
                }
            };
        }
        for i in (0..ia).rev() {
            let q = Quat::from_rotation_arc(tan(i + 1), tan(i));
            side[i] = (q * side[i + 1]).normalize_or(side[i + 1]);
        }
        Ok(RunPath {
            clamped: (cum[ia], cum[ib]),
            path,
            side,
            cum,
        })
    }

    /// The middle of the bundle at the two ends of the clamped run, at
    /// hose height, and the middle of each loop's end block.
    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        let (d, _, _, n) = self.sizes();
        let lift = n * 0.8 * d;
        let a3 = |v: Vec3| [v.x as f64, v.y as f64, v.z as f64];
        let mut v = match (self.points.first(), self.points.last()) {
            (Some(a), Some(b)) => vec![
                ("start", a3(g::v3(*a) + lift)),
                ("end", a3(g::v3(*b) + lift)),
            ],
            _ => return Vec::new(),
        };
        if self.points.len() >= 2 && (self.start_loop.is_some() || self.end_loop.is_some()) {
            if let Ok(p) = self.path() {
                if self.start_loop.is_some() {
                    v.push(("start_block", a3(p.path[0])));
                }
                if self.end_loop.is_some() {
                    v.push(("end_block", a3(p.path[p.path.len() - 1])));
                }
            }
        }
        v
    }
}

/// A light crimped fitting at the origin along +Z: nut and ferrule.
fn light_fitting(d: f32) -> MeshData {
    let mut m = g::hex(1.45 * d, 0.0, 0.7 * d, 0.08 * d, 0.08 * d);
    merge(
        &mut m,
        g::lathe(
            &[
                (0.0, 0.6 * d),
                (0.66 * d, 0.6 * d),
                (0.66 * d, 2.3 * d),
                (0.56 * d, 2.4 * d),
                (0.0, 2.4 * d),
            ],
            6,
        ),
    );
    m
}

pub(crate) fn hose_run(h: &HoseRun, o: &mut Out) -> Result<(), String> {
    let (d, pitch, half_w, _) = h.sizes();
    let h0 = 0.8 * d;
    let mut rp = h.path()?;
    let (sa, sb) = rp.clamped;
    let ia = rp.split(sa);
    let ib = rp.split(sb);
    let np = rp.path.len();
    if ia >= ib || np < 2 {
        return Err("the points lie on top of each other".into());
    }
    let total = rp.total();
    let loops = [h.start_loop.is_some(), h.end_loop.is_some()];
    let dir = |i: usize, j: usize| (rp.path[j] - rp.path[i]).normalize_or(Vec3::X);
    let (t0, t1) = (dir(0, 1), dir(np - 2, np - 1));
    let segs = if d < 0.02 { 6 } else { 8 };
    let lay = if h.steel { "tube" } else { "hose" };
    for j in 0..h.count {
        let off = (j as f32 - (h.count as f32 - 1.0) * 0.5) * pitch;
        let mut line: Vec<Vec3> = (0..np).map(|i| rp.path[i] + rp.side[i] * off).collect();
        let (a, b) = (line[0], line[np - 1]);
        for (end, p, t) in [(0, a, t0), (1, b, -t1)] {
            if h.ends == HoseEnds::Plain && !loops[end] {
                continue;
            }
            line[if end == 0 { 0 } else { np - 1 }] = p + t * 1.3 * d;
            o.add(
                "metal",
                place(light_fitting(d), Quat::from_rotation_arc(Vec3::Z, t), p),
            );
        }
        // The clamped run, and the hose of each loop from a ferrule on it.
        let sweep = |pts: &[Vec3]| g::sweep_r(pts, &vec![d * 0.5; pts.len()], segs);
        o.add(lay, sweep(&line[ia..=ib]));
        for (on, pts, at, t) in [
            (loops[0], &line[..=ia], ia, -dir(ia, ia + 1)),
            (loops[1], &line[ib..], ib, dir(ib.saturating_sub(1), ib)),
        ] {
            if !on || pts.len() < 2 {
                continue;
            }
            o.add("hose", sweep(pts));
            if h.steel {
                let ferrule = g::lathe(
                    &[
                        (0.0, -0.9 * d),
                        (0.62 * d, -0.9 * d),
                        (0.68 * d, -0.8 * d),
                        (0.68 * d, 0.8 * d),
                        (0.62 * d, 0.9 * d),
                        (0.0, 0.9 * d),
                    ],
                    segs,
                );
                o.add(
                    "metal",
                    place(ferrule, Quat::from_rotation_arc(Vec3::Z, t), line[at]),
                );
            }
        }
    }
    // Clamp blocks: a saddle seated on the surface, a cap, two bolts.
    let across = 2.0 * half_w + 3.6 * d;
    let clamp = |o: &mut Out, s: f32| {
        let (p, q) = rp.frame_at(s);
        let lenx = 2.2 * d;
        let saddle = g::brick(Vec3::new(lenx, across, h0 + 0.004), 0.12 * d);
        o.add(
            "clamp",
            place(saddle, q, p + q * Vec3::new(0.0, 0.0, -(h0 + 0.004) * 0.5)),
        );
        let cap = g::brick(Vec3::new(lenx * 0.86, across * 0.97, 0.72 * d), 0.12 * d);
        o.add(
            "clamp",
            place(cap, q, p + q * Vec3::new(0.0, 0.0, 0.36 * d - 0.002)),
        );
        for e in [-1.0f32, 1.0] {
            for (_, m) in g::fastener(0.42 * d, BoltStyle::Hex, false) {
                o.add(
                    "metal",
                    place(
                        m,
                        q,
                        p + q * Vec3::new(0.0, e * (half_w + 1.05 * d), 0.72 * d - 0.002),
                    ),
                );
            }
        }
    };
    let run = sb - sa;
    let inset = |looped: bool| if looped { 2.0 * d } else { 4.2 * d }.min(run * 0.25);
    let (e0, e1) = (inset(loops[0]), inset(loops[1]));
    let span = run - e0 - e1;
    let m = ((span / h.clamp_spacing as f32).ceil() as usize).max(1);
    for i in 0..=m {
        clamp(o, sa + e0 + span * i as f32 / m as f32);
    }
    // Bulkhead blocks the fittings screw into: on the surface, or at the
    // end of a loop on a strap that reaches back along the hoses.
    for (end, s, sign) in [(0, 0.0, -1.0f32), (1, total, 1.0)] {
        if h.ends != HoseEnds::Block && !loops[end] {
            continue;
        }
        let (p, q) = rp.frame_at(s);
        let lenx = 2.4 * d;
        let hz = h0 + 0.9 * d + 0.004;
        let block = g::brick(Vec3::new(lenx, across * 0.9, hz), 0.15 * d);
        o.add(
            "clamp",
            place(
                block,
                q,
                p + q * Vec3::new(sign * (lenx * 0.5 - 0.003), 0.0, 0.9 * d - hz * 0.5),
            ),
        );
        let strap = [&h.start_loop, &h.end_loop][end]
            .as_ref()
            .map_or(0.0, |l| l.strap as f32);
        if strap > 1e-4 {
            let th = 0.25 * d + 0.004;
            let len = strap + lenx - 0.003;
            let plate = g::brick(Vec3::new(len, across * 0.9, th), 0.2 * th);
            o.add(
                "clamp",
                place(
                    plate,
                    q,
                    p + q * Vec3::new(
                        sign * (lenx - 0.003 - strap) * 0.5,
                        0.0,
                        -h0 - 0.004 + th * 0.5,
                    ),
                ),
            );
        }
    }
    Ok(())
}

/// The anchors of an excavator-front piece (points other parts connect to,
/// in the piece's frame), or `None` for other details.
pub fn anchors(d: &g::Detail) -> Option<Vec<(&'static str, [f64; 3])>> {
    Some(match d {
        g::Detail::Boom(p) => p.anchors(),
        g::Detail::Stick(p) => p.anchors(),
        g::Detail::Bucket(p) => p.anchors(),
        g::Detail::BucketLink(p) => p.anchors(),
        g::Detail::SwingBracket(p) => p.anchors(),
        g::Detail::DozerBlade(p) => p.anchors(),
        g::Detail::HoseRun(p) => p.anchors(),
        _ => return None,
    })
}

/// A hydraulic cylinder's barrel in its frame (X along it from the base
/// pin, pins along Y): the base eye across the pin, the base cap with its
/// weld step, the tube and the head, turned as one piece; and the base pin.
/// `trunnion`: held by pins on its sides this far from its closed end (the
/// origin then lies there) instead of by an eye at the end.
pub(crate) fn cylinder_barrel(r: f32, len: f32, trunnion: Option<f32>) -> (MeshData, MeshData) {
    let n = segs(r).clamp(24, 40);
    let c = 0.04 * r;
    let h0 = len - 1.1 * r;
    let mut body = place(
        g::lathe(
            &[
                (0.0, 0.6 * r),
                (1.08 * r - c, 0.6 * r),
                (1.08 * r, 0.6 * r + c),
                (1.08 * r, 1.34 * r),
                (r, 1.44 * r),
                (r, h0 - 0.08 * r),
                (1.12 * r, h0),
                (1.12 * r, h0 + 0.5 * r),
                (1.06 * r, h0 + 0.56 * r),
                (1.06 * r, len - c),
                (1.06 * r - c, len),
                (0.0, len),
            ],
            n,
        ),
        g::q_x(),
        Vec3::ZERO,
    );
    if let Some(back) = trunnion {
        // A collar round the barrel, a boss on each side, the pins.
        let ring = place(
            g::lathe(
                &[
                    (0.98 * r, -0.62 * r),
                    (1.12 * r - c, -0.62 * r),
                    (1.12 * r, -0.62 * r + c),
                    (1.12 * r, 0.62 * r - c),
                    (1.12 * r - c, 0.62 * r),
                    (0.98 * r, 0.62 * r),
                ],
                n,
            ),
            g::q_x(),
            Vec3::ZERO,
        );
        let mut body = g::at(body, Vec3::new(-back, 0.0, 0.0));
        merge(&mut body, ring);
        merge(&mut body, boss(Vec2::ZERO, 0.6 * r, 0.8 * r, 1.32 * r));
        merge(&mut body, boss(Vec2::ZERO, 0.6 * r, -1.32 * r, -0.8 * r));
        let mut pins = rod_y(Vec2::ZERO, 0.42 * r, 1.2 * r, 1.95 * r);
        merge(&mut pins, rod_y(Vec2::ZERO, 0.42 * r, -1.95 * r, -1.2 * r));
        return (body, pins);
    }
    merge(&mut body, boss(Vec2::ZERO, 1.05 * r, -0.85 * r, 0.85 * r));
    (body, rod_y(Vec2::ZERO, 0.42 * r, -1.62 * r, 1.62 * r))
}

/// A cylinder's rod end in its frame (X along the rod from the eye's pin):
/// the eye, its pin and the ground rod (radius `rr`, to x = `len`).
pub(crate) fn cylinder_rod(rr: f32, len: f32) -> (MeshData, MeshData, MeshData) {
    let shaft = g::lathe(
        &[
            (0.0, 1.2 * rr),
            (rr, 1.2 * rr),
            (rr, len - 0.1 * rr),
            (0.9 * rr, len),
            (0.0, len),
        ],
        segs(rr).clamp(20, 32),
    );
    (
        boss(Vec2::ZERO, 1.55 * rr, -1.3 * rr, 1.3 * rr),
        rod_y(Vec2::ZERO, 0.6 * rr, -1.6 * rr, 1.6 * rr),
        place(shaft, g::q_x(), Vec3::ZERO),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expand(json: &str) -> (g::Detail, Vec<(String, MeshData)>) {
        let d: g::Detail = serde_json::from_str(json).unwrap_or_else(|e| panic!("{json}: {e}"));
        let m = g::expand(&d).unwrap_or_else(|e| panic!("{json}: {e}"));
        (d, m)
    }

    fn triangles(m: &[(String, MeshData)]) -> usize {
        m.iter().map(|(_, m)| m.indices.len() / 3).sum()
    }

    /// (detail, triangle budget, how near an anchor there must be material).
    const PIECES: &[(&str, usize, f32)] = &[
        (r#"{"kind":"boom"}"#, 21_000, 0.08),
        (r#"{"kind":"boom","length":1.6,"rise":0.3}"#, 19_000, 0.06),
        (
            r#"{"kind":"boom","length":9.0,"rise":1.7,"style":"twin","side_plates":"proud"}"#,
            36_000,
            0.5,
        ),
        (r#"{"kind":"boom","hoses":false}"#, 14_000, 0.08),
        (r#"{"kind":"stick"}"#, 12_000, 0.06),
        (r#"{"kind":"stick","hoses":false}"#, 10_000, 0.06),
        (
            r#"{"kind":"stick","length":4.2,"side_plates":"proud"}"#,
            16_000,
            0.2,
        ),
        (r#"{"kind":"bucket"}"#, 14_000, 0.08),
        (
            r#"{"kind":"bucket","width":2.4,"tip_radius":2.3,"teeth":6,"tooth_style":"tiger"}"#,
            19_000,
            0.3,
        ),
        (
            r#"{"kind":"bucket","teeth":0,"side_cutters":false,"wear_strips":0}"#,
            19_000,
            0.08,
        ),
        (r#"{"kind":"bucket_link"}"#, 8_500, 0.05),
        (
            r#"{"kind":"bucket_link","part":"side_links"}"#,
            11_000,
            0.03,
        ),
        (
            r#"{"kind":"bucket_link","part":"side_links","length":1.2}"#,
            11_000,
            0.1,
        ),
        (r#"{"kind":"swing_bracket"}"#, 13_000, 0.06),
        (r#"{"kind":"dozer_blade"}"#, 12_000, 0.07),
        (
            r#"{"kind":"dozer_blade","width":2.4,"height":0.5,"reach":1.0,"drop":0.3,"arm_spacing":0.9,"edge_segments":3}"#,
            12_000,
            0.1,
        ),
        (
            r#"{"kind":"hose_run","points":[[0,0,0],[1.0,0,0],[2.0,0.2,0]]}"#,
            5_000,
            0.02,
        ),
    ];

    #[test]
    fn pieces_have_material_at_every_anchor_and_stay_in_budget() {
        for (json, budget, near) in PIECES {
            let (d, m) = expand(json);
            let t = triangles(&m);
            assert!(
                t > 100 && t <= *budget,
                "{json}: {t} triangles (budget {budget})"
            );
            for (role, mesh) in &m {
                assert!(d.roles().contains(&role.as_str()), "{json}: role {role}");
                assert_eq!(mesh.positions.len(), mesh.normals.len(), "{json}");
                assert!(
                    mesh.positions.iter().flatten().all(|v| v.is_finite()),
                    "{json}: {role} has a bad vertex"
                );
            }
            let anchors = anchors(&d).expect("an arm piece");
            assert!(anchors.len() >= 2, "{json}");
            for (name, p) in anchors {
                if name.starts_with("hose_") || name.starts_with("loop_") {
                    continue;
                }
                // Material on the pin's axis through the anchor.
                let p = g::v3(p);
                let axis = if name.starts_with("swing_pin") {
                    Vec3::Z
                } else {
                    Vec3::Y
                };
                let best = m
                    .iter()
                    .flat_map(|(_, mesh)| mesh.positions.iter())
                    .map(|q| {
                        let d = Vec3::from(*q) - p;
                        (d - axis * d.dot(axis)).length()
                    })
                    .fold(f32::MAX, f32::min);
                assert!(
                    best <= *near,
                    "{json}: nothing at anchor {name} ({best} m away)"
                );
            }
        }
    }

    #[test]
    fn hose_anchors_carry_a_hose_run() {
        for (json, normal) in [
            (r#"{"kind":"boom"}"#, [0.0, 1.0, 0.0]),
            (
                r#"{"kind":"boom","length":7.0,"rise":1.4,"style":"twin"}"#,
                [0.0, 1.0, 0.0],
            ),
            (r#"{"kind":"stick"}"#, [0.0, 0.0, 1.0]),
        ] {
            let (d, m) = expand(json);
            let pts: Vec<[f64; 3]> = anchors(&d)
                .unwrap()
                .into_iter()
                .filter(|(n, _)| n.starts_with("hose_"))
                .map(|(_, p)| p)
                .collect();
            assert!(pts.len() >= 2, "{json}");
            let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            for q in m.iter().flat_map(|(_, mesh)| mesh.positions.iter()) {
                lo = lo.min(Vec3::from(*q));
                hi = hi.max(Vec3::from(*q));
            }
            for p in &pts {
                let p = g::v3(*p);
                assert!(
                    p.cmpge(lo - 0.02).all() && p.cmple(hi + 0.02).all(),
                    "{json}: hose point {p} is off the piece"
                );
            }
            let run = HoseRun {
                points: pts,
                normal,
                ..Default::default()
            };
            run.check().unwrap();
            let mut o = Out::default();
            hose_run(&run, &mut o).unwrap_or_else(|e| panic!("{json}: {e}"));
        }
    }

    #[test]
    fn every_pin_has_keepers_and_teeth_follow_their_settings() {
        for json in [
            r#"{"kind":"boom"}"#,
            r#"{"kind":"stick"}"#,
            r#"{"kind":"bucket"}"#,
            r#"{"kind":"bucket_link","part":"side_links"}"#,
            r#"{"kind":"swing_bracket"}"#,
            r#"{"kind":"dozer_blade"}"#,
        ] {
            let (_, m) = expand(json);
            assert!(m.iter().any(|(r, _)| r == "keeper"), "{json}");
        }
        let teeth = |json: &str| -> (usize, f32) {
            let (_, m) = expand(json);
            let t: Vec<&MeshData> = m
                .iter()
                .filter(|(r, _)| r == "teeth")
                .map(|(_, m)| m)
                .collect();
            let reach = t
                .iter()
                .flat_map(|m| m.positions.iter())
                .map(|p| Vec3::from(*p).length())
                .fold(0.0, f32::max);
            (t.iter().map(|m| m.indices.len() / 3).sum(), reach)
        };
        let (four, r4) = teeth(r#"{"kind":"bucket"}"#);
        let (six, _) = teeth(r#"{"kind":"bucket","teeth":6,"width":0.7}"#);
        let (_, long) = teeth(r#"{"kind":"bucket","tooth_length":0.3}"#);
        assert_eq!(four * 6, six * 4);
        assert!(long > r4 + 0.03, "{long} {r4}");
        assert_eq!(teeth(r#"{"kind":"bucket","teeth":0}"#).0, 0);
    }

    /// The tightest radius along a polyline (circle through each three
    /// neighbouring points).
    fn tightest(path: &[Vec3]) -> f32 {
        path.windows(3)
            .map(|w| {
                let (a, b, c) = (w[1] - w[0], w[2] - w[1], w[2] - w[0]);
                let area = a.cross(b).length();
                if area < 1e-9 {
                    f32::MAX
                } else {
                    a.length() * b.length() * c.length() / (2.0 * area)
                }
            })
            .fold(f32::MAX, f32::min)
    }

    #[test]
    fn hose_loops_bend_gently_and_end_on_the_piece() {
        for json in [
            r#"{"kind":"boom","hoses":true}"#,
            r#"{"kind":"boom","hoses":true,"length":7.0,"rise":1.4,"style":"twin","hose_count":6}"#,
            r#"{"kind":"boom","hoses":true,"length":1.4,"rise":0.2,"side_plates":"proud"}"#,
            r#"{"kind":"stick","hoses":true}"#,
            r#"{"kind":"stick","hoses":true,"length":3.6,"hose_count":3}"#,
        ] {
            let (d, m) = expand(json);
            let run = match &d {
                g::Detail::Boom(b) => b.hose_run(),
                g::Detail::Stick(s) => s.hose_run(),
                _ => unreachable!(),
            };
            let (dia, _, half_w, _) = run.sizes();
            let p = run.path().unwrap();
            let r = tightest(&p.path);
            assert!(r >= 0.99 * (6.0 * dia + half_w), "{json}: bends to {r} m");
            assert!(m.iter().any(|(r, _)| r == "hose"), "{json}");
            // The hoses on to the swivels bend gently too.
            let swivels = match &d {
                g::Detail::Boom(b) => b.swivels(),
                g::Detail::Stick(s) => vec![s.swivel()],
                _ => unreachable!(),
            };
            for sw in swivels {
                let r = tightest(&sw.line(0.0).0);
                assert!(r >= 6.0 * dia, "{json}: a swivel hose bends to {r} m");
            }
            // Each loop's or swivel's block is there; a loop's strap
            // reaches the body.
            for (name, at) in anchors(&d).unwrap() {
                if !name.starts_with("loop_") && !name.starts_with("swivel") {
                    continue;
                }
                let at = g::v3(at);
                let body = |q: &[f32; 3]| Vec3::from(*q).distance(at);
                let near = |role: &str| {
                    m.iter()
                        .filter(|(r, _)| r == role)
                        .flat_map(|(_, mesh)| mesh.positions.iter())
                        .map(body)
                        .fold(f32::MAX, f32::min)
                };
                assert!(
                    near("clamp") < half_w + 3.0 * dia,
                    "{json}: no block at {name}"
                );
                if name.starts_with("swivel") {
                    continue;
                }
                let strap = run
                    .start_loop
                    .iter()
                    .chain(&run.end_loop)
                    .map(|l| l.strap as f32)
                    .fold(0.0, f32::max);
                assert!(
                    near("body") < strap + 4.0 * dia,
                    "{json}: {name} hangs {} m from the body",
                    near("body")
                );
            }
        }
        // Without `hoses` nothing is drawn, and the anchors stay.
        let (d, m) = expand(r#"{"kind":"boom","hoses":false}"#);
        assert!(!m.iter().any(|(r, _)| r == "hose"));
        assert!(anchors(&d).unwrap().iter().any(|(n, _)| *n == "swivel_tip"));
    }

    #[test]
    fn hose_run_loops_are_checked() {
        let ok = r#"{"kind":"hose_run","points":[[0,0,0],[1.0,0,0]],"count":2,"steel":true,"end_loop":{"length":0.2,"droop":0.2,"toward":[0,1,0],"strap":0.1}}"#;
        let (d, m) = expand(ok);
        for role in ["tube", "hose", "clamp", "metal"] {
            assert!(m.iter().any(|(r, _)| r == role), "{role}");
        }
        let a = anchors(&d).unwrap();
        let end = a.iter().find(|(n, _)| *n == "end_block").unwrap().1;
        assert!(
            (end[0] - 1.2).abs() < 1e-4 && (end[1] - 0.2).abs() < 1e-4,
            "{end:?}"
        );
        // The example in the DOC is a real one.
        expand(&DOC[DOC.rfind(r#"{"kind":"hose_run""#).unwrap()..]);
        // Lifting off the surface works too (the bundle stays side by side).
        expand(
            r#"{"kind":"hose_run","points":[[0,0,0],[1.0,0,0]],"start_loop":{"length":0.25,"droop":0.25,"toward":[0,0,1]}}"#,
        );
        for (bad, word) in [
            (
                r#"{"kind":"hose_run","points":[[0,0,0],[1.0,0,0]],"end_loop":{"length":0.08,"droop":0.08,"toward":[0,1,0]}}"#,
                "end_loop",
            ),
            (
                r#"{"kind":"hose_run","points":[[0,0,0],[1.0,0,0]],"start_loop":{"toward":[1,0,0]}}"#,
                "toward",
            ),
        ] {
            let d: g::Detail = serde_json::from_str(bad).unwrap();
            let e = g::expand(&d).unwrap_err();
            assert!(e.contains(word), "{bad}: {e}");
        }
    }

    #[test]
    fn hose_run_refuses_tight_bends() {
        let d: g::Detail =
            serde_json::from_str(r#"{"kind":"hose_run","points":[[0,0,0],[0.3,0,0],[0.3,0.3,0]]}"#)
                .unwrap();
        assert!(g::expand(&d).is_ok());
        let d: g::Detail =
            serde_json::from_str(r#"{"kind":"hose_run","points":[[0,0,0],[0.1,0,0],[0.1,0.1,0]]}"#)
                .unwrap();
        let e = g::expand(&d).unwrap_err();
        assert!(e.contains("6x"), "{e}");
    }

    #[test]
    fn bad_sizes_are_refused_with_the_setting_named() {
        for (json, word) in [
            (r#"{"kind":"boom","length":0.2}"#, "length"),
            (r#"{"kind":"stick","depth":5.0}"#, "depth"),
            (r#"{"kind":"bucket","teeth":40}"#, "teeth"),
            (r#"{"kind":"dozer_blade","width":0.1}"#, "width"),
            (r#"{"kind":"hose_run","points":[[0,0,0]]}"#, "points"),
        ] {
            let d: g::Detail = serde_json::from_str(json).unwrap();
            let e = d.check().unwrap_err();
            assert!(e.contains(word), "{json}: {e}");
        }
    }

    #[test]
    fn doc_names_every_kind() {
        for kind in [
            "boom",
            "stick",
            "bucket",
            "bucket_link",
            "swing_bracket",
            "dozer_blade",
            "hose_run",
        ] {
            assert!(DOC.contains(&format!("- {kind}:")), "{kind}");
        }
    }
}
