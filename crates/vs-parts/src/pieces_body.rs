//! Bodywork and operator-station pieces: large ready-made parts with many
//! settings (an excavator house, a counterweight, a canopy, a cab shell, an
//! operator station, a hood, a fender, a dump body and its tailgate).
//!
//! Every piece is pure mesh, made of closed solids seated a few mm into
//! each other, and carries anchors: the points other parts connect to, in
//! the piece's own frame.
//!
//! The pressed and cast covers are all one construction ([`Slab`]): a plan
//! outline with exact normals, walls that may carry recessed pockets, a
//! shoulder radius that runs tangent into a crowned top.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};
use vs_scene::MeshData;

use crate::generators::{self as gen, Detail};
use crate::smooth::{self, merge, place, Soft};

/// Reference of the pieces in this module, for Claude (served on request).
pub const DOC: &str = r#"BODY PIECES: large ready-made details, used like any detail ({"kind": K, ...settings, "position", "rotation_deg", "materials": {role: material}}). Metres; defaults in (). Frame: x forward, y left, z up. Each has anchors (points to mount other parts on, in the piece's frame; ask for them by kind).
- house_shell: excavator upper body, origin = slew centre on the bearing face (z=0 sits on the undercarriage's turntable). Covers: counterweight band round the tail, engine cover above it, a side tower beside the operator, a seat base, a floor sill with a tread plate. width (1.5), front (0.66 slew centre to front face), rear (0.77 tail swing radius), tail_round (1 = round in plan as a zero-tail mini, 0 = square as a large machine), corner (0.06 front corners), height (0.8 engine cover top), counterweight_height (0.36; 0 = no band, use a separate counterweight), engine_front (-0.36 x of the engine cover's front edge), tower_width (0.4), tower_height (0.72), tower_split (none; x of a second split in the tower), seat_base_front (0.12), seat_base_height (0.52), floor_height (0.27), boom_slot (0; a trough between tower and operator bay for a large machine's boom foot), operator_side left|right, crown (0.012), shoulder (0.045 top edge radius), gap (0.008 between covers), floor_pattern studs|ribs|plain, swing_mount (true: two hinge plates for a boom swing bracket at the front), swing_pin_x (front+0.06), boom_y (0), skirt_radius (0.42), skirt_height (0.05), frame_height (0.055 dark underframe showing between the skirt and the covers; 0 = none), band_gap (0.02 shadow gap between counterweight band and engine cover), band_step (0.02 the engine cover stands in from the band), rear_lamps (2 lamp clusters set in the counterweight's tail; 0 = none), entry_step (true: a studded step out of the underframe below the entry sill), swing_cylinder (false; true on a mini: a pocket low at the front right for the boom swing cylinder, with its base pin at swing_cylinder_base; the ear is swing_bracket's swing_lug), grilles (default set, with louvred doors on the tail, tower and the operator's side; else [{"on": tail|tower|sill|seat_front|seat_side, "along": 0.5, "up": 0.5, "size": [w,h], "slats": 6, "door": true, "latch": true}]). Roles paint, counterweight, grille, dark, floor (tread plates: dark painted or bare steel), gap, trim, metal (underframe, slew skirt, hinge plates: dark), lens (rear lamps: red). It draws its own filler cap at `filler`, grilles, door seams and rear lamps: add no filler_cap there (the exhaust, beacon and rails are yours to add at their anchors). Anchors: slew_centre, operator_floor, seat_mount, canopy_foot_fl/fr/rl/rr, canopy_centre, swing_pin_bottom/top, swing_cylinder_base (with swing_cylinder), exhaust, filler, tower_top, entry_step.
- counterweight: separate cast counterweight, origin = centre of its front (mounting) face at the bottom, tail toward -X. width (2.7), depth (0.75), height (1.0), tail_round (0.5), radius (0.09 edge), crown (0.02), draft (0.02), lifting_eyes (2), recess (true: pockets with tie-down bars). Roles counterweight, metal, dark. Anchors: mount_top_l/r, mount_bottom_l/r, lift_eye_0.., tail.
- canopy: ROPS/TOPS frame of bent tube with a moulded roof, origin = on the floor midway between the front feet line and rear feet line. style four_post|two_post, width (0.96 between post centres), rear_width (same), depth (1.05 front feet to rear feet), height (1.62 floor to roof top), rear_rise (0; rear feet higher than the front by this), post_diameter (0.06), post_lean_deg (6 front posts lean back), roof_overhang (0.07), roof_thickness (0.06), roof_crown (0.015), guard_bar (false: bar across the front posts), foot_bolts (4), lights (2 twin-LED work lights under the roof's front edge beside the posts; 0 = none), mirrors (2 on stalks from the front posts; 1 = left only, 0 = none), mirror_reach (0.3 stalk length, outward and forward), mirror_size [w,h] ([0.11,0.17]), grab_handle left|right|both|none (left: on the outside of that front post). It draws its own lights, mirrors and handle: add work_light / mirror details only for extra ones (light_l/r, mirror_l/r, rear_light stay free for them). Roles tube, roof, foot (feet, light and mirror housings), bolt, lens, glass. Anchors: foot_fl/fr/rl/rr, roof_centre, light_l/r, mirror_l/r, rear_light.
- cab_shell: closed pressed-steel cab, open inside, origin = floor centre at the bottom. width (1.0), depth (1.5), height (1.65), front_rake_deg (8), pillar (0.07), corner (0.07 pillar radius), door_side left|right, both_doors (false; true: a door each side), hinges rear|front (rear: an excavator's door, handle at the front edge; front: a road vehicle's), lower_front_pane (true), door_half_pane (true), rear_window (true), roof_crown (0.03), roof_overhang (0.03), sill (0.75 waist: lower edge of the main windows), handle_height (0.9). The door is a panel in its own gap with two hinges and a latch. door_length (0 = 0.56 x depth, at most 0.85; a long door, e.g. depth - 0.45, has one big window and drops the small one behind it), lining (false; true: trim panels inside on walls, pillars, roof and door cards, 11 mm thick; map role lining to a dark plastic or fabric. Without it the inside is bare paint, so set it on any cab one can look into), full_glass (false; true: one windscreen almost to the floor and a full-length pane in each door: right for any present-day loader, hauler or dozer, with pillar 0.045 and corner 0.06), roof_thickness (0.07; 0.13 for a moulded cap), wipers (false; true: front and rear). The defaults are an excavator's; for a truck: both_doors true, hinges front, lower_front_pane false, door_half_pane false, lining true and a long door, with your own grille and lamps on the nose. Roles paint (the roof), frame (posts and walls) and door (both follow paint when left out; on most real cabs the frame is black or dark grey), glass, seal, trim, floor, lining. Anchors: seat_mount, door_handle, wiper_pivot, mirror_l/r, roof_light_l/r, roof_centre, beacon.
- operator_station: seat on a pedestal, a console pod each side (dark deck, role frame, over a deep body, role console) with a joystick in a boot, armrests on the seat back, travel levers and pedals, blade lever, throttle, display on an arm from the console, red safety lever, pilot hoses from the console noses down to the floor, floor mat. Origin = on the seat mount surface under the seat, facing +X; the floor is floor_drop below and must reach 0.15 past the console noses (x = console_length - 0.14). seat_width (0.48), seat_height (0.22 cushion top above the mount), back_height (0.55), headrest (true), armrests (true), console_length (0.55), console_width (0.16), safety_lever left|right|both|none (left: on that console's outer side), floor_drop (0.25), lever_reach (0.52 x of the travel levers), travel_levers (2; 0 = none, and the pedals go with them: a wheeled machine or dozer adds its own `pedal` details), lever_height (0.52), pedals (true), blade_lever (true), throttle (true), display (true), display_side left|right, hoses (true), mat [length,width] ([0.5,0.6]; 0 = none), suspension (true: boot under the seat), plinth (false; true: the box under the seat down to the floor. SET IT unless the seat stands on something of the machine's own at that height, like an excavator's house: without either, the whole station floats), belt (true: a lap belt across the cushion). Roles cushion, frame, console, grip, boot, lever, rubber, metal, screen, mat, safety (red), belt (dark grey webbing; else like the cushion), buckle (else like the frame). Anchors: seat_reference, eye, joystick_l, joystick_r, travel_l, travel_r, blade, throttle, display, safety_lever.
- hood: engine hood, origin = centre of the rear (cab-side) face at the bottom, nose toward +X. length (1.4), width (1.1), height (0.75), front_width (0.85 of width), drop (0.08 the top falls to the front), crown (0.03), shoulder (0.09), corner (0.12 nose corners in plan), grille [w,h] ([0.55,0.4]), slats (7), slats_along horizontal|vertical, lamps none|round|square, lamp_size (0.13), side_louvres (5; 0 = none), split (0.5; 0 = none: a panel gap across). Roles paint, grille, dark, lens, trim, gap. Anchors: grille_centre, lamp_l/r, top_rear, exhaust, hinge_l/r.
- fender: round-topped wheel guard, origin = wheel centre, wheel axis Y, front end +X, rolled edge on +Y, stays run out 0.1 past the -Y edge to the frame; side left|right (right: mirrored for the machine's right side, the flap still behind; don't turn it 180, which puts the flap in front). radius (0.62 inside), width (0.4), arc_deg (150), flat_top (0), tilt_deg (0 the arc's middle leans forward by this), thickness (0.006), lip (0.03 rolled edge), stays (2), flap (false). Roles paint, stay, rubber. Anchors: stay_0.., top, front_end, rear_end.
- dump_body: tipper body, origin = underside of its sills at the front centre, body runs toward -X (cab guard toward +X). length (4.2), width (2.3), height (0.9), floor_rake_deg (0 floor rising to the rear), ribs (6 per side), rib_style box|flat|none, top_rail (0.09), cab_guard (0.5 length over the cab; 0 = none), headboard_extra (0.25 above the sides), mid_rail (true), hinge_x (length-0.5), hoist_x (1.4 from the front), sill (0.14 depth of the sills under the floor; keep it within 0.12 to 0.15 or the hoist lug meets the cross-sills). The body rests on the frame: put rest rails or pads right under its sills or everything on it counts as floating. Outer surfaces, for what you mount on it: side sheets' outside at y = ±width/2, posts out to width/2 + 0.075 and the top rail to + 0.07; floor top at z = sill + 0.012 (at the front, before any rake), side top at sill + 0.012 + height; inside width = width - 0.024. Keep tyres, fenders and lamps clear of the posts, not of the sheet. The hoist is a cylinder of the machine from the frame to hoist_lug (this also stands for a scissor hoist, whose folding arms have no piece); draw a trailer's or truck's rod with its barrel on the frame or on the body as room allows. Roles paint, metal, inside (the load side of floor, sides and headboard: map it to a worn bare steel on a used body). Anchors: tip_pin_l/r, hoist_lug, tailgate_pivot_l/r, tailgate_latch_l/r, floor_centre.
- tailgate: for dump_body, its own part on a hinge about Y through the pivots; origin = midpoint of the top pivot line, hangs down -Z, outside face -X. width (2.3), height (0.9), ribs (2 uprights), rails (2). Outer surfaces: the frame's outside at x = -0.039, its inside sheet at x = 0.024, y = ±(width/2 - 0.008), from z = 0.04 down to -(height + 0.04); trunnions and latch pins run out to y = ±(width/2 + 0.092). Place its part at the middle of dump_body's tailgate_pivot_l/r and declare the four pins as contacts. Roles paint, metal, inside (its load side). Anchors: pivot_l/r, latch_l/r."#;

// ---------------------------------------------------------------------------
// Output and small helpers

#[derive(Default)]
pub(crate) struct Out(pub Vec<(String, MeshData)>);

impl Out {
    fn add(&mut self, role: &str, m: MeshData) {
        if m.indices.is_empty() {
            return;
        }
        match self.0.iter_mut().find(|(r, _)| r == role) {
            Some((_, acc)) => merge(acc, m),
            None => self.0.push((role.to_string(), m)),
        }
    }

    /// One of the small generators, placed, its roles renamed by `map`
    /// (roles not in the map keep their name).
    fn detail(&mut self, d: Detail, map: &[(&str, &str)], q: Quat, p: Vec3) {
        if let Ok(parts) = gen::expand(&d) {
            for (role, m) in parts {
                let role = map
                    .iter()
                    .find(|(a, _)| *a == role)
                    .map(|(_, b)| b.to_string())
                    .unwrap_or(role);
                self.add(&role, place(m, q, p));
            }
        }
    }

    /// Mirror everything in the X-Z plane (y -> -y).
    fn mirror_y(&mut self) {
        for (_, m) in &mut self.0 {
            mirror_y(m);
        }
    }
}

fn mirror_y(m: &mut MeshData) {
    for p in &mut m.positions {
        p[1] = -p[1];
    }
    for n in &mut m.normals {
        n[1] = -n[1];
    }
    for t in m.indices.chunks_exact_mut(3) {
        t.swap(1, 2);
    }
}

fn mirrored(mut m: MeshData) -> MeshData {
    mirror_y(&mut m);
    m
}

/// Anchors as plain numbers (rounded to 0.01 mm).
fn named(a: Vec<(&'static str, Vec3)>) -> Vec<(&'static str, [f64; 3])> {
    a.into_iter()
        .map(|(n, p)| (n, p.to_array().map(|v| (v as f64 * 1e5).round() / 1e5)))
        .collect()
}

/// A chamfered box shaded smooth: a cheap soft bar (ribs, pleats).
fn soft_bar(size: Vec3, b: f32) -> MeshData {
    let mut m = gen::brick(size, b);
    smooth::smooth_normals(&mut m);
    m
}

fn within(what: &str, v: f64, lo: f64, hi: f64) -> Result<(), String> {
    if v.is_finite() && v >= lo - 1e-9 && v <= hi + 1e-9 {
        Ok(())
    } else {
        Err(format!("{what} must be {lo:.3} to {hi:.3} (got {v})"))
    }
}

fn count(what: &str, v: usize, lo: usize, hi: usize) -> Result<(), String> {
    if (lo..=hi).contains(&v) {
        Ok(())
    } else {
        Err(format!("{what} must be {lo} to {hi} (got {v})"))
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    #[default]
    Left,
    Right,
}

/// Collects triangles; drops the degenerate ones.
#[derive(Default)]
struct Mb(MeshData);

impl Mb {
    fn tri(&mut self, p: [Vec3; 3], n: [Vec3; 3]) {
        if (p[1] - p[0]).cross(p[2] - p[0]).length_squared() < 1e-16 {
            return;
        }
        let base = self.0.positions.len() as u32;
        for k in 0..3 {
            self.0.positions.push(p[k].to_array());
            self.0.normals.push(n[k].normalize_or(Vec3::Z).to_array());
        }
        self.0.indices.extend([base, base + 1, base + 2]);
    }

    /// A quad (counter-clockwise from outside); flat-shaded without normals.
    fn quad(&mut self, p: [Vec3; 4], n: Option<[Vec3; 4]>) {
        let n = n.unwrap_or_else(|| {
            let f = (p[2] - p[0]).cross(p[3] - p[1]).normalize_or(Vec3::Z);
            [f; 4]
        });
        self.tri([p[0], p[1], p[2]], [n[0], n[1], n[2]]);
        self.tri([p[0], p[2], p[3]], [n[0], n[2], n[3]]);
    }
}

/// Steps for an arc of radius `r` through `ang` so no facet shows.
fn arc_steps(r: f32, ang: f32) -> usize {
    let st = 2.0 * (1.0 - (0.0003 / r.max(1e-4)).min(0.5)).acos();
    ((ang.abs() / st).ceil() as usize).clamp(2, 64)
}

// ---------------------------------------------------------------------------
// Plan outlines with exact normals

#[derive(Debug, Clone, Copy)]
struct Col {
    p: Vec2,
    n: Vec2,
    /// A corner left by a cut, still to be rounded.
    sharp: bool,
}

fn dedupe(c: Vec<Col>) -> Vec<Col> {
    let mut out: Vec<Col> = Vec::with_capacity(c.len());
    for v in c {
        if out.last().is_none_or(|l| l.p.distance(v.p) > 2e-5) {
            out.push(v);
        }
    }
    while out.len() > 1 && out[0].p.distance(out[out.len() - 1].p) <= 2e-5 {
        out.pop();
    }
    out
}

/// A rectangle with its own radius at each corner, counter-clockwise:
/// corners (x1,y0), (x1,y1), (x0,y1), (x0,y0).
fn rrect4(x0: f32, x1: f32, y0: f32, y1: f32, r: [f32; 4]) -> Vec<Col> {
    let lim = 0.5 * (x1 - x0).min(y1 - y0);
    let mut out = Vec::new();
    let corners = [
        (x1, y0, -1.0f32, 1.0f32, -FRAC_PI_2),
        (x1, y1, -1.0, -1.0, 0.0),
        (x0, y1, 1.0, -1.0, FRAC_PI_2),
        (x0, y0, 1.0, 1.0, PI),
    ];
    for (k, (cx, cy, sx, sy, a0)) in corners.into_iter().enumerate() {
        let rr = r[k].clamp(1e-4, lim);
        let c = Vec2::new(cx + sx * rr, cy + sy * rr);
        let steps = arc_steps(rr, FRAC_PI_2);
        for i in 0..=steps {
            let n = Vec2::from_angle(a0 + FRAC_PI_2 * i as f32 / steps as f32);
            out.push(Col {
                p: c + n * rr,
                n,
                sharp: false,
            });
        }
    }
    dedupe(out)
}

fn rrect(x0: f32, x1: f32, y0: f32, y1: f32, r: f32) -> Vec<Col> {
    rrect4(x0, x1, y0, y1, [r; 4])
}

/// Keep the part of a convex outline with `nrm . p <= d`.
fn clip(c: &[Col], nrm: Vec2, d: f32) -> Vec<Col> {
    let n = c.len();
    let mut out = Vec::new();
    for i in 0..n {
        let (a, b) = (c[i], c[(i + 1) % n]);
        let (da, db) = (nrm.dot(a.p) - d, nrm.dot(b.p) - d);
        if da <= 0.0 {
            out.push(a);
        }
        if (da < 0.0 && db > 0.0) || (da > 0.0 && db < 0.0) {
            let t = da / (da - db);
            out.push(Col {
                p: a.p.lerp(b.p, t),
                n: nrm,
                sharp: true,
            });
        }
    }
    dedupe(out)
}

/// Clip to a box (each bound optional).
fn clip_box(c: &[Col], x: (Option<f32>, Option<f32>), y: (Option<f32>, Option<f32>)) -> Vec<Col> {
    let mut c = c.to_vec();
    if let Some(v) = x.0 {
        c = clip(&c, Vec2::NEG_X, -v);
    }
    if let Some(v) = x.1 {
        c = clip(&c, Vec2::X, v);
    }
    if let Some(v) = y.0 {
        c = clip(&c, Vec2::NEG_Y, -v);
    }
    if let Some(v) = y.1 {
        c = clip(&c, Vec2::Y, v);
    }
    c
}

/// Round the corners left by cuts with radius `r`.
fn round_cuts(c: &[Col], r: f32) -> Vec<Col> {
    let mut c = c.to_vec();
    // Clear the short pieces next to each cut corner so the arc fits.
    loop {
        let n = c.len();
        let mut drop = None;
        for i in 0..n {
            if !c[i].sharp {
                continue;
            }
            for j in [(i + n - 1) % n, (i + 1) % n] {
                if !c[j].sharp && c[j].p.distance(c[i].p) < 1.6 * r && n > 4 {
                    drop = Some(j);
                }
            }
        }
        match drop {
            Some(j) => {
                c.remove(j);
            }
            None => break,
        }
    }
    let n = c.len();
    let mut out = Vec::new();
    for i in 0..n {
        let v = c[i];
        if !v.sharp {
            out.push(v);
            continue;
        }
        let (a, b) = (c[(i + n - 1) % n].p, c[(i + 1) % n].p);
        let (u, w) = ((a - v.p).normalize_or_zero(), (b - v.p).normalize_or_zero());
        let th = u.dot(w).clamp(-1.0, 1.0).acos();
        if !(0.05..=PI - 0.05).contains(&th) {
            out.push(Col { sharp: false, ..v });
            continue;
        }
        let t = (r / (th * 0.5).tan())
            .min(0.48 * v.p.distance(a))
            .min(0.48 * v.p.distance(b));
        let rr = t * (th * 0.5).tan();
        let centre = v.p + (u + w).normalize() * (rr / (th * 0.5).sin());
        let (a1, a2) = (v.p + u * t - centre, v.p + w * t - centre);
        let ang = a1.perp_dot(a2).atan2(a1.dot(a2));
        let steps = arc_steps(rr, ang).max(3);
        for k in 0..=steps {
            let d = Vec2::from_angle(ang * k as f32 / steps as f32).rotate(a1);
            let nn = d.normalize_or(v.n) * ang.signum();
            out.push(Col {
                p: centre + d,
                n: nn,
                sharp: false,
            });
        }
    }
    dedupe(out)
}

fn poly(c: &[Col]) -> Vec<Vec2> {
    c.iter().map(|v| v.p).collect()
}

fn centroid(c: &[Col]) -> Vec2 {
    let n = c.len();
    let (mut a, mut s) = (0.0, Vec2::ZERO);
    for i in 0..n {
        let (p, q) = (c[i].p, c[(i + 1) % n].p);
        let w = p.perp_dot(q);
        a += w;
        s += (p + q) * w;
    }
    if a.abs() < 1e-9 {
        c.iter().fold(Vec2::ZERO, |x, v| x + v.p) / n.max(1) as f32
    } else {
        s / (3.0 * a)
    }
}

/// How far inside the convex outline `q` is (negative outside).
fn inside_by(c: &[Col], q: Vec2) -> f32 {
    let n = c.len();
    (0..n)
        .map(|i| {
            let (a, b) = (c[i].p, c[(i + 1) % n].p);
            let d = (b - a).normalize_or_zero();
            Vec2::new(-d.y, d.x).dot(q - a)
        })
        .fold(f32::MAX, f32::min)
}

// ---------------------------------------------------------------------------
// Walls: (s along the outline, z, depth behind the surface) -> space

struct Wall {
    cols: Vec<Col>,
    /// Arc length at each column; one more entry for the whole loop.
    s: Vec<f32>,
    z0: f32,
    z1: f32,
    /// How far the wall leans in at z1.
    draft: f32,
}

impl Wall {
    fn new(cols: Vec<Col>, z0: f32, z1: f32, draft: f32) -> Self {
        let n = cols.len();
        let mut s = vec![0.0];
        for i in 0..n {
            s.push(s[i] + cols[i].p.distance(cols[(i + 1) % n].p));
        }
        Self {
            cols,
            s,
            z0,
            z1,
            draft,
        }
    }

    fn len(&self) -> f32 {
        self.s[self.cols.len()]
    }

    fn base(&self, s: f32) -> Col {
        let l = self.len();
        let s = s.rem_euclid(l);
        let n = self.cols.len();
        let i = self.s.partition_point(|v| *v <= s).clamp(1, n) - 1;
        let (a, b) = (self.cols[i], self.cols[(i + 1) % n]);
        let t = ((s - self.s[i]) / (self.s[i + 1] - self.s[i]).max(1e-9)).clamp(0.0, 1.0);
        Col {
            p: a.p.lerp(b.p, t),
            n: a.n.lerp(b.n, t).normalize_or(a.n),
            sharp: false,
        }
    }

    fn lean(&self, z: f32) -> f32 {
        self.draft * ((z - self.z0) / (self.z1 - self.z0).max(1e-6)).clamp(0.0, 1.0)
    }

    fn at(&self, s: f32, z: f32, depth: f32) -> Vec3 {
        let c = self.base(s);
        (c.p - c.n * (depth + self.lean(z))).extend(z)
    }

    fn n3(&self, s: f32) -> Vec3 {
        self.base(s).n.extend(0.0)
    }

    fn t3(&self, s: f32) -> Vec3 {
        let n = self.base(s).n;
        Vec3::new(-n.y, n.x, 0.0)
    }

    /// Turns a detail's frame (stands out along +Z, its X along the wall)
    /// onto the wall at `s`.
    fn onto(&self, s: f32) -> Quat {
        gen::frame(self.t3(s), self.n3(s)) * Quat::from_rotation_x(0.0)
    }

    /// The s of the outline point nearest to `q`.
    fn nearest(&self, q: Vec2) -> f32 {
        let n = self.cols.len();
        let mut best = (f32::MAX, 0.0);
        for i in 0..n {
            let (a, b) = (self.cols[i].p, self.cols[(i + 1) % n].p);
            let d = b - a;
            let t = ((q - a).dot(d) / d.length_squared().max(1e-12)).clamp(0.0, 1.0);
            let dist = (a + d * t).distance(q);
            if dist < best.0 {
                best = (dist, self.s[i] + (self.s[i + 1] - self.s[i]) * t);
            }
        }
        best.1
    }

    /// Column positions strictly inside (a, b); `a`, `b` may run past the
    /// loop's end.
    fn between(&self, a: f32, b: f32) -> Vec<f32> {
        let l = self.len();
        let n = self.cols.len();
        let mut out = Vec::new();
        let k0 = (a / l).floor() as i32;
        let k1 = (b / l).floor() as i32;
        for k in k0..=k1 {
            for i in 0..n {
                let s = self.s[i] + k as f32 * l;
                if s > a + 1e-4 && s < b - 1e-4 {
                    out.push(s);
                }
            }
        }
        out
    }

    /// From s `a` forward to s `b` (b taken ahead of a round the loop).
    fn ahead(&self, a: f32, b: f32) -> f32 {
        (b - a).rem_euclid(self.len())
    }
}

/// A recess in a wall: a rounded rectangle in (s, z), `depth` deep, its rim
/// chamfered by `lip`.
#[derive(Debug, Clone, Copy)]
struct Pocket {
    s0: f32,
    s1: f32,
    z0: f32,
    z1: f32,
    r: f32,
    depth: f32,
    lip: f32,
}

/// (s, z, depth).
type Pt = (f32, f32, f32);

/// The columns of a pocket: six points each between the wall below and the
/// wall above (rim, lip, floor, floor, lip, rim).
fn pocket_cols(w: &Wall, k: &Pocket, front: f32) -> Vec<[Pt; 6]> {
    let c = k.lip;
    let r =
        k.r.min(0.5 * (k.z1 - k.z0))
            .min(0.5 * (k.s1 - k.s0))
            .max(0.0);
    let (za, zb) = (k.z0 + r, k.z1 - r);
    let (f0, f1, f2) = (front, front + c, front + k.depth);
    let mut out: Vec<[Pt; 6]> = Vec::new();
    let end = |s_out: f32, s_in: f32, lvl: u8| -> [Pt; 6] {
        match lvl {
            0 => [
                (s_out, za, f0),
                (s_out, za, f0),
                (s_out, za, f0),
                (s_out, zb, f0),
                (s_out, zb, f0),
                (s_out, zb, f0),
            ],
            _ => [
                (s_out, za, f0),
                (s_in, za, f1),
                (s_in, za, f1),
                (s_in, zb, f1),
                (s_in, zb, f1),
                (s_out, zb, f0),
            ],
        }
    };
    let corner = |centre: f32, sign: f32, th: f32| -> [Pt; 6] {
        let (sn, cs) = th.sin_cos();
        let (so, si) = (centre + sign * (r + c) * cs, centre + sign * r * cs);
        [
            (so, za - (r + c) * sn, f0),
            (si, za - r * sn, f1),
            (si, za - r * sn, f2),
            (si, zb + r * sn, f2),
            (si, zb + r * sn, f1),
            (so, zb + (r + c) * sn, f0),
        ]
    };
    let steps = if r > 1e-4 {
        arc_steps(r, FRAC_PI_2).clamp(3, 8)
    } else {
        1
    };
    let (cl, cr) = (k.s0 + r, k.s1 - r);
    out.push(end(k.s0 - c, k.s0, 0));
    out.push(end(k.s0 - c, k.s0, 1));
    for i in 0..=steps {
        out.push(corner(cl, -1.0, FRAC_PI_2 * i as f32 / steps as f32));
    }
    for s in w.between(cl, cr) {
        out.push([
            (s, k.z0 - c, f0),
            (s, k.z0, f1),
            (s, k.z0, f2),
            (s, k.z1, f2),
            (s, k.z1, f1),
            (s, k.z1 + c, f0),
        ]);
    }
    for i in (0..=steps).rev() {
        out.push(corner(cr, 1.0, FRAC_PI_2 * i as f32 / steps as f32));
    }
    out.push(end(k.s1 + c, k.s1, 1));
    out.push(end(k.s1 + c, k.s1, 0));
    out
}

/// The profile columns of a wall from `from` to `to` (s), pockets set in:
/// each column runs from `lo(s)` up to `hi(s)` at depth `front`.
#[allow(clippy::too_many_arguments)]
fn wall_cols(
    w: &Wall,
    from: f32,
    to: f32,
    ends: bool,
    pockets: &[Pocket],
    front: f32,
    lo: &dyn Fn(f32) -> f32,
    hi: &dyn Fn(f32) -> f32,
) -> Vec<Vec<Pt>> {
    let l = w.len();
    // Pockets in order, lifted to lie in [from, to].
    let mut pk: Vec<Pocket> = pockets
        .iter()
        .map(|k| {
            let mut k = *k;
            let lift = ((from - (k.s0 - k.lip)) / l).ceil() * l;
            k.s0 += lift;
            k.s1 += lift;
            k
        })
        .collect();
    pk.sort_by(|a, b| a.s0.total_cmp(&b.s0));
    let mut ss: Vec<f32> = Vec::new();
    if ends {
        ss.push(from);
    }
    ss.extend(w.between(from, to));
    if ends {
        ss.push(to);
    }
    let mut out: Vec<Vec<Pt>> = Vec::new();
    let mut next = 0;
    let plain = |s: f32| vec![(s, lo(s), front), (s, hi(s), front)];
    let emit = |k: &Pocket, out: &mut Vec<Vec<Pt>>| {
        for c in pocket_cols(w, k, front) {
            let (sa, sb) = (c[0].0, c[5].0);
            let mut v = vec![(sa, lo(sa), front)];
            v.extend(c);
            v.push((sb, hi(sb), front));
            out.push(v);
        }
    };
    for s in ss {
        while next < pk.len() && pk[next].s0 - pk[next].lip - 2e-4 <= s {
            if pk[next].s1 + pk[next].lip + 2e-4 < s {
                emit(&pk[next], &mut out);
                next += 1;
            } else {
                break;
            }
        }
        let inside = pk
            .iter()
            .any(|k| s >= k.s0 - k.lip - 2e-4 && s <= k.s1 + k.lip + 2e-4);
        if !inside {
            out.push(plain(s));
        }
    }
    while next < pk.len() {
        emit(&pk[next], &mut out);
        next += 1;
    }
    out
}

/// Skin between consecutive profile columns.
fn skin(mb: &mut Mb, w: &Wall, cols: &[Vec<Pt>], closed: bool) {
    let n = cols.len();
    let pos = |p: Pt| w.at(p.0, p.1, p.2);
    let pairs = if closed { n } else { n - 1 };
    for i in 0..pairs {
        let (a, b) = (&cols[i], &cols[(i + 1) % n]);
        if a.len() == b.len() {
            for k in 0..a.len() - 1 {
                let q = [a[k], b[k], b[k + 1], a[k + 1]];
                let level = q.iter().all(|p| (p.2 - q[0].2).abs() < 1e-6);
                let nr = level.then(|| q.map(|p| w.n3(p.0)));
                mb.quad(q.map(pos), nr);
            }
        } else {
            // A plain column beside a pocket's first or last: a fan.
            let (two, many, flip) = if a.len() == 2 {
                (a, b, false)
            } else {
                (b, a, true)
            };
            let mut tri = |p: [Pt; 3]| {
                let p = if flip { [p[0], p[2], p[1]] } else { p };
                mb.tri(p.map(pos), p.map(|q| w.n3(q.0)));
            };
            for k in 0..many.len() - 1 {
                tri([two[0], many[k], many[k + 1]]);
            }
            tri([two[0], many[many.len() - 1], two[1]]);
        }
    }
}

/// A curved panel lying in a wall: a rounded rectangle in (s, z) from depth
/// `front` to `back`, with pockets in its face. A closed solid.
#[allow(clippy::too_many_arguments)]
fn patch(
    w: &Wall,
    s0: f32,
    s1: f32,
    z0: f32,
    z1: f32,
    r: f32,
    front: f32,
    back: f32,
    pockets: &[Pocket],
) -> MeshData {
    let r = r.min(0.49 * (z1 - z0)).min(0.49 * (s1 - s0)).max(0.0);
    let (cl, cr) = (s0 + r, s1 - r);
    let lo = |s: f32| -> f32 {
        let d = if s < cl {
            cl - s
        } else if s > cr {
            s - cr
        } else {
            0.0
        };
        z0 + r - (r * r - d * d).max(0.0).sqrt()
    };
    let hi = |s: f32| z1 - (lo(s) - z0);
    let steps = if r > 1e-4 {
        arc_steps(r, FRAC_PI_2).clamp(3, 8)
    } else {
        1
    };
    let mut cols: Vec<Vec<Pt>> = Vec::new();
    let plain = |s: f32| vec![(s, lo(s), front), (s, hi(s), front)];
    if r > 1e-4 {
        for i in 0..steps {
            let th = FRAC_PI_2 * i as f32 / steps as f32;
            cols.push(plain(cl - r * th.cos()));
        }
    }
    cols.extend(wall_cols(w, cl, cr, true, pockets, front, &lo, &hi));
    if r > 1e-4 {
        for i in (0..steps).rev() {
            let th = FRAC_PI_2 * i as f32 / steps as f32;
            cols.push(plain(cr + r * th.cos()));
        }
    }
    if pockets.is_empty() {
        // A row of points across the middle: the face then hangs together
        // through corners that lie clear of whatever the rim is set in.
        for c in &mut cols {
            let (a, b) = (c[0], c[1]);
            c.insert(1, (a.0, 0.5 * (a.1 + b.1), a.2));
        }
    }
    let mut mb = Mb::default();
    skin(&mut mb, w, &cols, false);
    let n = cols.len();
    let at = |p: Pt, d: f32| w.at(p.0, p.1, d);
    for i in 0..n - 1 {
        let (a, b) = (&cols[i], &cols[i + 1]);
        let (al, ah, bl, bh) = (a[0], a[a.len() - 1], b[0], b[b.len() - 1]);
        // Back.
        let nb = [-w.n3(bl.0), -w.n3(al.0), -w.n3(ah.0), -w.n3(bh.0)];
        mb.quad(
            [at(bl, back), at(al, back), at(ah, back), at(bh, back)],
            Some(nb),
        );
        // Top and bottom edges.
        mb.quad(
            [at(ah, front), at(bh, front), at(bh, back), at(ah, back)],
            None,
        );
        mb.quad(
            [at(al, back), at(bl, back), at(bl, front), at(al, front)],
            None,
        );
    }
    let (a, b) = (&cols[0], &cols[n - 1]);
    let (al, ah, bl, bh) = (a[0], a[a.len() - 1], b[0], b[b.len() - 1]);
    mb.quad(
        [at(al, back), at(al, front), at(ah, front), at(ah, back)],
        None,
    );
    mb.quad(
        [at(bl, front), at(bl, back), at(bh, back), at(bh, front)],
        None,
    );
    mb.0
}

/// Louvre slats along a wall between s0 and s1, `count` of them between z0
/// and z1, from depth d0 (outer edge, lower) to d1 (inner edge, higher).
#[allow(clippy::too_many_arguments)]
fn slats(
    w: &Wall,
    s0: f32,
    s1: f32,
    z0: f32,
    z1: f32,
    count: usize,
    d0: f32,
    d1: f32,
    thick: f32,
    drop: f32,
) -> MeshData {
    let mut mb = Mb::default();
    // Always a column in the middle, clear of what the ends are set in.
    let mut ss = vec![s0];
    ss.extend(w.between(s0, s1));
    ss.push(0.5 * (s0 + s1));
    ss.push(s1);
    ss.sort_by(f32::total_cmp);
    ss.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
    let pitch = (z1 - z0) / count as f32;
    for i in 0..count {
        let zc = z0 + (i as f32 + 0.5) * pitch;
        let sec = [
            (d0, zc - 0.5 * drop - 0.5 * thick),
            (d0, zc - 0.5 * drop + 0.5 * thick),
            (d1, zc + 0.5 * drop + 0.5 * thick),
            (d1, zc + 0.5 * drop - 0.5 * thick),
        ];
        let ring = |s: f32| sec.map(|(d, z)| w.at(s, z, d));
        for j in 0..ss.len() - 1 {
            let (a, b) = (ring(ss[j]), ring(ss[j + 1]));
            for k in 0..4 {
                let k2 = (k + 1) % 4;
                mb.quad([a[k], b[k], b[k2], a[k2]], None);
            }
        }
        let (a, b) = (ring(ss[0]), ring(ss[ss.len() - 1]));
        mb.quad([a[0], a[1], a[2], a[3]], None);
        mb.quad([b[0], b[3], b[2], b[1]], None);
    }
    mb.0
}

/// Upright bars across a wall opening (a grille with vertical slats).
#[allow(clippy::too_many_arguments)]
fn uprights(
    w: &Wall,
    s0: f32,
    s1: f32,
    z0: f32,
    z1: f32,
    count: usize,
    d0: f32,
    d1: f32,
    thick: f32,
) -> MeshData {
    let mut mb = Mb::default();
    let pitch = (s1 - s0) / count as f32;
    for i in 0..count {
        let sc = s0 + (i as f32 + 0.5) * pitch;
        let c = |ds: f32, z: f32, d: f32| w.at(sc + ds, z, d);
        let h = 0.5 * thick;
        let lo = [c(-h, z0, d0), c(h, z0, d0), c(h, z0, d1), c(-h, z0, d1)];
        let hi = [c(-h, z1, d0), c(h, z1, d0), c(h, z1, d1), c(-h, z1, d1)];
        for k in 0..4 {
            let k2 = (k + 1) % 4;
            mb.quad([lo[k], lo[k2], hi[k2], hi[k]], None);
        }
        mb.quad([lo[0], lo[3], lo[2], lo[1]], None);
        mb.quad([hi[0], hi[1], hi[2], hi[3]], None);
    }
    mb.0
}

// ---------------------------------------------------------------------------
// The crowned slab: pressed covers, castings, hoods, roofs, pods

struct Slab {
    cols: Vec<Col>,
    z0: f32,
    z1: f32,
    top_r: f32,
    bot_r: f32,
    crown: f32,
    draft: f32,
    /// Slope of the top (dz/dx, dz/dy) about the outline's centre.
    tilt: Vec2,
    /// Some(half width): the crown is a ridge along X about y = 0 (the
    /// same over neighbouring panels) instead of a dome over this outline.
    ridge: Option<f32>,
}

struct Built {
    wall: Wall,
    c0: Vec2,
    z1: f32,
    crown: f32,
    tilt: Vec2,
    top_r: f32,
    /// Inner edge of the shoulder: (point, support distance).
    inner: Vec<(Col, f32)>,
    ridge: Option<f32>,
}

impl Slab {
    fn new(cols: Vec<Col>, z0: f32, z1: f32) -> Self {
        Self {
            cols,
            z0,
            z1,
            top_r: 0.01,
            bot_r: 0.004,
            crown: 0.0,
            draft: 0.0,
            tilt: Vec2::ZERO,
            ridge: None,
        }
    }

    /// Ridge crown: height and gradient at plan point `p`.
    fn ridge_at(&self, p: Vec2) -> Option<(f32, Vec2)> {
        self.ridge.map(|half| {
            let t = (p.y / half).clamp(-1.0, 1.0);
            (
                self.crown * (1.0 - t * t),
                Vec2::new(0.0, -2.0 * self.crown * t / half),
            )
        })
    }

    fn wall(&self) -> Wall {
        Wall::new(self.cols.clone(), self.z0, self.z1, self.draft)
    }

    /// Where the shoulder starts and ends at outline point `c`:
    /// (sweep angle, z of the arc's centre, inner point, support distance).
    fn edge(&self, c: Col, c0: Vec2) -> (f32, f32, Vec2, f32) {
        let r = self.top_r;
        let h = ((c.p - c0).dot(c.n) - r - self.draft).max(0.03);
        let m = match self.ridge_at(c.p - c.n * r) {
            Some((_, g)) => (self.tilt + g).dot(c.n),
            None => self.tilt.dot(c.n) - 2.0 * self.crown / h,
        };
        let amax = (FRAC_PI_2 + m.atan()).clamp(0.3, PI * 0.75);
        let e = r * (1.0 - amax.cos());
        let q = c.p - c.n * (e + self.draft);
        let lift = self.ridge_at(q).map(|v| v.0).unwrap_or(0.0);
        let zc = self.z1 + self.tilt.dot(q - c0) + lift - r * amax.sin();
        (amax, zc, q, (q - c0).dot(c.n).max(0.02))
    }

    fn build(&self, pockets: &[Pocket]) -> (MeshData, Built) {
        let w = self.wall();
        let c0 = centroid(&self.cols);
        let l = w.len();
        // Start the loop clear of every pocket.
        let n = self.cols.len();
        let start = (0..n)
            .map(|i| w.s[i])
            .max_by(|a, b| {
                let clear = |s: f32| {
                    pockets
                        .iter()
                        .map(|k| {
                            let mid = 0.5 * (k.s0 + k.s1);
                            let d = (s - mid).rem_euclid(l);
                            d.min(l - d) - 0.5 * (k.s1 - k.s0)
                        })
                        .fold(f32::MAX, f32::min)
                };
                clear(*a).total_cmp(&clear(*b))
            })
            .unwrap_or(0.0);
        let rb = self.bot_r.min(0.3 * (self.z1 - self.z0));
        let zlo = self.z0 + rb;
        let lo = |_: f32| zlo;
        let hi = |s: f32| self.edge(w.base(s), c0).1;
        let mut cols = vec![vec![(start, lo(start), 0.0), (start, hi(start), 0.0)]];
        cols.extend(wall_cols(
            &w,
            start,
            start + l,
            false,
            pockets,
            0.0,
            &lo,
            &hi,
        ));
        let mut mb = Mb::default();
        skin(&mut mb, &w, &cols, true);
        // Shoulder and crowned top.
        let nc = cols.len();
        let nf = arc_steps(self.top_r, FRAC_PI_2).clamp(3, 9);
        let nt = if self.crown.abs() > 1e-5 { 4 } else { 1 };
        let top: Vec<Vec<(Vec3, Vec3)>> = cols
            .iter()
            .map(|c| {
                let s = c[c.len() - 1].0;
                let b = w.base(s);
                let (amax, zc, q, h) = self.edge(b, c0);
                let rr = self.top_r;
                let mut ring = Vec::new();
                for k in 0..=nf {
                    let a = amax * k as f32 / nf as f32;
                    let z = zc + rr * a.sin();
                    let off = w.lean(zc)
                        + (self.draft - w.lean(zc)) * k as f32 / nf as f32
                        + rr * (1.0 - a.cos());
                    ring.push((
                        (b.p - b.n * off).extend(z),
                        b.n.extend(0.0) * a.cos() + Vec3::Z * a.sin(),
                    ));
                }
                for k in 1..nt {
                    let rho = 1.0 - k as f32 / nt as f32;
                    let p = c0 + (q - c0) * rho;
                    let (cz, g) = match self.ridge_at(p) {
                        Some((cz, g)) => (cz, -g - self.tilt),
                        None => (
                            self.crown * (1.0 - rho * rho),
                            b.n * (2.0 * self.crown * rho / h) - self.tilt,
                        ),
                    };
                    let z = self.z1 + self.tilt.dot(p - c0) + cz;
                    ring.push((p.extend(z), g.extend(1.0).normalize()));
                }
                ring
            })
            .collect();
        let apex = match self.ridge_at(c0) {
            Some((cz, g)) => (
                c0.extend(self.z1 + cz),
                (-g - self.tilt).extend(1.0).normalize(),
            ),
            None => (
                c0.extend(self.z1 + self.crown),
                (-self.tilt).extend(1.0).normalize(),
            ),
        };
        let bot: Vec<Vec<(Vec3, Vec3)>> = cols
            .iter()
            .map(|c| {
                let b = w.base(c[0].0);
                (0..=3)
                    .map(|k| {
                        let a = FRAC_PI_2 * k as f32 / 3.0;
                        let z = zlo - rb * a.sin();
                        (
                            (b.p - b.n * (w.lean(z) + rb * (1.0 - a.cos()))).extend(z),
                            b.n.extend(0.0) * a.cos() - Vec3::Z * a.sin(),
                        )
                    })
                    .collect()
            })
            .collect();
        for i in 0..nc {
            let j = (i + 1) % nc;
            let (a, b) = (&top[i], &top[j]);
            for k in 0..a.len() - 1 {
                mb.quad(
                    [a[k].0, b[k].0, b[k + 1].0, a[k + 1].0],
                    Some([a[k].1, b[k].1, b[k + 1].1, a[k + 1].1]),
                );
            }
            let e = a.len() - 1;
            mb.tri([apex.0, a[e].0, b[e].0], [apex.1, a[e].1, b[e].1]);
            let (a, b) = (&bot[i], &bot[j]);
            for k in 0..3 {
                mb.quad(
                    [a[k + 1].0, b[k + 1].0, b[k].0, a[k].0],
                    Some([a[k + 1].1, b[k + 1].1, b[k].1, a[k].1]),
                );
            }
            mb.tri(
                [c0.extend(self.z0), b[3].0, a[3].0],
                [Vec3::NEG_Z, Vec3::NEG_Z, Vec3::NEG_Z],
            );
        }
        let inner = self
            .cols
            .iter()
            .map(|c| {
                let (_, _, q, h) = self.edge(*c, c0);
                (Col { p: q, ..*c }, h)
            })
            .collect();
        (
            mb.0,
            Built {
                wall: w,
                c0,
                z1: self.z1,
                crown: self.crown,
                tilt: self.tilt,
                top_r: self.top_r,
                ridge: self.ridge,
                inner,
            },
        )
    }
}

impl Built {
    /// Height of the top at plan point `q` (inside the shoulder).
    fn top_z(&self, q: Vec2) -> f32 {
        if let Some(half) = self.ridge {
            let t = (q.y / half).clamp(-1.0, 1.0);
            return self.z1 + self.tilt.dot(q - self.c0) + self.crown * (1.0 - t * t);
        }
        let rho = self
            .inner
            .iter()
            .map(|(c, h)| (q - self.c0).dot(c.n) / h)
            .fold(0.0, f32::max)
            .min(1.0);
        self.z1 + self.tilt.dot(q - self.c0) + self.crown * (1.0 - rho * rho)
    }

    /// The point on top over plan point `q`.
    fn on_top(&self, q: Vec2) -> Vec3 {
        q.extend(self.top_z(q))
    }

    /// Where the top turns into the shoulder (for things that must stand
    /// on the flat).
    #[allow(dead_code)]
    fn shoulder(&self) -> f32 {
        self.top_r
    }
}

/// A plain solid on a convex outline with chamfered edges.
fn block(c: &[Col], z0: f32, z1: f32, b: f32) -> MeshData {
    gen::bevel_prism(&poly(c), z0, z1, b, b)
}

/// One grille (or louvred door) on a wall.
#[derive(Debug, Clone, Copy)]
struct Feature {
    s: f32,
    z: f32,
    /// Opening width and height.
    size: Vec2,
    slats: usize,
    vertical: bool,
    /// A door panel round the grille: its width and height.
    door: Option<Vec2>,
    /// Where the grille sits in the door (-1..1 each way).
    shift: Vec2,
    latch: bool,
}

impl Feature {
    fn pocket(&self) -> Pocket {
        match self.door {
            Some(d) => Pocket {
                s0: self.s - 0.5 * d.x,
                s1: self.s + 0.5 * d.x,
                z0: self.z - 0.5 * d.y,
                z1: self.z + 0.5 * d.y,
                r: 0.03f32.min(0.25 * d.y),
                depth: 0.016,
                lip: 0.0025,
            },
            None => Pocket {
                s0: self.s - 0.5 * self.size.x,
                s1: self.s + 0.5 * self.size.x,
                z0: self.z - 0.5 * self.size.y,
                z1: self.z + 0.5 * self.size.y,
                r: 0.012,
                depth: 0.022,
                lip: 0.003,
            },
        }
    }

    /// The pieces in the pocket: door, liner, dark core, slats, latch.
    fn extras(&self, w: &Wall, o: &mut Out, paint: &str) {
        let k = self.pocket();
        let (gs, gz, front, deep) = match self.door {
            Some(d) => {
                o.add(
                    "gap",
                    patch(
                        w,
                        k.s0 - 0.003,
                        k.s1 + 0.003,
                        k.z0 - 0.003,
                        k.z1 + 0.003,
                        k.r + 0.003,
                        0.0155,
                        0.0185,
                        &[],
                    ),
                );
                let g = 0.0065;
                let gs = self.s + self.shift.x * (0.5 * (d.x - self.size.x) - 0.03).max(0.0);
                let gz = self.z + self.shift.y * (0.5 * (d.y - self.size.y) - 0.03).max(0.0);
                let open = Pocket {
                    s0: gs - 0.5 * self.size.x,
                    s1: gs + 0.5 * self.size.x,
                    z0: gz - 0.5 * self.size.y,
                    z1: gz + 0.5 * self.size.y,
                    r: 0.008,
                    depth: 0.014,
                    lip: 0.0015,
                };
                let has = self.slats > 0;
                o.add(
                    paint,
                    patch(
                        w,
                        k.s0 + g,
                        k.s1 - g,
                        k.z0 + g,
                        k.z1 - g,
                        (k.r - g).max(0.004),
                        0.0006,
                        0.0215,
                        if has {
                            std::slice::from_ref(&open)
                        } else {
                            &[]
                        },
                    ),
                );
                if self.latch {
                    let ls = self.s + 0.5 * d.x - 0.075;
                    let lz = if has {
                        (k.z0 + 0.045).min(gz - 0.5 * self.size.y - 0.03)
                    } else {
                        self.z
                    }
                    .max(k.z0 + 0.03);
                    o.detail(
                        Detail::Latch(gen::Latch { length: 0.085 }),
                        &[("body", "trim"), ("handle", "trim"), ("lock", "metal")],
                        w.onto(ls),
                        w.at(ls, lz, 0.0006),
                    );
                }
                (gs, gz, 0.0006, 0.014)
            }
            None => (self.s, self.z, 0.0, 0.022),
        };
        if self.slats == 0 {
            return;
        }
        let (hw, hh) = (0.5 * self.size.x, 0.5 * self.size.y);
        o.add(
            "dark",
            patch(
                w,
                gs - hw + 0.001,
                gs + hw - 0.001,
                gz - hh + 0.001,
                gz + hh - 0.001,
                0.007,
                front + deep - 0.0035,
                front + deep + 0.002,
                &[],
            ),
        );
        let (d0, d1) = (front + 0.0015, front + deep - 0.0055);
        if self.vertical {
            let pitch = self.size.x / self.slats as f32;
            o.add(
                "grille",
                uprights(
                    w,
                    gs - hw,
                    gs + hw,
                    gz - hh - 0.004,
                    gz + hh + 0.004,
                    self.slats,
                    d0,
                    d1,
                    (0.3 * pitch).clamp(0.004, 0.02),
                ),
            );
        } else {
            let pitch = self.size.y / self.slats as f32;
            o.add(
                "grille",
                slats(
                    w,
                    gs - hw - 0.004,
                    gs + hw + 0.004,
                    gz - hh + 0.1 * pitch,
                    gz + hh - 0.1 * pitch,
                    self.slats,
                    d0,
                    d1,
                    (0.22 * pitch).clamp(0.003, 0.012),
                    (0.5 * pitch).min(0.8 * (d1 - d0)),
                ),
            );
        }
    }
}

/// Raised tread on a plate: studs (lozenges turned alternately) or ribs,
/// standing on z = `z` inside the convex outline.
fn tread(outline: &[Col], z: f32, pattern: FloorPattern, margin: f32) -> MeshData {
    let mut m = MeshData::default();
    let (lo, hi) = outline.iter().fold(
        (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)),
        |(a, b), c| (a.min(c.p), b.max(c.p)),
    );
    match pattern {
        FloorPattern::Plain => {}
        FloorPattern::Studs => {
            let pitch = 0.037;
            let (nx, ny) = (
                ((hi.x - lo.x) / pitch) as usize + 1,
                ((hi.y - lo.y) / pitch) as usize + 1,
            );
            let loz = [
                Vec2::new(0.0135, 0.0),
                Vec2::new(0.0, 0.0058),
                Vec2::new(-0.0135, 0.0),
                Vec2::new(0.0, -0.0058),
            ];
            let mut mb = Mb::default();
            let mut placed = 0;
            for i in 0..nx {
                for j in 0..ny {
                    let c = Vec2::new(
                        lo.x + (i as f32 + 0.5) * pitch,
                        lo.y + (j as f32 + 0.5) * pitch,
                    );
                    if inside_by(outline, c) < margin + 0.014 || placed >= 520 {
                        continue;
                    }
                    placed += 1;
                    let rot = Vec2::from_angle(if (i + j) % 2 == 0 { 0.785 } else { -0.785 });
                    // A closed frustum: 12 triangles a stud.
                    let lo: Vec<Vec3> = loz
                        .iter()
                        .map(|p| (c + rot.rotate(*p)).extend(z - 0.0015))
                        .collect();
                    let hi: Vec<Vec3> = loz
                        .iter()
                        .map(|p| (c + rot.rotate(*p * 0.62)).extend(z + 0.0036))
                        .collect();
                    mb.quad([lo[3], lo[2], lo[1], lo[0]], None);
                    mb.quad([hi[0], hi[1], hi[2], hi[3]], None);
                    for k in 0..4 {
                        let n = (k + 1) % 4;
                        mb.quad([lo[k], lo[n], hi[n], hi[k]], None);
                    }
                }
            }
            merge(&mut m, mb.0);
        }
        FloorPattern::Ribs => {
            let pitch = 0.03;
            let nx = ((hi.x - lo.x) / pitch) as usize + 1;
            for i in 0..nx.min(120) {
                let x = lo.x + (i as f32 + 0.5) * pitch;
                // The chord of the outline at this x.
                let strip = clip_box(outline, (Some(x - 0.006), Some(x + 0.006)), (None, None));
                if strip.len() < 3 {
                    continue;
                }
                let (a, b) = strip.iter().fold((f32::MAX, f32::MIN), |(a, b), c| {
                    (a.min(c.p.y), b.max(c.p.y))
                });
                let (a, b) = (a + margin + 0.01, b - margin - 0.01);
                if b - a < 0.04 {
                    continue;
                }
                merge(
                    &mut m,
                    gen::at(
                        gen::bar(Vec3::new(0.012, b - a, 0.0055), 0.002),
                        Vec3::new(x, 0.5 * (a + b), z + 0.00125),
                    ),
                );
            }
        }
    }
    m
}

// ---------------------------------------------------------------------------
// house_shell

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum FloorPattern {
    #[default]
    Studs,
    Ribs,
    Plain,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum HouseWall {
    /// The engine cover, round the tail.
    #[default]
    Tail,
    /// The side tower's outer wall.
    Tower,
    /// The floor sill's outer wall (operator's side).
    Sill,
    /// The seat base's front, facing the operator's legs.
    SeatFront,
    /// The seat base's outer wall, under the operator's outer elbow.
    SeatSide,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct HouseGrille {
    pub on: HouseWall,
    // Where along the wall (0..1).
    pub along: f64,
    // Where up the wall (0..1).
    pub up: f64,
    // Opening width and height.
    pub size: [f64; 2],
    pub slats: usize,
    // Set in a door panel with a gap round it.
    pub door: bool,
    pub latch: bool,
}

impl Default for HouseGrille {
    fn default() -> Self {
        Self {
            on: HouseWall::Tail,
            along: 0.5,
            up: 0.5,
            size: [0.3, 0.12],
            slats: 6,
            door: true,
            latch: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct HouseShell {
    pub width: f64,
    // Slew centre to the front face.
    pub front: f64,
    // Slew centre to the tail (tail swing radius).
    pub rear: f64,
    // 1 = round in plan (zero tail swing), 0 = square.
    pub tail_round: f64,
    // Front corner radius in plan.
    pub corner: f64,
    // Engine cover top above the slew face.
    pub height: f64,
    // Top of the counterweight band; 0 = none.
    pub counterweight_height: f64,
    // x of the engine cover's front edge.
    pub engine_front: f64,
    pub tower_width: f64,
    pub tower_height: f64,
    // x of a second split across the tower.
    pub tower_split: Option<f64>,
    // x of the seat base's front edge.
    pub seat_base_front: f64,
    pub seat_base_height: f64,
    pub floor_height: f64,
    // A trough between the tower and the operator's bay.
    pub boom_slot: f64,
    pub operator_side: Side,
    pub crown: f64,
    // Top edge radius of the covers.
    pub shoulder: f64,
    // Gap between covers.
    pub gap: f64,
    pub floor_pattern: FloorPattern,
    // A pocket low at the front, away from the operator, for the cylinder
    // that swings the boom.
    pub swing_cylinder: bool,
    // Hinge plates for a boom swing bracket at the front.
    pub swing_mount: bool,
    // x of the swing pin (default: front + 0.06).
    pub swing_pin_x: Option<f64>,
    pub boom_y: f64,
    pub skirt_radius: f64,
    pub skirt_height: f64,
    // Grilles and louvred doors; default: a set like a mini excavator's.
    pub grilles: Option<Vec<HouseGrille>>,
    // Dark underframe showing under the covers; 0 = covers down to the skirt.
    pub frame_height: f64,
    // Shadow gap between the counterweight band and the engine cover.
    pub band_gap: f64,
    // The engine cover stands in from the band by this.
    pub band_step: f64,
    // Lamp clusters set in the counterweight's tail (0 or 2).
    pub rear_lamps: usize,
    // A studded step out of the underframe below the entry sill.
    pub entry_step: bool,
}

impl Default for HouseShell {
    fn default() -> Self {
        Self {
            width: 1.5,
            front: 0.66,
            rear: 0.77,
            tail_round: 1.0,
            corner: 0.06,
            height: 0.8,
            counterweight_height: 0.36,
            engine_front: -0.36,
            tower_width: 0.4,
            tower_height: 0.72,
            tower_split: None,
            seat_base_front: 0.12,
            seat_base_height: 0.52,
            floor_height: 0.27,
            boom_slot: 0.0,
            operator_side: Side::Left,
            crown: 0.012,
            shoulder: 0.045,
            gap: 0.008,
            floor_pattern: FloorPattern::Studs,
            swing_cylinder: false,
            swing_mount: true,
            swing_pin_x: None,
            boom_y: 0.0,
            skirt_radius: 0.42,
            skirt_height: 0.05,
            grilles: None,
            frame_height: 0.055,
            band_gap: 0.02,
            band_step: 0.02,
            rear_lamps: 2,
            entry_step: true,
        }
    }
}

/// Room for the boom swing cylinder: from `x0` to the front face, open
/// there between `y0` and `y1`, up to `z1`.
#[derive(Clone, Copy)]
struct SwingPocket {
    x0: f32,
    y0: f32,
    y1: f32,
    z1: f32,
    base: Vec3,
}

/// The house's layout, worked out once for the mesh and the anchors
/// (operator on the left; mirrored afterwards for the right).
struct HouseLay {
    hw: f32,
    front: f32,
    rear: f32,
    zb: f32,
    /// Bottom of the covers (the underframe shows between zb and zc).
    zc: f32,
    g: f32,
    xe: f32,
    xs: f32,
    yt: f32,
    yo: f32,
    h: f32,
    hcw: f32,
    ht: f32,
    hs: f32,
    hf: f32,
    rf: f32,
    rt: f32,
    sh: f32,
    crown: f32,
}

impl HouseShell {
    fn lay(&self) -> HouseLay {
        let hw = 0.5 * self.width as f32;
        let (front, rear) = (self.front as f32, self.rear as f32);
        let rt_max = hw.min(0.5 * (front + rear));
        let rt = (0.1 + (rt_max - 0.1) * self.tail_round as f32).clamp(0.03, rt_max);
        let yt = -hw + self.tower_width as f32;
        let zb = self.skirt_height as f32;
        let mut fh = (self.frame_height as f32).min(self.floor_height as f32 - zb - 0.06);
        if self.counterweight_height > 0.0 {
            fh = fh.min(self.counterweight_height as f32 - zb - 0.1);
        }
        HouseLay {
            hw,
            front,
            rear,
            zb,
            zc: zb + fh.max(0.0),
            g: self.gap as f32,
            xe: self.engine_front as f32,
            xs: self.seat_base_front as f32,
            yt,
            yo: yt + self.boom_slot as f32,
            h: self.height as f32,
            hcw: self.counterweight_height as f32,
            ht: self.tower_height as f32,
            hs: self.seat_base_height as f32,
            hf: self.floor_height as f32,
            rf: (self.corner as f32)
                .max(1.2 * self.shoulder as f32)
                .min(0.4 * hw),
            rt,
            sh: self.shoulder as f32,
            crown: self.crown as f32,
        }
    }

    pub fn check(&self) -> Result<(), String> {
        within("width", self.width, 0.8, 4.5)?;
        within("front", self.front, 0.3, 4.0)?;
        within("rear", self.rear, 0.4, 5.0)?;
        within("tail_round", self.tail_round, 0.0, 1.0)?;
        within("corner", self.corner, 0.01, 0.4)?;
        within("skirt_height", self.skirt_height, 0.02, 0.4)?;
        within("skirt_radius", self.skirt_radius, 0.1, 0.5 * self.width)?;
        within("gap", self.gap, 0.004, 0.03)?;
        within("shoulder", self.shoulder, 0.01, 0.15)?;
        within("crown", self.crown, 0.0, 0.08)?;
        within("frame_height", self.frame_height, 0.0, 0.3)?;
        within("band_gap", self.band_gap, 0.004, 0.06)?;
        within("band_step", self.band_step, 0.0, 0.06)?;
        if self.rear_lamps != 0 && self.rear_lamps != 2 {
            return Err("rear_lamps must be 0 or 2".into());
        }
        let zb = self.skirt_height;
        within("floor_height", self.floor_height, zb + 0.08, 2.0)?;
        within(
            "seat_base_height",
            self.seat_base_height,
            self.floor_height,
            3.0,
        )?;
        within("tower_height", self.tower_height, zb + 0.2, 3.5)?;
        within("height", self.height, zb + 0.3, 3.5)?;
        if self.counterweight_height != 0.0 {
            within(
                "counterweight_height",
                self.counterweight_height,
                zb + 0.12,
                self.height - 0.15,
            )?;
        }
        within(
            "engine_front",
            self.engine_front,
            -self.rear + 0.2,
            self.front - 0.5,
        )?;
        within(
            "seat_base_front",
            self.seat_base_front,
            self.engine_front + 0.25,
            self.front - 0.25,
        )?;
        within("tower_width", self.tower_width, 0.2, self.width - 0.5)?;
        within(
            "boom_slot",
            self.boom_slot,
            0.0,
            self.width - self.tower_width - 0.45,
        )?;
        if let Some(x) = self.tower_split {
            within(
                "tower_split",
                x,
                self.engine_front + 0.25,
                self.front - 0.25,
            )?;
        }
        within("boom_y", self.boom_y, -0.5 * self.width, 0.5 * self.width)?;
        if self.swing_cylinder {
            let l = self.lay();
            if !self.swing_mount || self.boom_slot > 0.0 {
                return Err("swing_cylinder needs swing_mount and no boom_slot".into());
            }
            let Some(p) = self.swing_pocket(&l) else {
                return Ok(());
            };
            if p.x0 < l.xe + 0.05 || p.y1 < l.yt || p.z1 < l.zc + 0.08 || p.y0 < -l.hw + 0.1 {
                return Err("no room for the swing_cylinder's pocket: it needs the tower beside the boom, floor_height 0.24 or more, and engine_front further back".into());
            }
        }
        if let Some(x) = self.swing_pin_x {
            within("swing_pin_x", x, self.front + 0.03, self.front + 0.4)?;
        }
        if let Some(g) = &self.grilles {
            count("grilles", g.len(), 0, 12)?;
            for k in g {
                within("grille along", k.along, 0.0, 1.0)?;
                within("grille up", k.up, 0.0, 1.0)?;
                within("grille width", k.size[0], 0.06, 2.0)?;
                within("grille height", k.size[1], 0.04, 1.5)?;
                count("grille slats", k.slats, 0, 30)?;
            }
        }
        Ok(())
    }

    fn plan(&self, l: &HouseLay, inset: f32) -> Vec<Col> {
        rrect4(
            -l.rear + inset,
            l.front - inset,
            -l.hw + inset,
            l.hw - inset,
            [
                l.rf - inset,
                l.rf - inset,
                (l.rt - inset).max(0.02),
                (l.rt - inset).max(0.02),
            ],
        )
    }

    fn swing(&self, l: &HouseLay) -> (f32, f32, f32, f32) {
        let x = self.swing_pin_x.map(|v| v as f32).unwrap_or(l.front + 0.06);
        let y = match self.operator_side {
            Side::Left => self.boom_y as f32,
            Side::Right => -self.boom_y as f32,
        };
        (x, y, l.zb - 0.01, (l.hf - 0.02).max(l.zb + 0.16))
    }

    /// The pocket the boom swing cylinder lies in, and its base pin.
    fn swing_pocket(&self, l: &HouseLay) -> Option<SwingPocket> {
        if !self.swing_cylinder {
            return None;
        }
        let (sx, sy, z0, z1) = self.swing(l);
        let k = self.width as f32 / 1.5;
        let base = Vec3::new(
            sx - 0.6 * k,
            (sy - 0.5 * k).max(-l.hw + 0.1),
            0.5 * (z0 + z1) - 0.015,
        );
        Some(SwingPocket {
            x0: base.x - 0.06,
            y0: sy - 0.44 * k,
            y1: sy - 0.093,
            z1: z1 - 0.032,
            base,
        })
    }

    /// Canopy feet (front left, front right, rear left, rear right) and
    /// their centre line, operator on the left.
    fn feet(&self, l: &HouseLay) -> [Vec2; 4] {
        let yc = 0.5 * (l.yo + l.g + l.hw);
        let half = 0.5 * (l.hw - l.yo - l.g) - 0.075;
        let xf = l.front - 0.075;
        let xr = l.xe - 0.14;
        // Half width of the engine cover's flat top at xr.
        let inner = self.plan(l, 0.012 + l.sh + 0.05);
        let strip = clip_box(&inner, (Some(xr - 0.01), Some(xr + 0.01)), (None, None));
        let (a, b) = strip.iter().fold((f32::MAX, f32::MIN), |(a, b), c| {
            (a.min(c.p.y), b.max(c.p.y))
        });
        let rhalf = half.min(b - yc).min(yc - a).max(0.12);
        [
            Vec2::new(xf, yc + half),
            Vec2::new(xf, yc - half),
            Vec2::new(xr, yc + rhalf),
            Vec2::new(xr, yc - rhalf),
        ]
    }

    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        let (_, a) = self.make(false);
        a
    }

    fn make(&self, mesh: bool) -> (Out, Vec<(&'static str, [f64; 3])>) {
        let l = self.lay();
        let mut o = Out::default();
        let mut an: Vec<(&'static str, Vec3)> = vec![("slew_centre", Vec3::ZERO)];
        let g2 = 0.5 * l.g;
        let band = l.hcw > 0.0;
        let step = if band { self.band_step as f32 } else { 0.0 };
        let bg = self.band_gap as f32;
        // Covers: outline, bottom, top, role.
        let mk = |c: Vec<Col>, z0: f32, z1: f32, crown: f32, top_r: f32| Slab {
            top_r,
            bot_r: 0.006,
            crown,
            ..Slab::new(round_cuts(&c, (top_r * 1.25).max(0.03)), z0, z1)
        };
        let plan0 = self.plan(&l, 0.0);
        // Engine cover.
        let eng = mk(
            clip_box(&self.plan(&l, step), (None, Some(l.xe - g2)), (None, None)),
            if band { l.hcw + bg } else { l.zc },
            l.h,
            l.crown,
            l.sh,
        );
        let ew = eng.wall();
        // Tower (one or two covers).
        let tower_parts: Vec<(f32, f32)> = match self.tower_split {
            Some(x) => vec![(l.xe + g2, x as f32 - g2), (x as f32 + g2, l.front + 1.0)],
            None => vec![(l.xe + g2, l.front + 1.0)],
        };
        let slot = l.yo - l.yt > 1e-4;
        // With a swing cylinder the front of the tower and the strip of
        // sill beside it start above its pocket.
        let pocket = self.swing_pocket(&l);
        let towers: Vec<Slab> = tower_parts
            .iter()
            .map(|(a, b)| {
                mk(
                    clip_box(
                        &plan0,
                        (Some(*a), Some(*b)),
                        (None, Some(if slot { l.yt } else { l.yt - g2 })),
                    ),
                    pocket.map_or(l.zc, |p| p.z1),
                    l.ht,
                    l.crown,
                    l.sh,
                )
            })
            .collect();
        let ylo = if slot { l.yo } else { l.yt + g2 };
        let seat = mk(
            clip_box(
                &plan0,
                (Some(l.xe + g2), Some(l.xs - g2)),
                (Some(ylo), None),
            ),
            l.zc,
            l.hs,
            l.crown * 0.6,
            l.sh,
        );
        let sill = mk(
            clip_box(
                &plan0,
                (Some(l.xs + g2), None),
                (Some(pocket.map_or(ylo, |p| p.y1)), None),
            ),
            l.zc,
            l.hf,
            0.0,
            0.016,
        );
        let (sw, tw, stw) = (sill.wall(), towers[0].wall(), seat.wall());
        // Features on the walls.
        let default_set = || {
            vec![
                HouseGrille {
                    on: HouseWall::Tail,
                    along: 0.5,
                    up: 0.6,
                    size: [0.34, 0.13],
                    slats: 7,
                    door: true,
                    latch: true,
                },
                HouseGrille {
                    on: HouseWall::Sill,
                    along: 0.5,
                    up: 0.6,
                    size: [0.2, 0.075],
                    slats: 5,
                    door: true,
                    latch: true,
                },
                HouseGrille {
                    on: HouseWall::Tower,
                    along: 0.45,
                    up: 0.65,
                    size: [0.3, 0.16],
                    slats: 8,
                    door: true,
                    latch: true,
                },
                HouseGrille {
                    on: HouseWall::SeatSide,
                    along: 0.5,
                    up: 0.45,
                    size: [0.2, 0.12],
                    slats: 6,
                    door: true,
                    latch: true,
                },
                HouseGrille {
                    on: HouseWall::SeatFront,
                    along: 0.5,
                    up: 0.5,
                    size: [0.34, 0.1],
                    slats: 5,
                    door: false,
                    latch: false,
                },
            ]
        };
        let grilles = self.grilles.clone().unwrap_or_else(default_set);
        // Per wall: the span in s and z a feature may use.
        let span = |on: HouseWall| -> (&Wall, f32, f32, f32, f32) {
            match on {
                HouseWall::Tail => {
                    let a = ew.nearest(Vec2::new(l.xe, l.hw));
                    let b = ew.nearest(Vec2::new(l.xe, -l.hw));
                    (&ew, a, ew.ahead(a, b), eng.z0 + 0.03, l.h - l.sh - 0.02)
                }
                HouseWall::Tower => {
                    let a = tw.nearest(Vec2::new(l.xe, -l.hw));
                    let b = tw.nearest(Vec2::new(l.front, -l.hw));
                    let z0 = towers[0].z0;
                    (&tw, a, tw.ahead(a, b), z0 + 0.03, l.ht - l.sh - 0.02)
                }
                HouseWall::Sill => {
                    let a = sw.nearest(Vec2::new(l.front, l.hw));
                    let b = sw.nearest(Vec2::new(l.xs, l.hw));
                    (&sw, a, sw.ahead(a, b), l.zc + 0.02, l.hf - 0.03)
                }
                HouseWall::SeatFront => {
                    let a = stw.nearest(Vec2::new(l.xs, ylo));
                    let b = stw.nearest(Vec2::new(l.xs, l.hw));
                    (&stw, a, stw.ahead(a, b), l.hf + 0.025, l.hs - l.sh - 0.015)
                }
                HouseWall::SeatSide => {
                    let a = stw.nearest(Vec2::new(l.xs, l.hw));
                    let b = stw.nearest(Vec2::new(l.xe, l.hw));
                    (&stw, a, stw.ahead(a, b), l.zc + 0.03, l.hs - l.sh - 0.015)
                }
            }
        };
        let mut feats: [Vec<Feature>; 4] = Default::default();
        for k in &grilles {
            let (_, a, len, z0, z1) = span(k.on);
            // (The short side wall of the seat base needs less at its ends.)
            let edge = if k.on == HouseWall::SeatSide {
                0.05
            } else {
                0.1
            };
            let (len, zh) = (len - edge, z1 - z0);
            if len < 0.16 || zh < 0.07 {
                continue;
            }
            let (mut gw, mut gh) = (k.size[0] as f32, k.size[1] as f32);
            let door = k.door && zh > 0.14 && len > 0.26;
            let (dw, dh) = if door {
                ((gw + 0.26).min(len).max(0.2), (gh + 0.13).min(zh).max(0.12))
            } else {
                (gw.min(len), gh.min(zh))
            };
            if door {
                gw = gw.min(dw - 0.09);
                gh = gh.min(dh - 0.05);
            } else {
                gw = dw;
                gh = dh;
            }
            let s = a + 0.5 * edge + 0.5 * dw + k.along as f32 * (len - dw);
            let z = z0 + 0.5 * dh + k.up as f32 * (zh - dh);
            let idx = match k.on {
                HouseWall::Tail => 0,
                HouseWall::Tower => 1,
                HouseWall::Sill => 2,
                HouseWall::SeatFront | HouseWall::SeatSide => 3,
            };
            // Keep features on one wall apart.
            if feats[idx].iter().any(|f: &Feature| {
                let fw = f.door.map(|d| d.x).unwrap_or(f.size.x);
                (f.s - s).abs() < 0.5 * (fw + dw) + 0.03
            }) {
                continue;
            }
            feats[idx].push(Feature {
                s,
                z,
                size: Vec2::new(gw, gh),
                slats: k.slats,
                vertical: false,
                door: door.then_some(Vec2::new(dw, dh)),
                shift: Vec2::new(-0.6, 0.7),
                latch: k.latch && door,
            });
        }
        let pk = |i: usize| -> Vec<Pocket> { feats[i].iter().map(|f| f.pocket()).collect() };
        // Build.
        let (em, eb) = eng.build(&pk(0));
        let (sm, sb) = seat.build(&pk(3));
        let (flm, flb) = sill.build(&pk(2));
        let tb: Vec<(MeshData, Built)> = towers
            .iter()
            .enumerate()
            .map(|(i, t)| t.build(&if i == 0 { pk(1) } else { Vec::new() }))
            .collect();
        // Anchors.
        let feet = self.feet(&l);
        let plate_top = l.hf + 0.006;
        an.push((
            "operator_floor",
            Vec3::new(0.5 * (l.xs + l.front), 0.5 * (ylo + l.hw), plate_top),
        ));
        let seat_xy = Vec2::new(0.5 * (l.xe + l.xs), 0.5 * (ylo + l.hw));
        an.push(("seat_mount", sb.on_top(seat_xy)));
        an.push(("canopy_foot_fl", feet[0].extend(plate_top)));
        an.push(("canopy_foot_fr", feet[1].extend(plate_top)));
        // The rear feet stand on two bosses with a level top.
        let pad_z = eb.top_z(feet[2]).max(eb.top_z(feet[3])) + 0.006;
        an.push(("canopy_foot_rl", feet[2].extend(pad_z)));
        an.push(("canopy_foot_rr", feet[3].extend(pad_z)));
        an.push((
            "canopy_centre",
            (0.25 * (feet[0] + feet[1] + feet[2] + feet[3])).extend(plate_top),
        ));
        let (sx, sy, sz0, sz1) = self.swing(&l);
        if self.swing_mount {
            an.push(("swing_pin_bottom", Vec3::new(sx, sy, sz0)));
            an.push(("swing_pin_top", Vec3::new(sx, sy, sz1)));
        }
        if let Some(p) = pocket {
            an.push(("swing_cylinder_base", p.base));
        }
        let ex = Vec2::new(0.5 * (-l.rear + l.xe) - 0.03, -0.42 * l.hw);
        an.push(("exhaust", eb.on_top(ex)));
        let last = &tb[tb.len() - 1].1;
        let txy = Vec2::new(l.xe + 0.2, 0.5 * (-l.hw + l.yt));
        an.push(("filler", tb[0].1.on_top(txy)));
        an.push((
            "tower_top",
            last.on_top(Vec2::new(l.front - 0.22, 0.5 * (-l.hw + l.yt))),
        ));
        // Entry step: a plate out of the underframe under the sill.
        let step_x = l.xs + 0.34 * (l.front - l.xs);
        let step_on = self.entry_step && l.zc - l.zb > 0.03 && l.front - l.xs > 0.4;
        if step_on {
            an.push(("entry_step", Vec3::new(step_x, l.hw + 0.045, l.zc + 0.004)));
        }
        let anchors = |an: Vec<(&'static str, Vec3)>| -> Vec<(&'static str, [f64; 3])> {
            let flip = self.operator_side == Side::Right;
            named(an)
                .into_iter()
                .map(|(n, p)| {
                    let y = if flip { -p[1] } else { p[1] };
                    let n = if flip {
                        match n {
                            "canopy_foot_fl" => "canopy_foot_fr",
                            "canopy_foot_fr" => "canopy_foot_fl",
                            "canopy_foot_rl" => "canopy_foot_rr",
                            "canopy_foot_rr" => "canopy_foot_rl",
                            x => x,
                        }
                    } else {
                        n
                    };
                    (n, [p[0], y, p[2]])
                })
                .collect()
        };
        if !mesh {
            return (o, anchors(an));
        }
        o.add("paint", em);
        o.add("paint", sm);
        o.add("paint", flm);
        for f in &feats[0] {
            f.extras(&eb.wall, &mut o, "paint");
        }
        for f in &feats[3] {
            f.extras(&sb.wall, &mut o, "paint");
        }
        for f in &feats[2] {
            f.extras(&flb.wall, &mut o, "paint");
        }
        for (i, (m, b)) in tb.iter().enumerate() {
            o.add("paint", m.clone());
            if i == 0 {
                for f in &feats[1] {
                    f.extras(&b.wall, &mut o, "paint");
                }
            }
        }
        for f in [feet[2], feet[3]] {
            o.add(
                "paint",
                gen::at(
                    gen::bevel_prism(&gen::crect(0.095, 0.075, 0.02), -0.03, 0.0, 0.0, 0.004),
                    f.extend(pad_z),
                ),
            );
        }
        // Counterweight band: a casting with deep radii and draft.
        if band {
            let cw = Slab {
                top_r: 0.014,
                bot_r: 0.04,
                draft: 0.006,
                ..Slab::new(
                    round_cuts(
                        &clip_box(&plan0, (None, Some(l.xe - g2)), (None, None)),
                        0.05,
                    ),
                    l.zc,
                    l.hcw,
                )
            };
            let cww = cw.wall();
            // Two tie-down recesses with a bar across each.
            let mid = cww.nearest(Vec2::new(-l.rear, 0.0));
            let arc = 0.5
                * cww.ahead(
                    cww.nearest(Vec2::new(l.xe, l.hw)),
                    cww.nearest(Vec2::new(l.xe, -l.hw)),
                );
            let zt = l.zc + 0.4 * (l.hcw - l.zc);
            let mut pockets = Vec::new();
            if arc > 0.5 && l.hcw - l.zc > 0.2 {
                for sgn in [-1.0f32, 1.0] {
                    let s = mid + sgn * 0.55 * arc;
                    pockets.push(Pocket {
                        s0: s - 0.045,
                        s1: s + 0.045,
                        z0: zt - 0.028,
                        z1: zt + 0.028,
                        r: 0.02,
                        depth: 0.03,
                        lip: 0.004,
                    });
                }
            }
            let ties = pockets.len();
            // Lamp clusters: a recess each side of the middle with two
            // round lamps in bezels.
            let zl = l.zc + 0.66 * (l.hcw - l.zc);
            if self.rear_lamps == 2 && arc > 0.45 && l.hcw - l.zc > 0.16 {
                for sgn in [-1.0f32, 1.0] {
                    let s = mid + sgn * 0.3 * arc;
                    pockets.push(Pocket {
                        s0: s - 0.062,
                        s1: s + 0.062,
                        z0: zl - 0.03,
                        z1: zl + 0.03,
                        r: 0.012,
                        depth: 0.014,
                        lip: 0.003,
                    });
                }
            }
            let (m, b) = cw.build(&pockets);
            o.add("counterweight", m);
            for k in &pockets[..ties] {
                let s = 0.5 * (k.s0 + k.s1);
                let bar = gen::rcyl(0.007, -0.034, 0.034, 0.002, 12);
                let q = gen::frame(Vec3::Z, b.wall.n3(s)) * gen::q_x();
                o.add("metal", place(bar, q, b.wall.at(s, zt, 0.014)));
            }
            for k in &pockets[ties..] {
                let sm = 0.5 * (k.s0 + k.s1);
                o.add(
                    "trim",
                    patch(
                        &b.wall,
                        k.s0 + 0.004,
                        k.s1 - 0.004,
                        k.z0 + 0.004,
                        k.z1 - 0.004,
                        0.008,
                        0.006,
                        0.02,
                        &[],
                    ),
                );
                for ds in [-0.028f32, 0.028] {
                    let s = sm + ds;
                    let q = b.wall.onto(s);
                    let p = b.wall.at(s, zl, 0.006);
                    o.add(
                        "trim",
                        place(gen::ring(0.015, 0.02, -0.004, 0.005, 20), q, p),
                    );
                    let mut lens = gen::lathe(
                        &[
                            (0.0, -0.004),
                            (0.016, -0.004),
                            (0.016, 0.001),
                            (0.011, 0.0035),
                            (0.0, 0.0045),
                        ],
                        20,
                    );
                    smooth::smooth_normals(&mut lens);
                    o.add("lens", place(lens, q, p));
                }
            }
            // What shows in the gap under the engine cover.
            let core = round_cuts(
                &clip_box(
                    &self.plan(&l, step + 0.022),
                    (None, Some(l.xe - g2 - 0.02)),
                    (None, None),
                ),
                0.03,
            );
            o.add("gap", block(&core, l.hcw - 0.02, l.hcw + bg + 0.02, 0.002));
        }
        // Underframe: a dark web set in under the covers, a flange proud
        // of it at the bottom; then the gap fillers.
        let web = self.plan(&l, 0.018);
        if let Some(p) = pocket {
            // Low under the pocket, full height behind and beside it.
            o.add("metal", block(&web, l.zb - 0.012, l.zb + 0.016, 0.003));
            for (x, y) in [
                ((None, Some(p.x0)), (None, None)),
                ((Some(p.x0 - 0.01), None), (Some(p.y1), None)),
            ] {
                let c = clip_box(&web, x, y);
                o.add("metal", block(&c, l.zb - 0.01, l.zc + 0.02, 0.003));
            }
            // The cover's skirts round it: outer side, front beside the
            // opening, and the solid part behind.
            for (x, y) in [
                ((None, Some(p.x0)), (None, None)),
                ((None, None), (None, Some(-l.hw + 0.03))),
                ((Some(l.front - 0.03), None), (None, Some(p.y0))),
            ] {
                let own = (Some(l.xe + g2), None);
                let c = clip_box(&clip_box(&plan0, own, (None, Some(l.yt - g2))), x, y);
                if c.len() >= 3 {
                    o.add("paint", block(&c, l.zc, p.z1 - 0.007, 0.004));
                }
            }
            // The strip of floor frame over it.
            let c = clip_box(
                &self.plan(&l, 0.004),
                (Some(l.xs + g2), None),
                (Some(l.yt - 0.02), Some(p.y1 + 0.004)),
            );
            o.add("metal", block(&c, p.z1 + 0.004, l.hf - 0.002, 0.004));
            let c = clip_box(
                &self.plan(&l, 0.03),
                (Some(p.x0 - 0.01), Some(l.xs + g2 + 0.01)),
                (Some(l.yt - 0.02), Some(p.y1 + 0.004)),
            );
            o.add("metal", block(&c, p.z1 + 0.004, l.hf - 0.004, 0.002));
            // The clevis its base is pinned in, off the pocket's back wall.
            let (b, r) = (p.base, 0.05);
            for z in [b.z - 0.046, b.z + 0.034] {
                let mut ol = vec![
                    Vec2::new(p.x0 - 0.01, b.y - 1.3 * r),
                    Vec2::new(b.x, b.y - r),
                ];
                for k in 1..12 {
                    let a = -FRAC_PI_2 + PI * k as f32 / 12.0;
                    ol.push(b.truncate() + Vec2::from_angle(a) * r);
                }
                ol.push(Vec2::new(b.x, b.y + r));
                ol.push(Vec2::new(p.x0 - 0.01, b.y + 1.3 * r));
                o.add("metal", gen::bevel_prism(&ol, z, z + 0.012, 0.002, 0.002));
            }
        } else {
            o.add("metal", block(&web, l.zb - 0.012, l.zc + 0.02, 0.003));
        }
        if l.zc - l.zb > 0.03 {
            o.add(
                "metal",
                block(&self.plan(&l, 0.003), l.zb - 0.012, l.zb + 0.012, 0.004),
            );
        }
        let deep = self.plan(&l, 0.022);
        let mut filler = |x: (f32, f32), y: (f32, f32), top: f32| {
            let c = clip_box(&deep, (Some(x.0), Some(x.1)), (Some(y.0), Some(y.1)));
            if c.len() >= 3 && top > l.zb + 0.03 {
                o.add("gap", block(&c, l.zb + 0.004, top, 0.0));
            }
        };
        let e = 0.004;
        let low = |a: f32, b: f32| a.min(b) - l.sh - 0.012;
        // Engine cover | tower, seat base.
        filler(
            (l.xe - g2 - e, l.xe + g2 + e),
            (-l.hw, l.yt),
            low(l.h, l.ht),
        );
        filler((l.xe - g2 - e, l.xe + g2 + e), (ylo, l.hw), low(l.h, l.hs));
        // Seat base | floor sill.
        filler((l.xs - g2 - e, l.xs + g2 + e), (ylo, l.hw), l.hf - 0.03);
        if slot {
            // The trough's floor: frame showing between tower and bay.
            filler((l.xe + g2, l.front), (l.yt - e, l.yo + e), l.zb + 0.05);
        } else {
            filler(
                (l.xe + g2, l.xs),
                (l.yt - g2 - e, l.yt + g2 + e),
                low(l.ht, l.hs),
            );
            if pocket.is_none() {
                filler(
                    (l.xs - g2, l.front),
                    (l.yt - g2 - e, l.yt + g2 + e),
                    l.hf - 0.03,
                );
            }
        }
        if let Some(x) = self.tower_split {
            let x = x as f32;
            filler((x - g2 - e, x + g2 + e), (-l.hw, l.yt), l.ht - l.sh - 0.012);
        }
        if step_on {
            let so = rrect(
                step_x - 0.14,
                step_x + 0.14,
                l.hw - 0.03,
                l.hw + 0.09,
                0.018,
            );
            o.add("floor", block(&so, l.zc - 0.012, l.zc + 0.004, 0.002));
            let face = clip_box(&so, (None, None), (Some(l.hw + 0.004), None));
            o.add(
                "floor",
                tread(&face, l.zc + 0.004, FloorPattern::Studs, 0.002),
            );
        }
        // Floor plate with its tread.
        let fo = round_cuts(
            &clip_box(
                &self.plan(&l, 0.03),
                (Some(l.xs + g2 + 0.03), None),
                (Some(ylo + 0.03), None),
            ),
            0.02,
        );
        if fo.len() >= 3 {
            o.add("floor", block(&fo, l.hf - 0.003, plate_top, 0.0015));
            o.add("floor", tread(&fo, plate_top, self.floor_pattern, 0.012));
        }
        // Tower top: filler cap, and a tread plate at the front.
        let tbl = last;
        o.detail(
            Detail::FillerCap(gen::FillerCap { diameter: 0.085 }),
            &[("neck", "metal"), ("cap", "trim")],
            Quat::IDENTITY,
            tb[0].1.on_top(txy) - Vec3::Z * 0.001,
        );
        let tp = round_cuts(
            &clip_box(
                &self.plan(&l, l.sh + 0.035),
                (Some((l.front - 0.42).max(l.xe + 0.42)), None),
                (None, Some(l.yt - g2 - l.sh - 0.035)),
            ),
            0.02,
        );
        if tp.len() >= 3 && inside_by(&tp, centroid(&tp)) > 0.05 {
            let z = tp.iter().map(|c| tbl.top_z(c.p)).fold(f32::MAX, f32::min);
            let zt = tbl.top_z(centroid(&tp)) + 0.004;
            o.add("floor", block(&tp, z - 0.004, zt, 0.0015));
            o.add("floor", tread(&tp, zt, FloorPattern::Studs, 0.01));
        }
        // Slew ring skirt with its bolt circle.
        let rs = self.skirt_radius as f32;
        o.add(
            "metal",
            gen::lathe(
                &[
                    (0.0, -0.004),
                    (rs - 0.004, -0.004),
                    (rs, 0.0),
                    (rs, l.zb * 0.45),
                    (rs - 0.012, l.zb * 0.45 + 0.004),
                    (rs - 0.012, l.zb - 0.004),
                    (0.0, l.zb - 0.004),
                ],
                72,
            ),
        );
        // Swing bracket hinge plates.
        if self.swing_mount {
            let t = 0.035;
            let back = l.front - 0.12;
            for (za, zb2) in [(sz0, sz0 + t), (sz1 - t, sz1)] {
                let mut ol: Vec<Vec2> = vec![Vec2::new(back, sy - 0.09)];
                for k in 0..=16 {
                    let a = -FRAC_PI_2 + PI * k as f32 / 16.0;
                    ol.push(Vec2::new(sx, sy) + Vec2::from_angle(a) * 0.09);
                }
                ol.push(Vec2::new(back, sy + 0.09));
                o.add("metal", gen::bevel_prism(&ol, za, zb2, 0.004, 0.004));
            }
            // Bosses on the outer faces, bored for the pin.
            o.add(
                "metal",
                gen::at(
                    gen::ring(0.03, 0.058, sz1 - 0.002, sz1 + 0.012, 28),
                    Vec3::new(sx, sy, 0.0),
                ),
            );
            o.add(
                "metal",
                gen::at(
                    gen::ring(0.03, 0.058, sz0 - 0.012, sz0 + 0.002, 28),
                    Vec3::new(sx, sy, 0.0),
                ),
            );
        }
        if self.operator_side == Side::Right {
            o.mirror_y();
        }
        (o, anchors(an))
    }
}

pub(crate) fn house_shell(h: &HouseShell) -> Vec<(String, MeshData)> {
    h.make(true).0 .0
}

// ---------------------------------------------------------------------------
// Tubes

/// A polyline with each inner corner bent to radius `r` (less where the
/// legs are short).
pub(crate) fn bend_path(pts: &[Vec3], r: f32) -> Vec<Vec3> {
    let n = pts.len();
    let mut out = vec![pts[0]];
    for i in 1..n - 1 {
        let (a, c, b) = (pts[i - 1], pts[i], pts[i + 1]);
        let (u, v) = ((a - c).normalize_or_zero(), (b - c).normalize_or_zero());
        let th = u.dot(v).clamp(-1.0, 1.0).acos();
        if !(0.02..=PI - 0.02).contains(&th) {
            out.push(c);
            continue;
        }
        let t = (r / (th * 0.5).tan())
            .min(0.47 * c.distance(a))
            .min(0.47 * c.distance(b));
        let rr = t * (th * 0.5).tan();
        let centre = c + (u + v).normalize() * (rr / (th * 0.5).sin());
        let (a1, a2) = (c + u * t - centre, c + v * t - centre);
        let axis = a1.cross(a2).normalize_or(Vec3::Z);
        let ang = a1.angle_between(a2);
        let steps = arc_steps(rr, ang).clamp(4, 24);
        for k in 0..=steps {
            out.push(centre + Quat::from_axis_angle(axis, ang * k as f32 / steps as f32) * a1);
        }
    }
    out.push(pts[n - 1]);
    out
}

pub(crate) fn tube(path: &[Vec3], r: f32, segs: usize) -> MeshData {
    gen::sweep_r(path, &vec![r; path.len()], segs)
}

/// A point on a polyline at height z (first crossing), for mounts on posts.
fn at_height(path: &[Vec3], z: f32) -> Vec3 {
    for w in path.windows(2) {
        let (a, b) = (w[0], w[1]);
        if (a.z - z) * (b.z - z) <= 0.0 && (a.z - b.z).abs() > 1e-6 {
            return a.lerp(b, (z - a.z) / (b.z - a.z));
        }
    }
    path[0]
}

/// A plain disc about Z with its top edge chamfered: bolt heads, small
/// bosses (a third of the triangles of a rounded one).
fn puck(r: f32, z0: f32, z1: f32, c: f32, segs: usize) -> MeshData {
    gen::lathe(
        &[(0.0, z0), (r, z0), (r, z1 - c), (r - c, z1), (0.0, z1)],
        segs,
    )
}

fn sphere(r: f32, segs: usize) -> MeshData {
    let n = (segs / 2).max(4);
    let prof: Vec<(f32, f32)> = (0..=n)
        .map(|k| {
            let a = -FRAC_PI_2 + PI * k as f32 / n as f32;
            (r * a.cos().max(0.0), r * a.sin())
        })
        .collect();
    gen::lathe(&prof, segs)
}

// ---------------------------------------------------------------------------
// canopy

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum CanopyStyle {
    #[default]
    FourPost,
    TwoPost,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum HandleSide {
    None,
    #[default]
    Left,
    Right,
    Both,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Canopy {
    pub style: CanopyStyle,
    // Between the front post centres.
    pub width: f64,
    // Between the rear post centres (default: width).
    pub rear_width: Option<f64>,
    // Front feet to rear feet.
    pub depth: f64,
    // Floor (front feet) to the top of the roof.
    pub height: f64,
    // Rear feet stand this much higher than the front feet.
    pub rear_rise: f64,
    pub post_diameter: f64,
    // The front posts lean back by this.
    pub post_lean_deg: f64,
    pub roof_overhang: f64,
    pub roof_thickness: f64,
    pub roof_crown: f64,
    // A bar across the front posts.
    pub guard_bar: bool,
    // Bolts per foot (2 or 4).
    pub foot_bolts: usize,
    // Twin-LED work lights under the roof's front edge (0 or 2).
    pub lights: usize,
    // Mirrors on stalks from the front posts (0, 1 = left only, 2).
    pub mirrors: usize,
    // Stalk length, outward and forward.
    pub mirror_reach: f64,
    // Mirror glass width and height.
    pub mirror_size: [f64; 2],
    // A grab handle on the outside of a front post.
    pub grab_handle: HandleSide,
}

impl Default for Canopy {
    fn default() -> Self {
        Self {
            style: CanopyStyle::FourPost,
            width: 0.96,
            rear_width: None,
            depth: 1.05,
            height: 1.62,
            rear_rise: 0.0,
            post_diameter: 0.06,
            post_lean_deg: 6.0,
            roof_overhang: 0.07,
            roof_thickness: 0.06,
            roof_crown: 0.015,
            guard_bar: false,
            foot_bolts: 4,
            lights: 2,
            mirrors: 2,
            mirror_reach: 0.3,
            mirror_size: [0.11, 0.17],
            grab_handle: HandleSide::Left,
        }
    }
}

struct CanopyLay {
    /// Left hoop's centre line corners (foot, top front, top rear, foot).
    hoop: Vec<Vec3>,
    r: f32,
    bend: f32,
    zrail: f32,
    roof_z0: f32,
    roof_z1: f32,
    roof_x: (f32, f32),
    roof_hy: f32,
}

impl Canopy {
    pub fn check(&self) -> Result<(), String> {
        within("width", self.width, 0.5, 2.5)?;
        if let Some(w) = self.rear_width {
            within("rear_width", w, 0.3, 2.5)?;
        }
        within("depth", self.depth, 0.4, 2.5)?;
        within("post_diameter", self.post_diameter, 0.03, 0.14)?;
        within("rear_rise", self.rear_rise, 0.0, 1.2)?;
        within("height", self.height, self.rear_rise + 0.6, 3.0)?;
        within("post_lean_deg", self.post_lean_deg, 0.0, 20.0)?;
        within("roof_overhang", self.roof_overhang, 0.0, 0.4)?;
        within("roof_thickness", self.roof_thickness, 0.02, 0.15)?;
        within("roof_crown", self.roof_crown, 0.0, 0.08)?;
        if self.foot_bolts != 2 && self.foot_bolts != 4 {
            return Err("foot_bolts must be 2 or 4".into());
        }
        if self.lights != 0 && self.lights != 2 {
            return Err("lights must be 0 or 2".into());
        }
        count("mirrors", self.mirrors, 0, 2)?;
        within("mirror_reach", self.mirror_reach, 0.12, 0.6)?;
        within("mirror_size width", self.mirror_size[0], 0.06, 0.3)?;
        within("mirror_size height", self.mirror_size[1], 0.08, 0.4)?;
        Ok(())
    }

    fn lay(&self) -> CanopyLay {
        let (d, h) = (self.depth as f32, self.height as f32);
        let r = 0.5 * self.post_diameter as f32;
        let (yf, yr) = (
            0.5 * self.width as f32,
            0.5 * self.rear_width.unwrap_or(self.width) as f32,
        );
        let roof_z1 = h - self.roof_crown as f32 - ROOF_STEP;
        let roof_z0 = roof_z1 - self.roof_thickness as f32;
        let zrail = roof_z0 - 0.012 - r;
        let lean = (self.post_lean_deg as f32).to_radians().tan();
        let rise = self.rear_rise as f32;
        let bend = (3.2 * r).min(0.3 * d);
        let hoop = match self.style {
            CanopyStyle::FourPost => vec![
                Vec3::new(0.5 * d, yf, 0.004),
                Vec3::new(0.5 * d - lean * zrail, yf, zrail),
                Vec3::new(-0.5 * d, yr, zrail),
                Vec3::new(-0.5 * d, yr, rise + 0.004),
            ],
            CanopyStyle::TwoPost => vec![
                Vec3::new(0.5 * d, yf, zrail),
                Vec3::new(-0.5 * d + lean * (zrail - rise), yr, zrail),
                Vec3::new(-0.5 * d, yr, rise + 0.004),
            ],
        };
        let oh = self.roof_overhang as f32;
        let xf = match self.style {
            CanopyStyle::FourPost => hoop[1].x + r + oh,
            CanopyStyle::TwoPost => 0.5 * d + r + oh,
        };
        CanopyLay {
            hoop,
            r,
            bend,
            zrail,
            roof_z0,
            roof_z1,
            roof_x: (-0.5 * d - r - oh, xf),
            roof_hy: yf.max(yr) + r + oh,
        }
    }

    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        let l = self.lay();
        let (d, rise) = (self.depth as f32, self.rear_rise as f32);
        let (yf, yr) = (
            0.5 * self.width as f32,
            0.5 * self.rear_width.unwrap_or(self.width) as f32,
        );
        let mut a: Vec<(&'static str, Vec3)> = Vec::new();
        if self.style == CanopyStyle::FourPost {
            a.push(("foot_fl", Vec3::new(0.5 * d, yf, 0.0)));
            a.push(("foot_fr", Vec3::new(0.5 * d, -yf, 0.0)));
        }
        a.push(("foot_rl", Vec3::new(-0.5 * d, yr, rise)));
        a.push(("foot_rr", Vec3::new(-0.5 * d, -yr, rise)));
        a.push((
            "roof_centre",
            Vec3::new(
                0.5 * (l.roof_x.0 + l.roof_x.1),
                0.0,
                l.roof_z1 + self.roof_crown as f32 + ROOF_STEP,
            ),
        ));
        let lx = l.roof_x.1 - 0.5 * self.roof_thickness as f32 - 0.05;
        let zl = l.roof_z0 - LINER;
        a.push(("light_l", Vec3::new(lx, 0.6 * yf, zl)));
        a.push(("light_r", Vec3::new(lx, -0.6 * yf, zl)));
        a.push((
            "rear_light",
            Vec3::new(
                l.roof_x.0 + 0.5 * self.roof_thickness as f32 + 0.05,
                0.0,
                zl,
            ),
        ));
        // Mirror mounts: on the outside of the front posts (four post) or
        // of the rail's front end (two post).
        let path = bend_path(&l.hoop, l.bend);
        let m = match self.style {
            CanopyStyle::FourPost => at_height(&path, 0.62 * l.zrail),
            CanopyStyle::TwoPost => Vec3::new(0.5 * d - 0.08, yf, l.zrail),
        };
        a.push(("mirror_l", m + Vec3::Y * l.r));
        a.push(("mirror_r", Vec3::new(m.x, -m.y - l.r, m.z)));
        named(a)
    }
}

/// Height of the raised panel pressed into the canopy roof.
const ROOF_STEP: f32 = 0.014;
/// Depth of the liner under the canopy roof.
const LINER: f32 = 0.014;

/// Built for the left (+Y) side; flips to the right for `sy` < 0.
fn mirror_side(m: &mut MeshData, sy: f32) {
    if sy < 0.0 {
        mirror_y(m);
    }
}

/// A twin-LED work light hanging under a surface at `at` (z down), its
/// lenses toward +X and tipped a little down: base plate, yoke, finned
/// housing, bezel, two lenses.
fn led_light(o: &mut Out, at: Vec3, w: f32) {
    let (bx, bz) = (0.44 * w, 0.48 * w);
    let mut br = gen::at(
        gen::brick(Vec3::new(0.46 * w, 0.62 * w, 0.012), 0.003),
        Vec3::new(0.0, 0.0, -0.003),
    );
    let zc = -(0.009 + 0.12 * w + 0.5 * bz);
    for sy in [1.0f32, -1.0] {
        merge(
            &mut br,
            gen::at(
                gen::brick(
                    Vec3::new(0.2 * w, 0.006, 0.12 * w + 0.5 * bz + 0.006),
                    0.0015,
                ),
                Vec3::new(0.0, sy * (0.5 * w + 0.002), 0.5 * (zc - 0.006)),
            ),
        );
        merge(
            &mut br,
            place(
                puck(0.09 * w, -0.002, 0.005, 0.0015, 10),
                gen::q_y() * Quat::from_rotation_x(if sy > 0.0 { 0.0 } else { PI }),
                Vec3::new(0.0, sy * (0.5 * w + 0.004), zc),
            ),
        );
    }
    // The yoke's ears reach the plate through a bridge.
    merge(
        &mut br,
        gen::at(
            gen::brick(Vec3::new(0.2 * w, w + 0.016, 0.006), 0.0015),
            Vec3::new(0.0, 0.0, -0.011),
        ),
    );
    o.add("foot", gen::at(br, at));
    let q = Quat::from_rotation_y(9f32.to_radians());
    let c = at + Vec3::Z * zc;
    let mut body = smooth::rounded([bx, w, bz], Soft::round(0.07 * w));
    for k in 0..4 {
        let z = (k as f32 - 1.5) * 0.105 * w;
        merge(
            &mut body,
            gen::at(
                gen::brick(Vec3::new(0.1 * w, 0.84 * w, 0.045 * w), 0.008 * w),
                Vec3::new(-0.5 * bx - 0.03 * w, 0.0, z),
            ),
        );
    }
    let rect = |hy: f32, hz: f32, cy: f32| -> Vec<Vec2> {
        smooth::rounded_rect(hy, hz, 0.035 * w, 0.0, 2)
            .iter()
            .map(|p| Vec2::new(p.x + cy, p.y))
            .collect()
    };
    let (ly, lz) = (0.19 * w, 0.15 * w);
    let qp = gen::q_prof_x();
    // Bezel: a frame of bars round the two lenses.
    let xb = 0.5 * bx + 0.002;
    let (ey, ez) = (0.5 * w + 0.003, 0.5 * bz + 0.003);
    for sgn in [1.0f32, -1.0] {
        merge(
            &mut body,
            gen::at(
                gen::brick(Vec3::new(0.012, 2.0 * ey, ez - lz), 0.002),
                Vec3::new(xb, 0.0, sgn * 0.5 * (ez + lz)),
            ),
        );
        let y0 = 0.235 * w + ly;
        merge(
            &mut body,
            gen::at(
                gen::brick(Vec3::new(0.012, ey - y0, 2.0 * ez), 0.002),
                Vec3::new(xb, sgn * 0.5 * (ey + y0), 0.0),
            ),
        );
    }
    merge(
        &mut body,
        gen::at(
            gen::brick(Vec3::new(0.012, 2.0 * (0.235 * w - ly), 2.0 * ez), 0.002),
            Vec3::new(xb, 0.0, 0.0),
        ),
    );
    o.add("foot", place(body, q, c));
    let mut lens = MeshData::default();
    for cy in [0.235 * w, -0.235 * w] {
        merge(
            &mut lens,
            gen::bevel_prism(
                &rect(ly - 0.0015, lz - 0.0015, cy),
                0.5 * bx - 0.004,
                0.5 * bx + 0.004,
                0.0,
                0.0012,
            ),
        );
    }
    o.add("lens", place(lens, q * qp, c));
}

/// A mirror on a stalk from a post: clamp round the post at `post` (axis
/// `dir`, tube radius `r`), stalk outward (side `sy`) and forward, a
/// housing hanging from its end with the glass toward the operator.
fn stalk_mirror(o: &mut Out, post: Vec3, dir: Vec3, r: f32, sy: f32, reach: f32, size: Vec2) {
    let mut foot = place(
        gen::ring(r - 0.003, r + 0.007, -0.022, 0.022, 24),
        Quat::from_rotation_arc(Vec3::Z, dir),
        post,
    );
    let s0 = post + Vec3::Y * (r + 0.002);
    merge(
        &mut foot,
        place(puck(0.016, -0.004, 0.012, 0.003, 12), gen::q_y(), s0),
    );
    let e1 = s0 + Vec3::new(0.5, 0.866, 0.0) * reach;
    let e2 = e1 - Vec3::Z * 0.05;
    let stalk = tube(&bend_path(&[s0, e1, e2], 0.045), 0.008, 10);
    let (gw, gh) = (size.x, size.y);
    let (hw, hh, ht) = (gw + 0.024, gh + 0.024, 0.034);
    let q = Quat::from_rotation_z(20f32.to_radians());
    let hc = e2 - Vec3::Z * (0.5 * hh - 0.012);
    merge(&mut foot, gen::at(sphere(0.014, 10), e2));
    merge(
        &mut foot,
        place(smooth::rounded([ht, hw, hh], Soft::round(0.012)), q, hc),
    );
    let glass = gen::bevel_prism(
        &gen::crect(0.5 * gw, 0.5 * gh, 0.008),
        0.5 * ht - 0.004,
        0.5 * ht + 0.002,
        0.0,
        0.0005,
    );
    let mut glass = place(glass, q * Quat::from_rotation_z(PI) * gen::q_prof_x(), hc);
    let mut stalk = stalk;
    for m in [&mut foot, &mut stalk, &mut glass] {
        mirror_side(m, sy);
    }
    o.add("foot", foot);
    o.add("tube", stalk);
    o.add("glass", glass);
}

pub(crate) fn canopy(c: &Canopy) -> Vec<(String, MeshData)> {
    let l = c.lay();
    let mut o = Out::default();
    let r = l.r;
    let four = c.style == CanopyStyle::FourPost;
    let path = bend_path(&l.hoop, l.bend);
    let hoop = tube(&path, r, 20);
    o.add("tube", hoop.clone());
    o.add("tube", mirrored(hoop));
    // Cross tubes, their ends inside the side tubes.
    let cross = |o: &mut Out, a: Vec3, rr: f32| {
        o.add("tube", tube(&[a, Vec3::new(a.x, -a.y, a.z)], rr, 16));
    };
    let on_rail = |x: f32| -> Vec3 {
        let (a, b) = if four {
            (l.hoop[1], l.hoop[2])
        } else {
            (l.hoop[0], l.hoop[1])
        };
        a.lerp(b, ((x - a.x) / (b.x - a.x)).clamp(0.0, 1.0))
    };
    let (xa, xb) = if four {
        (l.hoop[1].x - l.bend - 0.03, l.hoop[2].x + l.bend + 0.03)
    } else {
        (l.hoop[0].x - r, l.hoop[1].x + l.bend + 0.03)
    };
    cross(&mut o, on_rail(xa), 0.85 * r);
    cross(&mut o, on_rail(xb), 0.85 * r);
    if !four {
        // Plugs in the open rail ends.
        for sy in [1.0f32, -1.0] {
            let e = l.hoop[0];
            o.add(
                "foot",
                place(
                    gen::rcyl(0.8 * r, -0.004, 0.006, 0.003, 16),
                    gen::q_x(),
                    Vec3::new(e.x, sy * e.y, e.z),
                ),
            );
        }
    }
    if c.guard_bar && four {
        let p = at_height(&path, 0.5 * l.zrail);
        cross(&mut o, p, 0.6 * r);
    }
    // Feet: plate, collar, bolts.
    let mut feet: Vec<Vec3> = Vec::new();
    let last = l.hoop[l.hoop.len() - 1];
    if four {
        feet.push(l.hoop[0]);
    }
    feet.push(last);
    for f in feet {
        for sy in [1.0f32, -1.0] {
            let base = Vec3::new(f.x, sy * f.y, f.z - 0.004);
            let (px, py) = (2.0 * r + 0.085, 2.0 * r + 0.05);
            o.add(
                "foot",
                gen::at(
                    gen::bevel_prism(
                        &gen::crect(0.5 * px, 0.5 * py, 0.012),
                        -0.003,
                        0.011,
                        0.0,
                        0.003,
                    ),
                    base,
                ),
            );
            o.add(
                "foot",
                gen::at(gen::ring(r - 0.004, r + 0.009, 0.006, 0.04, 24), base),
            );
            let bolt = gen::fastener(0.012, gen::BoltStyle::Hex, false);
            let spots: Vec<Vec2> = if c.foot_bolts == 4 {
                vec![
                    Vec2::new(1.0, 1.0),
                    Vec2::new(1.0, -1.0),
                    Vec2::new(-1.0, 1.0),
                    Vec2::new(-1.0, -1.0),
                ]
            } else {
                vec![Vec2::new(1.0, 0.0), Vec2::new(-1.0, 0.0)]
            };
            for s in spots {
                let at = base + Vec3::new(s.x * (0.5 * px - 0.02), s.y * (0.5 * py - 0.018), 0.011);
                for (_, m) in &bolt {
                    o.add("bolt", gen::at(m.clone(), at));
                }
            }
        }
    }
    // Work lights under the roof's front edge, just inboard of the posts.
    if c.lights == 2 {
        let lw = 0.1f32;
        let x = l.roof_x.1 - 0.5 * c.roof_thickness as f32 - 0.05;
        let y = (l.hoop[0].y - r - 0.014 - 0.5 * lw).max(0.5 * lw + 0.01);
        for sy in [1.0f32, -1.0] {
            led_light(&mut o, Vec3::new(x, sy * y, l.roof_z0 - LINER), lw);
        }
    }
    // Mirrors on stalks and a grab handle, on the front posts (four post)
    // or the rail's front end (two post).
    let (post, dir) = if four {
        (
            at_height(&path, 0.8 * l.zrail),
            (l.hoop[1] - l.hoop[0]).normalize(),
        )
    } else {
        (Vec3::new(l.hoop[0].x - 0.2, l.hoop[0].y, l.zrail), Vec3::X)
    };
    for (k, sy) in [1.0f32, -1.0].into_iter().enumerate() {
        if k < c.mirrors {
            stalk_mirror(
                &mut o,
                post,
                dir,
                r,
                sy,
                c.mirror_reach as f32,
                Vec2::new(c.mirror_size[0] as f32, c.mirror_size[1] as f32),
            );
        }
        let want = match c.grab_handle {
            HandleSide::None => false,
            HandleSide::Left => sy > 0.0,
            HandleSide::Right => sy < 0.0,
            HandleSide::Both => true,
        };
        if want && four {
            let (a, b) = (
                at_height(&path, 0.34 * l.zrail),
                at_height(&path, 0.56 * l.zrail),
            );
            let out = Vec3::Y * sy;
            let hp = bend_path(
                &[
                    a + out * (r - 0.004),
                    a + out * (r + 0.065),
                    b + out * (r + 0.065),
                    b + out * (r - 0.004),
                ],
                0.03,
            );
            let mut h = tube(&hp, 0.011, 12);
            mirror_side(&mut h, sy);
            o.add("tube", h);
            for p in [a, b] {
                let mut f = place(
                    puck(0.019, -0.003, 0.007, 0.002, 14),
                    gen::q_y(),
                    Vec3::new(p.x, p.y + r, p.z),
                );
                mirror_side(&mut f, sy);
                o.add("foot", f);
            }
        }
    }
    // Roof: a moulded slab with a rolled edge and a drip rail under it.
    let rc = (0.17f32).min(0.34 * l.roof_hy);
    let roof = Slab {
        top_r: 0.7 * c.roof_thickness as f32,
        bot_r: 0.26 * c.roof_thickness as f32,
        crown: c.roof_crown as f32,
        ..Slab::new(
            rrect(l.roof_x.0, l.roof_x.1, -l.roof_hy, l.roof_hy, rc),
            l.roof_z0,
            l.roof_z1,
        )
    };
    let (rm, rb) = roof.build(&[]);
    o.add("roof", rm);
    // A raised panel pressed into it, with two swages along each side.
    let (rx0, rx1, rhy) = (l.roof_x.0 + 0.1, l.roof_x.1 - 0.1, l.roof_hy - 0.1);
    if rx1 - rx0 > 0.3 && rhy > 0.12 {
        let raised = |x0: f32, x1: f32, y0: f32, y1: f32, z0: f32, z1: f32, rr: f32| {
            Slab {
                top_r: 0.013,
                bot_r: 0.002,
                crown: c.roof_crown as f32 * 0.6,
                ..Slab::new(rrect(x0, x1, y0, y1, rr), z0, z1)
            }
            .build(&[])
            .0
        };
        let zt = l.roof_z1 + c.roof_crown as f32 * 0.4 + ROOF_STEP;
        let in_y = 0.62 * rhy;
        o.add(
            "roof",
            raised(rx0, rx1, -in_y, in_y, l.roof_z1 - 0.01, zt, 0.6 * rc),
        );
        for sy in [1.0f32, -1.0] {
            let (a, b) = (sy * (in_y + 0.05), sy * (rhy + 0.012));
            o.add(
                "roof",
                raised(
                    rx0 + 0.04,
                    rx1 - 0.04,
                    a.min(b),
                    a.max(b),
                    l.roof_z1 - 0.01,
                    l.roof_z1 + 0.007,
                    0.03,
                ),
            );
        }
    }
    // A liner under it, set in from the rim: the edge reads as two steps.
    let li = 0.4 * c.roof_thickness as f32 + 0.012;
    o.add(
        "roof",
        block(
            &rrect(
                l.roof_x.0 + li,
                l.roof_x.1 - li,
                -l.roof_hy + li,
                l.roof_hy - li,
                (rc - li).max(0.02),
            ),
            l.roof_z0 - LINER,
            l.roof_z0 + 0.01,
            0.005,
        ),
    );
    let zr = l.roof_z0 + 0.3 * c.roof_thickness as f32 + 0.004;
    let rail: Vec<Vec3> = rb
        .wall
        .cols
        .iter()
        .map(|k| (k.p + k.n * 0.002).extend(zr))
        .collect();
    o.add("roof", smooth::sweep(&rail, true, 0.006, 8));
    // Pads between the rails and the roof.
    let pads = if four {
        vec![xa - 0.09, xb + 0.09]
    } else {
        vec![xa - 0.12, xb + 0.09]
    };
    for x in pads {
        let p = on_rail(x);
        for sy in [1.0f32, -1.0] {
            o.add(
                "foot",
                gen::at(
                    gen::brick(Vec3::new(0.09, 1.5 * r, r + 0.018), 0.004),
                    Vec3::new(p.x, sy * p.y, p.z + 0.5 * (r + 0.018) - 0.001),
                ),
            );
        }
    }
    o.0
}

// ---------------------------------------------------------------------------
// operator_station

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct OperatorStation {
    pub seat_width: f64,
    // Cushion top above the seat mount.
    pub seat_height: f64,
    pub back_height: f64,
    pub headrest: bool,
    // A rubber boot round the suspension under the seat.
    pub suspension: bool,
    pub console_length: f64,
    pub console_width: f64,
    // The floor is this far below the seat mount.
    pub floor_drop: f64,
    // x of the travel levers.
    pub lever_reach: f64,
    // Travel levers in front of the seat (0 to 4).
    pub travel_levers: usize,
    // Grip height above the floor.
    pub lever_height: f64,
    pub pedals: bool,
    pub blade_lever: bool,
    pub throttle: bool,
    pub display: bool,
    pub display_side: Side,
    // Pilot hoses from the consoles down to the seat mount.
    pub hoses: bool,
    // Floor mat length and width; 0 = none.
    pub mat: [f64; 2],
    // Padded armrests on arms from the seat back.
    pub armrests: bool,
    // The red pilot cut-off lever on a console's outer side.
    pub safety_lever: HandleSide,
    // A lap belt across the cushion, with its reel and buckle.
    pub belt: bool,
    // The box the seat stands on, down to the floor.
    pub plinth: bool,
}

impl Default for OperatorStation {
    fn default() -> Self {
        Self {
            seat_width: 0.48,
            seat_height: 0.22,
            back_height: 0.55,
            headrest: true,
            suspension: true,
            console_length: 0.55,
            console_width: 0.16,
            floor_drop: 0.25,
            lever_reach: 0.52,
            travel_levers: 2,
            lever_height: 0.52,
            pedals: true,
            blade_lever: true,
            throttle: true,
            display: true,
            display_side: Side::Right,
            hoses: true,
            mat: [0.5, 0.6],
            armrests: true,
            safety_lever: HandleSide::Left,
            belt: true,
            plinth: false,
        }
    }
}

struct StationLay {
    w: f32,
    hs: f32,
    /// Console centre y, top z, front x, rear x.
    cy: f32,
    ctop: f32,
    cx1: f32,
    cx0: f32,
    zf: f32,
    xl: f32,
    joy: f32,
}

impl OperatorStation {
    pub fn check(&self) -> Result<(), String> {
        within("seat_width", self.seat_width, 0.38, 0.7)?;
        within("seat_height", self.seat_height, 0.16, 0.6)?;
        within("back_height", self.back_height, 0.3, 0.9)?;
        within("console_length", self.console_length, 0.3, 0.9)?;
        within("console_width", self.console_width, 0.09, 0.25)?;
        within("floor_drop", self.floor_drop, 0.0, 0.8)?;
        within("lever_reach", self.lever_reach, 0.4, 1.2)?;
        count("travel_levers", self.travel_levers, 0, 4)?;
        within("lever_height", self.lever_height, 0.3, 0.9)?;
        for v in self.mat {
            if v != 0.0 {
                within("mat", v, 0.2, 2.0)?;
            }
        }
        Ok(())
    }

    fn lay(&self) -> StationLay {
        let w = self.seat_width as f32;
        let hs = self.seat_height as f32;
        let cw = self.console_width as f32;
        StationLay {
            w,
            hs,
            cy: 0.5 * w + 0.035 + 0.5 * cw,
            ctop: hs + 0.16,
            cx0: -0.14,
            cx1: -0.14 + self.console_length as f32,
            zf: -(self.floor_drop as f32),
            xl: self.lever_reach as f32,
            joy: 0.16,
        }
    }

    fn lever_y(&self, i: usize) -> f32 {
        let n = self.travel_levers as f32;
        (i as f32 - 0.5 * (n - 1.0)) * 0.13
    }

    /// Centre line of travel lever `i` (floor pivot to grip end).
    fn lever_path(&self, i: usize) -> Vec<Vec3> {
        let l = self.lay();
        let y = self.lever_y(i);
        let h = self.lever_height as f32;
        vec![
            Vec3::new(l.xl, y, l.zf + 0.012),
            Vec3::new(l.xl + 0.075, y, l.zf + 0.42 * h),
            Vec3::new(l.xl - 0.03, y, l.zf + h),
        ]
    }

    fn blade_knob(&self) -> Vec3 {
        let l = self.lay();
        let cw = self.console_width as f32;
        Vec3::new(l.cx1 - 0.24, -(l.cy + 0.5 * cw + 0.045), l.ctop + 0.1)
    }

    /// The safety lever's pivot and grip end on the left console (mirror
    /// y for the right).
    fn safety_at(&self) -> (Vec3, Vec3) {
        let l = self.lay();
        let cw = self.console_width as f32;
        let p = Vec3::new(l.cx1 - 0.14, l.cy + 0.5 * cw + 0.011, l.ctop - 0.078);
        let a = 38f32.to_radians();
        (p, p + Vec3::new(a.cos(), 0.0, a.sin()) * 0.19)
    }

    fn throttle_knob(&self) -> Vec3 {
        let l = self.lay();
        Vec3::new(l.cx1 - 0.2, -l.cy + 0.03, l.ctop + 0.062)
    }

    /// The display's foot (on the end of an arm from the console's nose)
    /// and its post height.
    fn display_at(&self) -> (Vec3, f32) {
        let l = self.lay();
        let sy = match self.display_side {
            Side::Left => 1.0,
            Side::Right => -1.0,
        };
        (Vec3::new(l.cx1 + 0.085, sy * l.cy, l.ctop + 0.15), 0.11)
    }

    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        let l = self.lay();
        let mut a: Vec<(&'static str, Vec3)> = vec![
            ("seat_reference", Vec3::new(0.0, 0.0, l.hs)),
            ("eye", Vec3::new(0.0, 0.0, l.hs + 0.75)),
            (
                "joystick_l",
                Vec3::new(l.cx1 - 0.075, l.cy, l.ctop + 0.8 * l.joy),
            ),
            (
                "joystick_r",
                Vec3::new(l.cx1 - 0.075, -l.cy, l.ctop + 0.8 * l.joy),
            ),
        ];
        const NAMES: [&str; 4] = ["travel_r", "travel_l", "travel_3", "travel_4"];
        let n = self.travel_levers;
        for i in 0..n {
            let p = self.lever_path(i);
            // Lowest y first: with two levers that is the right one.
            let name = if n == 2 {
                NAMES[i]
            } else {
                ["travel_1", "travel_2", "travel_3", "travel_4"][i]
            };
            a.push((name, p[2] - (p[2] - p[1]).normalize() * 0.05));
        }
        if self.blade_lever {
            a.push(("blade", self.blade_knob()));
        }
        if self.throttle {
            a.push(("throttle", self.throttle_knob()));
        }
        if self.display {
            let (p, post) = self.display_at();
            a.push(("display", p + Vec3::new(-0.03, 0.0, post)));
        }
        let (_, grip) = self.safety_at();
        match self.safety_lever {
            HandleSide::None => {}
            HandleSide::Right => a.push(("safety_lever", grip * Vec3::new(1.0, -1.0, 1.0))),
            _ => a.push(("safety_lever", grip)),
        }
        named(a)
    }
}

/// The seat: rails, suspension, pan, a cushion and backrest with bolsters
/// and ribbed panels, a headrest. Faces +X, stands on z = 0, cushion top
/// at `hs`, centred on the origin.
/// A moulded upholstery pad, `l` (X) by `w` (Y) by `t`, face up: rounded
/// all over, raised bolsters down both sides, a hollow between them with
/// `channels` stitched seams across, the front `roll` of it rolling down.
pub(crate) fn cushion_pad(l: f32, w: f32, t: f32, channels: usize, roll: f32) -> MeshData {
    let mut m = smooth::rounded(
        [l, w, t],
        Soft {
            radius: 0.036f32.min(0.42 * t),
            crown: 1e-4,
            bulge: 0.004,
            step: 0.025,
        },
    );
    let (hl, hw, ht) = (0.5 * l, 0.5 * w, 0.5 * t);
    let ease = |a: f32, b: f32, x: f32| {
        let u = ((x - a) / (b - a)).clamp(0.0, 1.0);
        u * u * (3.0 - 2.0 * u)
    };
    let pitch = (1.62 * hl) / channels as f32;
    for p in &mut m.positions {
        let (x, y) = (p[0], p[1].abs());
        let k = ease(0.0, ht, p[2]);
        if k <= 0.0 {
            continue;
        }
        let bolster = 0.02 * ease(0.52 * hw, 0.74 * hw, y) * (1.0 - ease(0.9 * hw, hw, y));
        let inside = 1.0 - ease(0.54 * hw, 0.64 * hw, y);
        // Seams: sharp valleys between puffed rolls.
        let u = ((x + 0.84 * hl) / pitch).rem_euclid(1.0);
        let on = ease(-0.92 * hl, -0.84 * hl, x) * (1.0 - ease(0.76 * hl, 0.84 * hl, x));
        let puff = (PI * u).sin().abs().sqrt() - 0.55;
        let seam = -0.007 * (-((y - 0.62 * hw) / 0.012).powi(2)).exp();
        let front = -0.24 * t * ease(1.0 - 2.0 * roll, 1.0, x / hl).powi(2);
        p[2] += k * (bolster + inside * (on * 0.011 * puff - 0.006) + seam + front);
    }
    smooth::smooth_normals(&mut m);
    m
}

/// A lap belt lying across a seat `w` wide whose cushion's top is at `hs`:
/// webbing from the reel on the right over the bolsters to the buckle on
/// its stalk on the left, both bolted to the seat's frame.
/// `pan`: top of the seat's pan they stand on (none: hung on its side).
pub(crate) fn lap_belt(o: &mut impl Sink, w: f32, hs: f32, x: f32, pan: Option<f32>) {
    let low = pan.map_or(hs - 0.147, |p| p - 0.002);
    let hw = 0.5 * w;
    let lie = |y: f32| {
        let t = (y.abs() / hw).min(1.0);
        let up = ((t - 0.5) / 0.26).clamp(0.0, 1.0);
        let over = ((t - 0.86) / 0.14).clamp(0.0, 1.0);
        hs + 0.0085 + 0.02 * up * up * (3.0 - 2.0 * up) - 0.034 * over * over
    };
    let mut path = vec![Vec2::new(-hw - 0.019, low + 0.066)];
    for k in 0..=26 {
        let y = -hw - 0.012 + (2.0 * hw + 0.024) * k as f32 / 26.0;
        path.push(Vec2::new(y, lie(y)));
    }
    let end = path[path.len() - 1];
    path.push(Vec2::new(hw + 0.02, hs - 0.055));
    let strip = crate::kit::band(&path, 0.0028);
    let mut b = gen::Out::default();
    crate::kit::across(&mut b, "belt", &strip, &[], (x - 0.024, x + 0.024));
    let box_at =
        |size: [f32; 3], r: f32, at: Vec3| gen::at(smooth::rounded(size, Soft::round(r)), at);
    // Reel in its housing; buckle with a red button; both on steel tabs.
    b.add(
        "buckle",
        box_at(
            [0.07, 0.034, 0.072],
            0.009,
            Vec3::new(x, -hw - 0.021, low + 0.036),
        ),
    );
    b.add(
        "buckle",
        box_at(
            [0.056, 0.022, 0.064],
            0.008,
            Vec3::new(x, end.x.min(hw + 0.02), hs - 0.05),
        ),
    );
    b.add(
        "buckle",
        box_at(
            [0.03, 0.007, hs - 0.06 - low],
            0.003,
            Vec3::new(x, hw + 0.016, 0.5 * (hs - 0.06 + low)),
        ),
    );
    for (role, m) in b.0 {
        o.put(&role, m);
    }
}

/// Anything meshes can be added to under a role.
pub(crate) trait Sink {
    fn put(&mut self, role: &str, m: MeshData);
}

impl Sink for Out {
    fn put(&mut self, role: &str, m: MeshData) {
        self.add(role, m);
    }
}

impl Sink for gen::Out {
    fn put(&mut self, role: &str, m: MeshData) {
        self.add(role, m);
    }
}

fn seat_parts(o: &mut Out, w: f32, hs: f32, hb: f32, headrest: bool, suspension: bool) {
    let ct = 0.085;
    let mut fr = MeshData::default();
    for y in [-0.28 * w, 0.28 * w] {
        merge(
            &mut fr,
            gen::at(
                gen::brick(Vec3::new(0.42, 0.036, 0.026), 0.004),
                Vec3::new(0.0, y, 0.01),
            ),
        );
        // Slide adjuster bar ends.
        merge(
            &mut fr,
            gen::at(
                gen::brick(Vec3::new(0.05, 0.05, 0.016), 0.003),
                Vec3::new(0.2, y, 0.024),
            ),
        );
    }
    let pan_top = hs - ct + 0.012;
    let pan_bot = pan_top - 0.03;
    merge(
        &mut fr,
        gen::at(
            gen::brick(Vec3::new(0.4, 0.74 * w, 0.03), 0.006),
            Vec3::new(0.0, 0.0, 0.035),
        ),
    );
    let (s0, s1) = (0.046, pan_bot + 0.004);
    if suspension && s1 - s0 > 0.03 {
        // A rectangular bellows: rounded pleats, each seated in the next.
        let folds = (((s1 - s0) / 0.024).round() as usize).clamp(2, 8);
        let ph = (s1 - s0) / folds as f32;
        let mut boot = MeshData::default();
        for k in 0..folds {
            let big = k % 2 == 0;
            let (sx, sy) = if big {
                (0.36, 0.7 * w)
            } else {
                (0.33, 0.7 * w - 0.03)
            };
            merge(
                &mut boot,
                gen::at(
                    soft_bar(Vec3::new(sx, sy, ph + 0.008), 0.3 * ph),
                    Vec3::new(0.0, 0.0, s0 + (k as f32 + 0.5) * ph),
                ),
            );
        }
        o.add("boot", boot);
    } else if s1 - s0 > 0.004 {
        merge(
            &mut fr,
            gen::at(
                gen::brick(Vec3::new(0.3, 0.6 * w, s1 - s0 + 0.008), 0.006),
                Vec3::new(0.0, 0.0, 0.5 * (s0 + s1)),
            ),
        );
    }
    merge(
        &mut fr,
        gen::at(
            smooth::rounded([0.46, w + 0.01, 0.03], Soft::round(0.012)),
            Vec3::new(0.01, 0.0, pan_top - 0.015),
        ),
    );
    // Cushion and backrest, each one moulding: rolled front, side
    // bolsters, a hollow seat between them and stitched channels across.
    let cl = 0.48;
    let cx = 0.025;
    let mut cu = gen::at(
        cushion_pad(cl, w, ct, 5, 0.1),
        Vec3::new(cx, 0.0, hs - 0.5 * ct - 0.01),
    );
    let q = Quat::from_rotation_y(-12f32.to_radians());
    let foot = Vec3::new(cx - 0.5 * cl + 0.065, 0.0, hs - 0.035);
    let up = |x: f32, y: f32, z: f32| foot + q * Vec3::new(x, y, z);
    // (The pad's length runs up the back, its face forward.)
    let stand = q * Quat::from_rotation_y(FRAC_PI_2) * Quat::from_rotation_z(PI);
    merge(
        &mut cu,
        place(
            cushion_pad(hb, 0.97 * w, 0.1, 7, 0.16),
            stand,
            up(0.0, 0.0, 0.5 * hb),
        ),
    );
    // Shell behind the backrest, hinge covers at its foot.
    merge(
        &mut fr,
        place(
            smooth::rounded([0.022, 0.88 * w, 0.76 * hb], Soft::round(0.009)),
            q,
            up(-0.054, 0.0, 0.54 * hb),
        ),
    );
    for sy in [1.0f32, -1.0] {
        merge(
            &mut fr,
            place(
                gen::rcyl(0.04, -0.012, 0.012, 0.005, 20),
                gen::q_y(),
                Vec3::new(foot.x + 0.01, sy * (0.5 * w - 0.002), hs - 0.03),
            ),
        );
    }
    if headrest {
        for sy in [1.0f32, -1.0] {
            merge(
                &mut fr,
                place(
                    gen::rcyl(0.006, -0.03, 0.07, 0.002, 10),
                    q,
                    up(0.0, sy * 0.1 * w, hb),
                ),
            );
        }
        merge(
            &mut cu,
            place(
                smooth::rounded([0.075, 0.52 * w, 0.15], Soft::round(0.032)),
                q,
                up(0.01, 0.0, hb + 0.12),
            ),
        );
    }
    o.add("frame", fr);
    o.add("cushion", cu);
}

/// A lighter rubber boot than [`gen::boot`] for the small ones.
fn boot16(r0: f32, r1: f32, h: f32, folds: usize, depth: f32) -> MeshData {
    let steps = folds * 3;
    let profile: Vec<(f32, f32)> = (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let fold = (t * folds as f32 * PI).sin().abs();
            (r0 + (r1 - r0) * t + depth * fold, t * h)
        })
        .collect();
    let mut m = gen::lathe(&profile, 16);
    smooth::smooth_normals(&mut m);
    m
}

/// A console's moulded body under its deck: full depth at the hip, its
/// underside sweeping up to a slim nose, sides swelling a little, every
/// edge round.
fn pod_body(x0: f32, x1: f32, yc: f32, hw: f32, z0: f32, z1: f32) -> MeshData {
    let (nx, nc) = (22usize, 7usize);
    let deep = z1 - z0;
    let slim = (0.26 * deep).max(0.05).min(deep);
    let step = |a: f32, b: f32, t: f32| {
        let u = ((t - a) / (b - a)).clamp(0.0, 1.0);
        u * u * (3.0 - 2.0 * u)
    };
    let mut m = MeshData::default();
    let ring = 4 * (nc + 1);
    for i in 0..=nx {
        let t = i as f32 / nx as f32;
        // Closer stations at both rounded ends.
        let u = 0.5 - 0.5 * (PI * t).cos();
        let x = x0 + (x1 - x0) * u;
        let d = (x - x0).min(x1 - x);
        let round = |r: f32| {
            let k = (d / r).clamp(0.0, 1.0);
            r * (1.0 - (1.0 - (1.0 - k).powi(2)).max(0.0).sqrt())
        };
        let w = hw * (1.0 - 0.14 * step(0.45, 1.0, u)) - round(0.05).min(0.55 * hw);
        let h = deep - (deep - slim) * step(0.3, 0.92, u) - round(0.03).min(0.3 * slim);
        let (zb, zt) = (z1 - h, z1);
        let r = (0.034f32).min(0.45 * h).min(0.6 * w);
        for (q, (sy, sz)) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)]
            .into_iter()
            .enumerate()
        {
            let rr = if sz > 0.0 { 0.008 } else { r };
            for k in 0..=nc {
                let a = FRAC_PI_2 * (q as f32 + k as f32 / nc as f32);
                let z = if sz > 0.0 { zt - rr } else { zb + rr } + rr * a.sin();
                // Sides swell toward the middle of the height.
                let v = ((z - zb) / h.max(1e-3)).clamp(0.0, 1.0);
                let swell = 0.007 * (PI * v).sin();
                let y = sy * (w - rr) + rr * a.cos() + sy * swell;
                m.positions.push([x, yc + y, z]);
            }
        }
    }
    for i in 0..nx {
        for k in 0..ring {
            let (a, b) = ((i * ring + k) as u32, (i * ring + (k + 1) % ring) as u32);
            let (c, d) = (a + ring as u32, b + ring as u32);
            m.indices.extend([a, b, d, a, d, c]);
        }
    }
    for (i, flip) in [(0usize, true), (nx, false)] {
        let base = (i * ring) as u32;
        let mid = (0..ring).fold(Vec3::ZERO, |s, k| {
            s + Vec3::from(m.positions[base as usize + k])
        }) / ring as f32;
        let c = m.positions.len() as u32;
        m.positions.push(mid.into());
        for k in 0..ring {
            let (a, b) = (base + k as u32, base + ((k + 1) % ring) as u32);
            m.indices.extend(if flip { [c, b, a] } else { [c, a, b] });
        }
    }
    m.normals = vec![[0.0; 3]; m.positions.len()];
    smooth::smooth_normals(&mut m);
    m
}

pub(crate) fn operator_station(s: &OperatorStation) -> Vec<(String, MeshData)> {
    let l = s.lay();
    let mut o = Out::default();
    let cw = s.console_width as f32;
    seat_parts(
        &mut o,
        l.w,
        l.hs,
        s.back_height as f32,
        s.headrest,
        s.suspension,
    );
    if s.belt {
        // (Reel and buckle stand on the consoles' brackets.)
        lap_belt(&mut o, l.w, l.hs - 0.01, 0.0, Some(l.hs - 0.0735));
    }
    // Consoles: a moulded deck over a deep body, carried on a bracket
    // from the seat pan.
    let pan_z = l.hs - 0.085 + 0.012 - 0.015;
    let deck_z = l.ctop - 0.05;
    let body_z = (pan_z - 0.045).max(0.03);
    for sy in [1.0f32, -1.0] {
        let y = sy * l.cy;
        let pod = Slab {
            top_r: 0.02,
            bot_r: 0.012,
            crown: 0.006,
            ..Slab::new(
                rrect4(
                    l.cx0,
                    l.cx1,
                    y - 0.5 * cw,
                    y + 0.5 * cw,
                    [0.45 * cw, 0.45 * cw, 0.035, 0.035],
                ),
                deck_z,
                l.ctop,
            )
        };
        let (pm, pb) = pod.build(&[]);
        o.add("frame", pm);
        o.add(
            "console",
            pod_body(
                l.cx0 + 0.012,
                l.cx1 - 0.03,
                y,
                0.5 * cw - 0.008,
                body_z,
                deck_z + 0.012,
            ),
        );
        // Screws along the body's outer side.
        for k in 0..3 {
            let x = l.cx0 + 0.07 + k as f32 * 0.5 * (l.cx1 - l.cx0 - 0.2);
            let mut b = place(
                puck(0.007, -0.003, 0.003, 0.0012, 8),
                gen::q_y(),
                Vec3::new(x, l.cy + 0.5 * cw - 0.012, deck_z - 0.03),
            );
            mirror_side(&mut b, sy);
            o.add("metal", b);
        }
        // Bracket from the seat pan into the body.
        let (ya, yb) = (0.5 * l.w - 0.02, l.cy - 0.5 * cw + 0.03);
        o.add(
            "frame",
            gen::at(
                gen::brick(Vec3::new(0.18, yb - ya, 0.03), 0.006),
                Vec3::new(0.0, sy * 0.5 * (ya + yb), pan_z),
            ),
        );
        // Armrest: a pad on a steel arm hinged on the seat back.
        if s.armrests {
            let za = l.hs + 0.2;
            let ys = 0.48 * l.w;
            let mut arm = place(
                gen::rcyl(0.026, -0.004, 0.036, 0.004, 16),
                gen::q_y(),
                Vec3::new(-0.195, ys, za),
            );
            merge(
                &mut arm,
                gen::at(
                    gen::brick(Vec3::new(0.29, 0.03, 0.02), 0.004),
                    Vec3::new(-0.055, ys + 0.035, za),
                ),
            );
            let mut pad = gen::at(
                smooth::rounded([0.3, 0.076, 0.04], Soft::round(0.011)),
                Vec3::new(-0.03, ys + 0.035, za + 0.026),
            );
            mirror_side(&mut arm, sy);
            mirror_side(&mut pad, sy);
            o.add("frame", arm);
            o.add("cushion", pad);
        }
        // The red pilot cut-off lever on the outer side.
        let lever = match s.safety_lever {
            HandleSide::None => false,
            HandleSide::Left => sy > 0.0,
            HandleSide::Right => sy < 0.0,
            HandleSide::Both => true,
        };
        if lever {
            let (p, g) = s.safety_at();
            let dir = (g - p).normalize();
            let mut boss = place(gen::rcyl(0.019, -0.03, 0.007, 0.003, 14), gen::q_y(), p);
            let mut red = tube(&[p, g - dir * 0.02], 0.0065, 10);
            merge(
                &mut red,
                place(
                    gen::rcyl(0.0125, -0.085, 0.0, 0.005, 12),
                    Quat::from_rotation_arc(Vec3::Z, dir),
                    g,
                ),
            );
            mirror_side(&mut boss, sy);
            mirror_side(&mut red, sy);
            o.add("frame", boss);
            o.add("safety", red);
        }
        // Joystick at the front.
        let jp = Vec2::new(l.cx1 - 0.075, y);
        o.detail(
            Detail::Joystick(gen::Joystick {
                height: l.joy as f64,
            }),
            &[("body", "metal"), ("button", "metal")],
            Quat::IDENTITY,
            pb.on_top(jp) - Vec3::Z * 0.002,
        );
        // Switches between pad and joystick.
        for k in 0..3 {
            let p = Vec2::new(l.cx1 - 0.155 - 0.028 * k as f32, y + sy * 0.022);
            o.add(
                "rubber",
                gen::at(
                    gen::brick(Vec3::new(0.018, 0.024, 0.012), 0.003),
                    pb.on_top(p) + Vec3::Z * 0.002,
                ),
            );
        }
        if sy < 0.0 && s.throttle {
            let k = s.throttle_knob();
            let base = pb.on_top(Vec2::new(k.x + 0.02, k.y));
            o.add("metal", tube(&[base - Vec3::Z * 0.004, k], 0.004, 8));
            o.add("grip", gen::at(sphere(0.011, 12), k));
        }
        if sy < 0.0 && s.blade_lever {
            // A bracket on the pod's outer side, boot, stem and ball knob.
            let k = s.blade_knob();
            let bz = l.ctop - 0.05;
            o.add(
                "frame",
                gen::at(
                    gen::brick(Vec3::new(0.09, 0.07, 0.04), 0.006),
                    Vec3::new(k.x + 0.02, y - 0.5 * cw - 0.027, bz),
                ),
            );
            let foot = Vec3::new(k.x + 0.02, k.y + 0.005, bz + 0.018);
            o.add("boot", gen::at(boot16(0.024, 0.01, 0.04, 3, 0.004), foot));
            o.add("metal", tube(&[foot, k], 0.0055, 10));
            o.add("grip", gen::at(sphere(0.019, 16), k));
        }
    }
    // Floor: mat, lever base, travel levers with pedals.
    if s.plinth && l.zf < -0.03 {
        let mut b = smooth::rounded([0.42, 0.4, 0.004 - l.zf], Soft::round(0.012));
        b = gen::at(b, Vec3::new(0.0, 0.0, 0.5 * l.zf));
        o.add("frame", b);
    }
    let n = s.travel_levers;
    let (ml, mw) = (s.mat[0] as f32, s.mat[1] as f32);
    let has_mat = ml > 0.0 && mw > 0.0;
    let mat_top = if has_mat { l.zf + 0.008 } else { l.zf };
    if has_mat {
        let mx = l.xl - 0.5 * ml + 0.2;
        let mut mat = gen::at(
            gen::bevel_prism(
                &gen::crect(0.5 * ml, 0.5 * mw, 0.03),
                -0.004,
                0.008,
                0.0,
                0.003,
            ),
            Vec3::new(mx, 0.0, l.zf),
        );
        let ribs = ((ml - 0.05) / 0.028) as usize;
        for k in 0..ribs {
            let x = mx - 0.5 * ml + 0.035 + 0.028 * k as f32;
            // Ribs where the feet rest; plain under the levers and beyond.
            if x > l.xl - 0.1 {
                break;
            }
            let spans: Vec<(f32, f32)> = vec![(-0.5 * mw + 0.03, 0.5 * mw - 0.03)];
            for (a, b) in spans {
                if b - a > 0.03 {
                    merge(
                        &mut mat,
                        gen::at(
                            gen::bar(Vec3::new(0.014, b - a, 0.007), 0.0025),
                            Vec3::new(x, 0.5 * (a + b), l.zf + 0.0095),
                        ),
                    );
                }
            }
        }
        o.add("mat", mat);
    }
    if n > 0 {
        let half = 0.5 * (n as f32 - 1.0) * 0.13 + 0.19;
        o.add(
            "metal",
            gen::at(
                gen::bevel_prism(&gen::crect(0.095, half, 0.012), -0.004, 0.012, 0.0, 0.003),
                Vec3::new(l.xl + 0.015, 0.0, mat_top),
            ),
        );
        for i in 0..n {
            let p = s.lever_path(i);
            let foot = Vec3::new(p[0].x, p[0].y, mat_top + 0.008);
            let path = bend_path(&[foot, p[1], p[2]], 0.25);
            o.add("lever", tube(&path, 0.0125, 14));
            o.add("boot", gen::at(boot16(0.04, 0.0185, 0.09, 5, 0.006), foot));
            // Grip along the top of the rod.
            let dir = (p[2] - p[1]).normalize();
            let grip = gen::lathe(
                &[
                    (0.0, -0.11),
                    (0.017, -0.112),
                    (0.021, -0.1),
                    (0.0195, -0.075),
                    (0.0225, -0.045),
                    (0.0205, -0.006),
                    (0.013, 0.004),
                    (0.0, 0.006),
                ],
                16,
            );
            let mut grip = place(grip, Quat::from_rotation_arc(Vec3::Z, dir), p[2]);
            smooth::smooth_normals(&mut grip);
            o.add("grip", grip);
        }
        if s.pedals {
            // A pedal outboard of the outer levers, linked to the lever foot.
            for (i, sy) in [(0usize, -1.0f32), (n - 1, 1.0)] {
                let y = s.lever_y(i) + sy * 0.115;
                let at = Vec3::new(l.xl - 0.03, y, mat_top + 0.012);
                o.detail(
                    Detail::Pedal(gen::Pedal {
                        width: 0.085,
                        length: 0.17,
                        angle_deg: 28.0,
                    }),
                    &[],
                    Quat::IDENTITY,
                    at,
                );
                o.add(
                    "metal",
                    gen::at(
                        gen::brick(Vec3::new(0.02, 0.09, 0.014), 0.003),
                        Vec3::new(l.xl, y - sy * 0.06, mat_top + 0.022),
                    ),
                );
                if n == 1 {
                    break;
                }
            }
        }
    }
    if s.display {
        let (p, post) = s.display_at();
        // An arm out of the console's nose, up to the display's foot.
        let root = Vec3::new(l.cx1 - 0.02, p.y, l.ctop - 0.026);
        let arm = bend_path(
            &[root, Vec3::new(p.x, p.y, root.z), p + Vec3::Z * 0.002],
            0.05,
        );
        o.add("frame", tube(&arm, 0.012, 12));
        o.detail(
            Detail::Display(gen::Display {
                size: [0.17, 0.115],
                post: post as f64,
                tilt_deg: 12.0,
            }),
            &[("body", "frame")],
            Quat::IDENTITY,
            p,
        );
    }
    if s.hoses {
        // Two pilot hoses per console: out of the nose in a ferrule, a
        // bow forward, down through a grommet on a plate on the floor.
        // Bends stay above 6 diameters.
        for sy in [1.0f32, -1.0] {
            let xf = l.cx1 + 0.06;
            o.add(
                "metal",
                gen::at(
                    gen::brick(Vec3::new(0.07, 0.125, 0.012), 0.003),
                    Vec3::new(xf, sy * l.cy, l.zf + 0.004),
                ),
            );
            for dy in [-0.03f32, 0.03] {
                let y = sy * l.cy + dy;
                let top = Vec3::new(l.cx1 - 0.042, y, deck_z);
                let p1 = top - Vec3::Z * 0.12;
                let total = p1.z - l.zf;
                let bow = (0.2 * total).min(0.1);
                let foot = Vec3::new(xf, y, l.zf + 0.006);
                let mut pts = vec![top, p1, Vec3::new(xf + 0.4 * bow, y, l.zf + 0.5 * total)];
                if total > 0.3 {
                    pts.push(foot + Vec3::Z * 0.09);
                }
                pts.push(foot);
                let path = bend_path(&pts, 0.14);
                o.add("rubber", tube(&path, 0.0105, 8));
                o.add(
                    "metal",
                    gen::at(gen::rcyl(0.014, -0.032, 0.004, 0.003, 12), top),
                );
                o.add(
                    "boot",
                    gen::at(boot16(0.022, 0.0125, 0.036, 2, 0.003), foot),
                );
            }
        }
    }
    o.0
}

// ---------------------------------------------------------------------------
// Flat-pattern helpers (cab walls, dump body plates)

/// A convex polygon with every corner rounded to `r`.
fn round_convex(pts: &[Vec2], r: f32) -> Vec<Vec2> {
    let cols: Vec<Col> = pts
        .iter()
        .map(|p| Col {
            p: *p,
            n: Vec2::ZERO,
            sharp: true,
        })
        .collect();
    let mut cols = cols;
    if poly(&cols)
        .iter()
        .zip(poly(&cols).iter().cycle().skip(1))
        .map(|(a, b)| a.perp_dot(*b))
        .sum::<f32>()
        < 0.0
    {
        cols.reverse();
    }
    poly(&round_cuts(&cols, r))
}

/// A convex polygon (counter-clockwise) moved outward by `d` (inward if
/// negative), corners mitred.
fn offset_convex(pts: &[Vec2], d: f32) -> Vec<Vec2> {
    let mut p = pts.to_vec();
    if gen::signed_area(&p) < 0.0 {
        p.reverse();
    }
    gen::inset(&p, -d)
}

/// An outline in the X-Z plane (with holes) made a plate `width` thick
/// across Y, centred on y = `yc`.
fn xz(outline: &[Vec2], holes: &[Vec<Vec2>], yc: f32, width: f32, edge: f32) -> MeshData {
    place(
        crate::profile::prism(outline, holes, width, edge),
        Quat::from_rotation_x(FRAC_PI_2),
        Vec3::new(0.0, yc, 0.0),
    )
}

/// What is left of a closed mesh on one side of the plane x = `x`, the
/// cut closed with a flat face (the section must be star-shaped about
/// its middle, as a convex cover's is).
fn cut_mesh(m: &MeshData, x: f32, keep_greater: bool) -> MeshData {
    let sgn = if keep_greater { 1.0 } else { -1.0 };
    let mut out = MeshData::default();
    let mut put = |p: [Vec3; 3], n: [Vec3; 3]| {
        if p[0] == p[1] || p[1] == p[2] || p[2] == p[0] {
            return;
        }
        let base = out.positions.len() as u32;
        for k in 0..3 {
            out.positions.push(p[k].to_array());
            out.normals.push(n[k].normalize_or(Vec3::Z).to_array());
        }
        out.indices.extend([base, base + 1, base + 2]);
    };
    let mut segs: Vec<(Vec3, Vec3)> = Vec::new();
    for t in m.indices.chunks_exact(3) {
        let v: Vec<(Vec3, Vec3, f32)> = t
            .iter()
            .map(|&i| {
                let p = Vec3::from(m.positions[i as usize]);
                let d = (p.x - x) * sgn;
                (
                    p,
                    Vec3::from(m.normals[i as usize]),
                    if d.abs() < 1e-6 { 0.0 } else { d },
                )
            })
            .collect();
        let mut poly: Vec<(Vec3, Vec3, bool)> = Vec::new();
        for i in 0..3 {
            let (a, b) = (v[i], v[(i + 1) % 3]);
            if a.2 >= 0.0 {
                poly.push((a.0, a.1, a.2 == 0.0));
            }
            if (a.2 > 0.0 && b.2 < 0.0) || (a.2 < 0.0 && b.2 > 0.0) {
                // The same point whichever triangle finds it.
                let key = |p: Vec3| (p.x, p.y, p.z);
                let (a, b) = if key(a.0) < key(b.0) { (a, b) } else { (b, a) };
                let f = (x - a.0.x) / (b.0.x - a.0.x);
                let mut p = a.0 + (b.0 - a.0) * f;
                p.x = x;
                poly.push((p, a.1 + (b.1 - a.1) * f, true));
            }
        }
        if poly.len() < 3 {
            continue;
        }
        for k in 1..poly.len() - 1 {
            put(
                [poly[0].0, poly[k].0, poly[k + 1].0],
                [poly[0].1, poly[k].1, poly[k + 1].1],
            );
        }
        for k in 0..poly.len() {
            let (a, b) = (poly[k], poly[(k + 1) % poly.len()]);
            if a.2 && b.2 {
                segs.push((a.0, b.0));
            }
        }
    }
    if !segs.is_empty() {
        let (mut c, mut wsum) = (Vec3::ZERO, 0.0);
        for (a, b) in &segs {
            let w = (*b - *a).length();
            c += (*a + *b) * 0.5 * w;
            wsum += w;
        }
        let c = c / wsum.max(1e-9);
        let n = Vec3::X * -sgn;
        for (a, b) in segs {
            if (a - c).cross(b - c).dot(n) >= 0.0 {
                put([c, a, b], [n; 3]);
            } else {
                put([c, b, a], [n; 3]);
            }
        }
    }
    out
}

/// A box by its two corners, edges bevelled.
fn boxed(lo: Vec3, hi: Vec3, b: f32) -> MeshData {
    gen::at(gen::brick(hi - lo, b), 0.5 * (lo + hi))
}

// ---------------------------------------------------------------------------
// counterweight

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Counterweight {
    pub width: f64,
    // Front (mounting) face to the tail.
    pub depth: f64,
    pub height: f64,
    // 1 = tail round in plan, 0 = square with small corners.
    pub tail_round: f64,
    // Edge radius of the casting.
    pub radius: f64,
    pub crown: f64,
    // How far the walls lean in toward the top.
    pub draft: f64,
    pub lifting_eyes: usize,
    // Recesses in the tail with a tie-down bar across each.
    pub recess: bool,
}

impl Default for Counterweight {
    fn default() -> Self {
        Self {
            width: 2.7,
            depth: 0.75,
            height: 1.0,
            tail_round: 0.5,
            radius: 0.09,
            crown: 0.02,
            draft: 0.02,
            lifting_eyes: 2,
            recess: true,
        }
    }
}

impl Counterweight {
    pub fn check(&self) -> Result<(), String> {
        within("width", self.width, 0.6, 5.0)?;
        within("depth", self.depth, 0.2, 2.5)?;
        within("height", self.height, 0.25, 2.5)?;
        within("tail_round", self.tail_round, 0.0, 1.0)?;
        within(
            "radius",
            self.radius,
            0.02,
            0.3 * self.height.min(self.depth),
        )?;
        within("crown", self.crown, 0.0, 0.1)?;
        within("draft", self.draft, 0.0, 0.08)?;
        count("lifting_eyes", self.lifting_eyes, 0, 4)
    }

    fn slab(&self) -> Slab {
        let (hw, d, h) = (
            0.5 * self.width as f32,
            self.depth as f32,
            self.height as f32,
        );
        let r = self.radius as f32;
        let lo = (1.3 * r).min(0.45 * d);
        let rt = lo + (hw.min(0.95 * d) - lo) * self.tail_round as f32;
        Slab {
            top_r: r,
            bot_r: 0.7 * r,
            crown: self.crown as f32,
            draft: self.draft as f32,
            ..Slab::new(
                rrect4(-d, 1.3 * r + 0.03, -hw, hw, [1.25 * r, 1.25 * r, rt, rt]),
                0.0,
                h,
            )
        }
    }

    fn eyes(&self) -> Vec<Vec2> {
        let (hw, d) = (0.5 * self.width as f32, self.depth as f32);
        let n = self.lifting_eyes;
        (0..n)
            .map(|k| {
                let t = if n == 1 {
                    0.0
                } else {
                    -1.0 + 2.0 * k as f32 / (n - 1) as f32
                };
                Vec2::new(-0.42 * d, t * 0.55 * hw)
            })
            .collect()
    }

    fn mounts(&self) -> [(&'static str, Vec3); 4] {
        let (hw, h) = (0.5 * self.width as f32, self.height as f32);
        [
            ("mount_top_l", Vec3::new(0.0, 0.5 * hw, 0.78 * h)),
            ("mount_top_r", Vec3::new(0.0, -0.5 * hw, 0.78 * h)),
            ("mount_bottom_l", Vec3::new(0.0, 0.5 * hw, 0.22 * h)),
            ("mount_bottom_r", Vec3::new(0.0, -0.5 * hw, 0.22 * h)),
        ]
    }

    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        let (_, b) = self.slab().build(&[]);
        let mut a: Vec<(&'static str, Vec3)> = self.mounts().to_vec();
        const EYES: [&str; 4] = ["lift_eye_0", "lift_eye_1", "lift_eye_2", "lift_eye_3"];
        for (k, e) in self.eyes().into_iter().enumerate() {
            a.push((EYES[k], b.on_top(e) + Vec3::Z * 0.045));
        }
        a.push((
            "tail",
            Vec3::new(-self.depth as f32, 0.0, 0.5 * self.height as f32),
        ));
        named(a)
    }
}

pub(crate) fn counterweight(c: &Counterweight) -> Vec<(String, MeshData)> {
    let mut o = Out::default();
    let slab = c.slab();
    let w = slab.wall();
    let (hw, h) = (0.5 * c.width as f32, c.height as f32);
    let mid = w.nearest(Vec2::new(-c.depth as f32, 0.0));
    let mut pockets = Vec::new();
    let zc = 0.3 * h;
    if c.recess && hw > 0.4 && h > 0.3 {
        for sgn in [-1.0f32, 1.0] {
            let s = mid + sgn * 0.5 * hw;
            pockets.push(Pocket {
                s0: s - 0.07,
                s1: s + 0.07,
                z0: zc - 0.04,
                z1: zc + 0.04,
                r: 0.03,
                depth: 0.05,
                lip: 0.008,
            });
        }
    }
    // Cast longer than it is and cut back to the mounting face.
    let (m, b) = slab.build(&pockets);
    o.add("counterweight", cut_mesh(&m, 0.0, false));
    for k in &pockets {
        let s = 0.5 * (k.s0 + k.s1);
        let q = gen::frame(Vec3::Z, b.wall.n3(s)) * gen::q_x();
        o.add(
            "metal",
            place(
                gen::rcyl(0.011, -0.05, 0.05, 0.003, 14),
                q,
                b.wall.at(s, zc, 0.024),
            ),
        );
        o.add(
            "dark",
            patch(
                &b.wall,
                k.s0 + 0.001,
                k.s1 - 0.001,
                k.z0 + 0.001,
                k.z1 - 0.001,
                0.028,
                0.046,
                0.056,
                &[],
            ),
        );
    }
    // Lifting eyes: a boss with a ring standing in it.
    for e in c.eyes() {
        let p = b.on_top(e);
        o.add(
            "counterweight",
            gen::at(gen::rcyl(0.06, -0.02, 0.012, 0.008, 16), p),
        );
        let ring: Vec<Vec3> = (0..14)
            .map(|k| {
                let a = std::f32::consts::TAU * k as f32 / 14.0;
                p + Vec3::new(0.0, 0.034 * a.cos(), 0.03 + 0.034 * a.sin())
            })
            .collect();
        o.add("metal", smooth::sweep(&ring, true, 0.011, 6));
    }
    // Mounting bosses on the front face, each with a bolt head.
    for (_, p) in c.mounts() {
        o.add(
            "counterweight",
            place(gen::rcyl(0.055, -0.02, 0.012, 0.006, 16), gen::q_x(), p),
        );
        for (_, m) in gen::fastener(0.03, gen::BoltStyle::Hex, false) {
            o.add("metal", place(m, gen::q_x(), p + Vec3::X * 0.012));
        }
    }
    o.0
}

// ---------------------------------------------------------------------------
// hood

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum LampStyle {
    None,
    #[default]
    Round,
    Square,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum SlatDir {
    #[default]
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Hood {
    pub length: f64,
    // Width at the rear (cab side).
    pub width: f64,
    // Height at the rear.
    pub height: f64,
    // Nose width as a fraction of the width.
    pub front_width: f64,
    // The top falls this much toward the nose.
    pub drop: f64,
    pub crown: f64,
    // Top edge radius.
    pub shoulder: f64,
    // Nose corner radius in plan.
    pub corner: f64,
    // Grille opening width and height (0 = none).
    pub grille: [f64; 2],
    pub slats: usize,
    pub slats_along: SlatDir,
    pub lamps: LampStyle,
    pub lamp_size: f64,
    // Slats in a louvre panel on each side (0 = none).
    pub side_louvres: usize,
    // A panel gap across the hood at this fraction of its length (0 = none).
    pub split: f64,
}

impl Default for Hood {
    fn default() -> Self {
        Self {
            length: 1.4,
            width: 1.1,
            height: 0.75,
            front_width: 0.85,
            drop: 0.08,
            crown: 0.03,
            shoulder: 0.09,
            corner: 0.12,
            grille: [0.55, 0.4],
            slats: 7,
            slats_along: SlatDir::Horizontal,
            lamps: LampStyle::Round,
            lamp_size: 0.13,
            side_louvres: 5,
            split: 0.5,
        }
    }
}

struct HoodLay {
    l: f32,
    hw: f32,
    hwf: f32,
    h: f32,
    hf: f32,
    grille: Option<(Vec2, Vec2)>,
    lamp_y: Option<f32>,
    lamp_z: f32,
}

impl Hood {
    pub fn check(&self) -> Result<(), String> {
        within("length", self.length, 0.4, 5.0)?;
        within("width", self.width, 0.4, 4.0)?;
        within("height", self.height, 0.25, 3.0)?;
        within("front_width", self.front_width, 0.4, 1.0)?;
        within("drop", self.drop, 0.0, 0.5 * self.height)?;
        within("crown", self.crown, 0.0, 0.12)?;
        within(
            "shoulder",
            self.shoulder,
            0.01,
            0.3 * self.width.min(self.height),
        )?;
        within(
            "corner",
            self.corner,
            0.02,
            0.45 * self.width * self.front_width,
        )?;
        within("lamp_size", self.lamp_size, 0.05, 0.4)?;
        within("split", self.split, 0.0, 0.8)?;
        count("slats", self.slats, 0, 30)?;
        count("side_louvres", self.side_louvres, 0, 20)?;
        for v in self.grille {
            if v != 0.0 {
                within("grille", v, 0.1, 4.0)?;
            }
        }
        Ok(())
    }

    fn lay(&self) -> HoodLay {
        let (l, hw, h) = (
            self.length as f32,
            0.5 * self.width as f32,
            self.height as f32,
        );
        let hwf = hw * self.front_width as f32;
        let hf = h - self.drop as f32;
        let sh = self.shoulder as f32;
        let corner = (self.corner as f32).max(1.25 * sh).min(0.9 * hwf);
        // What the flat of the nose can take.
        let flat_w = 2.0 * (hwf - corner) - 0.04;
        let flat_h = hf - sh - 0.09;
        let lamp = self.lamp_size as f32;
        let lamps = self.lamps != LampStyle::None;
        let mut gw = (self.grille[0] as f32).min(flat_w);
        let mut gh = (self.grille[1] as f32).min(flat_h);
        let mut lamp_y = None;
        if lamps {
            let room = flat_w - 2.0 * (lamp + 0.05);
            if gw > 0.0 && room >= 0.12 {
                gw = gw.min(room);
                lamp_y = Some(0.5 * gw + 0.035 + 0.5 * lamp);
            } else if gw <= 0.0 && flat_w > 2.0 * lamp + 0.1 {
                lamp_y = Some(0.5 * flat_w - 0.5 * lamp);
            }
        }
        if gw < 0.1 || gh < 0.08 {
            gw = 0.0;
            gh = 0.0;
        }
        let gz = 0.06 + 0.5 * flat_h.max(gh);
        HoodLay {
            l,
            hw,
            hwf,
            h,
            hf,
            grille: (gw > 0.0).then_some((Vec2::new(0.0, gz), Vec2::new(gw, gh))),
            lamp_y,
            lamp_z: gz + 0.5 * gh.max(lamp) - 0.5 * lamp,
        }
    }

    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        let l = self.lay();
        let mut a: Vec<(&'static str, Vec3)> = Vec::new();
        let gz = l.grille.map(|g| g.0.y).unwrap_or(0.5 * l.hf);
        a.push(("grille_centre", Vec3::new(l.l, 0.0, gz)));
        if let Some(y) = l.lamp_y {
            a.push(("lamp_l", Vec3::new(l.l, y, l.lamp_z)));
            a.push(("lamp_r", Vec3::new(l.l, -y, l.lamp_z)));
        }
        // On the crowned, falling top.
        let top = |x: f32, y: f32| {
            let t = (y / l.hw).clamp(-1.0, 1.0);
            Vec3::new(
                x,
                y,
                l.h - self.drop as f32 * x / l.l + self.crown as f32 * (1.0 - t * t),
            )
        };
        a.push(("top_rear", top(0.0, 0.0)));
        a.push((
            "exhaust",
            top(0.3 * l.l, -(l.hw - self.shoulder as f32 - 0.1).max(0.0)),
        ));
        let hy = (l.hw - self.shoulder as f32 - 0.05).max(0.05);
        a.push(("hinge_l", top(0.0, hy)));
        a.push(("hinge_r", top(0.0, -hy)));
        named(a)
    }
}

pub(crate) fn hood(hd: &Hood) -> Vec<(String, MeshData)> {
    let l = hd.lay();
    let mut o = Out::default();
    let sh = hd.shoulder as f32;
    let corner = (hd.corner as f32).max(1.25 * sh).min(0.9 * l.hwf);
    let sharp = |x: f32, y: f32| Col {
        p: Vec2::new(x, y),
        n: Vec2::ZERO,
        sharp: true,
    };
    // Plan: rear corners small, nose corners large.
    let base = |x0: f32, x1: f32| -> Vec<Col> {
        let wy = |x: f32| l.hw + (l.hwf - l.hw) * x / l.l;
        vec![
            sharp(x1, -wy(x1)),
            sharp(x1, wy(x1)),
            sharp(x0, wy(x0)),
            sharp(x0, -wy(x0)),
        ]
    };
    let tilt = Vec2::new(-(hd.drop as f32) / l.l, 0.0);
    let g = 0.007;
    let xs = hd.split as f32 * l.l;
    let two = hd.split > 0.0 && xs > 0.25 && l.l - xs > 0.25;
    // One pressing, drawn longer than the hood at the rear and cut back
    // to x = 0, so the shoulders run out square at the cab.
    let ext = 1.3 * sh + 0.03;
    let mut cols = base(-ext, l.l);
    cols[2].sharp = false;
    cols[3].sharp = false;
    let mut cols = round_cuts(&cols, corner);
    for c in &mut cols {
        if (c.p.x + ext).abs() < 1e-4 {
            c.sharp = true;
        }
    }
    let cols = round_cuts(&cols, 1.25 * sh);
    // Enough columns across the hood for the ridge to read as a curve.
    let step = (l.hw / 5.0).max(0.04);
    let mut dense: Vec<Col> = Vec::with_capacity(cols.len() + 24);
    for (i, a) in cols.iter().enumerate() {
        let b = cols[(i + 1) % cols.len()];
        dense.push(*a);
        let n = ((b.p.y - a.p.y).abs() / step).ceil() as usize;
        for k in 1..n {
            let t = k as f32 / n as f32;
            dense.push(Col {
                p: a.p.lerp(b.p, t),
                n: a.n.lerp(b.n, t).normalize_or(a.n),
                sharp: false,
            });
        }
    }
    let cols = dense;
    let c0 = centroid(&cols);
    let c_all = Vec2::new(0.5 * l.l, 0.0);
    let z_mid = 0.5 * (l.h + l.hf);
    let slab = Slab {
        top_r: sh,
        bot_r: 0.006,
        crown: hd.crown as f32,
        tilt,
        ridge: Some(l.hw),
        ..Slab::new(cols, 0.0, z_mid + tilt.dot(c0 - c_all))
    };
    let w = slab.wall();
    let mut feats: Vec<Feature> = Vec::new();
    let mut lamp_pk: Vec<Pocket> = Vec::new();
    let s_mid = w.nearest(Vec2::new(l.l, 0.0));
    if let Some((c, size)) = l.grille {
        feats.push(Feature {
            s: s_mid,
            z: c.y,
            size,
            slats: hd.slats,
            vertical: hd.slats_along == SlatDir::Vertical,
            door: None,
            shift: Vec2::ZERO,
            latch: false,
        });
    }
    if let Some(y) = l.lamp_y {
        let lamp = hd.lamp_size as f32;
        for sy in [-1.0f32, 1.0] {
            let s = s_mid + sy * y;
            lamp_pk.push(Pocket {
                s0: s - 0.5 * lamp,
                s1: s + 0.5 * lamp,
                z0: l.lamp_z - 0.5 * lamp,
                z1: l.lamp_z + 0.5 * lamp,
                r: if hd.lamps == LampStyle::Round {
                    0.5 * lamp
                } else {
                    0.018
                },
                depth: 0.03,
                lip: 0.006,
            });
        }
    }
    // Side louvres on the rear panel (or the only one).
    if hd.side_louvres > 0 {
        let (x0, x1) = (0.0, if two { xs - 0.5 * g } else { l.l - corner });
        let len = x1 - x0;
        let (pw, ph) = (
            (0.55 * len).min(0.7),
            (0.4 * l.hf).min(0.02 + 0.05 * hd.side_louvres as f32),
        );
        if pw > 0.2 && ph > 0.08 {
            for sy in [-1.0f32, 1.0] {
                let xm = x0 + 0.5 * len;
                let wy = l.hw + (l.hwf - l.hw) * xm / l.l;
                feats.push(Feature {
                    s: w.nearest(Vec2::new(xm, sy * wy)),
                    z: 0.52 * l.hf,
                    size: Vec2::new(pw, ph),
                    slats: hd.side_louvres,
                    vertical: false,
                    door: None,
                    shift: Vec2::ZERO,
                    latch: false,
                });
            }
        }
    }
    let mut pk: Vec<Pocket> = feats.iter().map(|f| f.pocket()).collect();
    pk.extend(lamp_pk.iter().copied());
    let (m, b) = slab.build(&pk);
    let m = cut_mesh(&m, 0.0, true);
    if two {
        o.add("paint", cut_mesh(&m, xs - 0.5 * g, false));
        o.add("paint", cut_mesh(&m, xs + 0.5 * g, true));
    } else {
        o.add("paint", m);
    }
    for f in &feats {
        f.extras(&b.wall, &mut o, "paint");
    }
    for k in &lamp_pk {
        let rr = (k.r - 0.001).max(0.004);
        o.add(
            "dark",
            patch(
                &b.wall,
                k.s0 + 0.001,
                k.s1 - 0.001,
                k.z0 + 0.001,
                k.z1 - 0.001,
                rr,
                0.0265,
                0.034,
                &[],
            ),
        );
        o.add(
            "lens",
            patch(
                &b.wall,
                k.s0 + 0.0012,
                k.s1 - 0.0012,
                k.z0 + 0.0012,
                k.z1 - 0.0012,
                rr,
                0.008,
                0.0125,
                &[],
            ),
        );
        // A ring holding the lens.
        let sc = 0.5 * (k.s0 + k.s1);
        let zc = 0.5 * (k.z0 + k.z1);
        let ring: Vec<Vec3> = if hd.lamps == LampStyle::Round {
            (0..28)
                .map(|j| {
                    let a = std::f32::consts::TAU * j as f32 / 28.0;
                    b.wall.at(sc + k.r * a.cos(), zc + k.r * a.sin(), 0.009)
                })
                .collect()
        } else {
            smooth::rounded_rect(0.5 * (k.s1 - k.s0), 0.5 * (k.z1 - k.z0), k.r, 0.0, 4)
                .iter()
                .map(|p| b.wall.at(sc + p.x, zc + p.y, 0.009))
                .collect()
        };
        o.add("trim", smooth::sweep(&ring, true, 0.0045, 8));
    }
    let front_built = Some(b);
    if two {
        // What shows in the gap.
        let wy = l.hw + (l.hwf - l.hw) * xs / l.l - 0.03;
        let top = z_mid + tilt.x * (xs - c_all.x) - sh * 0.35 - 0.03;
        o.add(
            "gap",
            boxed(
                Vec3::new(xs - 0.5 * g - 0.01, -wy, 0.004),
                Vec3::new(xs + 0.5 * g + 0.01, wy, top),
                0.0,
            ),
        );
    }
    // A latch each side at the nose half's rear, where the hood is held down.
    if let Some(b) = &front_built {
        if two {
            for sy in [-1.0f32, 1.0] {
                let x = xs + 0.5 * g + 0.09;
                let s = b.wall.nearest(Vec2::new(x, sy * l.hw));
                o.detail(
                    Detail::Latch(gen::Latch { length: 0.1 }),
                    &[("body", "trim"), ("handle", "trim"), ("lock", "trim")],
                    b.wall.onto(s),
                    b.wall.at(s, 0.3 * l.hf, 0.0),
                );
            }
        }
    }
    o.0
}

// ---------------------------------------------------------------------------
// fender

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Fender {
    // Inside radius (tyre radius plus clearance).
    pub radius: f64,
    pub width: f64,
    // Arc covered.
    pub arc_deg: f64,
    // A flat length let into the top of the arc.
    pub flat_top: f64,
    // The arc's middle leans forward (+X) by this.
    pub tilt_deg: f64,
    pub thickness: f64,
    // Depth of the rolled edge on the outer side.
    pub lip: f64,
    pub stays: usize,
    // A rubber flap hanging from the rear end.
    pub flap: bool,
    // The machine's side it is for: the rolled edge outward, stays inward.
    pub side: Side,
}

impl Default for Fender {
    fn default() -> Self {
        Self {
            radius: 0.62,
            width: 0.4,
            arc_deg: 150.0,
            flat_top: 0.0,
            tilt_deg: 0.0,
            thickness: 0.006,
            lip: 0.03,
            stays: 2,
            flap: false,
            side: Side::Left,
        }
    }
}

impl Fender {
    pub fn check(&self) -> Result<(), String> {
        within("radius", self.radius, 0.15, 2.5)?;
        within("width", self.width, 0.1, 1.5)?;
        within("arc_deg", self.arc_deg, 40.0, 200.0)?;
        within("flat_top", self.flat_top, 0.0, 2.0)?;
        within("tilt_deg", self.tilt_deg, -45.0, 45.0)?;
        within("thickness", self.thickness, 0.003, 0.03)?;
        within("lip", self.lip, 0.0, 0.2)?;
        count("stays", self.stays, 0, 6)
    }

    /// The inside surface's centre line: (point in X-Z, outward direction),
    /// front end first.
    fn path(&self) -> Vec<(Vec2, Vec2)> {
        let r = self.radius as f32;
        let half = 0.5 * (self.arc_deg as f32).to_radians();
        let flat = 0.5 * self.flat_top as f32;
        let tilt = -(self.tilt_deg as f32).to_radians();
        let steps = arc_steps(r, half).clamp(6, 20);
        let mut out = Vec::new();
        // Angles measured from straight up, positive toward the front (+X).
        for k in 0..=steps {
            let a = half * (1.0 - k as f32 / steps as f32);
            let d = Vec2::new(a.sin(), a.cos());
            out.push((Vec2::new(flat, 0.0) + d * r, d));
        }
        for k in 0..=steps {
            let a = -half * k as f32 / steps as f32;
            let d = Vec2::new(a.sin(), a.cos());
            out.push((Vec2::new(-flat, 0.0) + d * r, d));
        }
        if flat < 1e-4 {
            out.remove(steps);
        }
        let rot = Vec2::from_angle(tilt);
        out.into_iter()
            .map(|(p, d)| (rot.rotate(p), rot.rotate(d)))
            .collect()
    }

    fn stay_at(&self, k: usize) -> (Vec2, Vec2) {
        let p = self.path();
        let n = self.stays.max(1);
        let t = (k as f32 + 0.5) / n as f32;
        let i = ((0.12 + 0.76 * t) * (p.len() - 1) as f32).round() as usize;
        p[i.min(p.len() - 1)]
    }

    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        let p = self.path();
        let t = self.thickness as f32;
        let w = self.width as f32;
        let v = |q: Vec2, y: f32| Vec3::new(q.x, y, q.y);
        let mid = p[p.len() / 2];
        let mut a: Vec<(&'static str, Vec3)> = vec![
            ("top", v(mid.0 + mid.1 * t, 0.0)),
            ("front_end", v(p[0].0, 0.0)),
            ("rear_end", v(p[p.len() - 1].0, 0.0)),
        ];
        const STAYS: [&str; 6] = ["stay_0", "stay_1", "stay_2", "stay_3", "stay_4", "stay_5"];
        for (k, name) in STAYS.iter().enumerate().take(self.stays) {
            let (q, d) = self.stay_at(k);
            a.push((name, v(q - d * 0.011, -0.5 * w - 0.1)));
        }
        if self.side == Side::Right {
            for (_, p) in &mut a {
                p.y = -p.y;
            }
        }
        named(a)
    }
}

pub(crate) fn fender(f: &Fender) -> Vec<(String, MeshData)> {
    let mut o = Out::default();
    let path = f.path();
    let (w, t) = (f.width as f32, f.thickness as f32);
    let lip = f.lip as f32;
    let lr = (0.6 * lip).clamp(t + 0.004, 0.03).min(0.3 * w);
    // Section in (y, height above the inside surface), counter-clockwise
    // seen from the front end looking back... outside first.
    let hw = 0.5 * w;
    let mut sec: Vec<Vec2> = vec![Vec2::new(-hw, 0.0), Vec2::new(-hw, t)];
    if lip > 1e-4 {
        let c = Vec2::new(hw - lr, t - lr);
        for k in 0..=6 {
            let a = FRAC_PI_2 * (1.0 - k as f32 / 6.0);
            sec.push(c + Vec2::from_angle(a) * lr);
        }
        sec.push(Vec2::new(hw, -lip));
        sec.push(Vec2::new(hw - t, -lip));
        for k in 0..=4 {
            let a = FRAC_PI_2 * k as f32 / 4.0;
            sec.push(c + Vec2::from_angle(a) * (lr - t));
        }
    } else {
        sec.push(Vec2::new(hw, t));
        sec.push(Vec2::new(hw, 0.0));
    }
    let ns = sec.len();
    let pt = |i: usize, k: usize| -> Vec3 {
        let (p, d) = path[i];
        let q = p + d * sec[k].y;
        Vec3::new(q.x, sec[k].x, q.y)
    };
    let mut mb = Mb::default();
    let np = path.len();
    for i in 0..np - 1 {
        for k in 0..ns {
            let k2 = (k + 1) % ns;
            // Section edge normal, carried round the arc.
            let e = sec[k2] - sec[k];
            let n2 = Vec2::new(-e.y, e.x).normalize_or(Vec2::Y);
            let nrm = |i: usize| {
                let d = path[i].1;
                Vec3::new(d.x * n2.y, n2.x, d.y * n2.y)
            };
            mb.quad(
                [pt(i, k2), pt(i + 1, k2), pt(i + 1, k), pt(i, k)],
                Some([nrm(i), nrm(i + 1), nrm(i + 1), nrm(i)]),
            );
        }
    }
    // End caps (the section is not convex: fan from the sheet's corner).
    for (i, flip) in [(0usize, false), (np - 1, true)] {
        let tris = crate::profile::triangulate(
            &{
                let mut s2 = sec.clone();
                if gen::signed_area(&s2) < 0.0 {
                    s2.reverse();
                }
                s2
            },
            &[],
        );
        let rev = gen::signed_area(&sec) < 0.0;
        let idx = |j: u32| -> usize {
            if rev {
                ns - 1 - j as usize
            } else {
                j as usize
            }
        };
        let (p0, p1) = (path[i].0, path[if flip { i - 1 } else { i + 1 }].0);
        let dir = (p0 - p1).normalize_or(Vec2::X);
        let nrm = Vec3::new(dir.x, 0.0, dir.y);
        for tr in tris {
            let p = tr.map(|j| pt(i, idx(j)));
            let face = (p[1] - p[0]).cross(p[2] - p[0]);
            let p = if face.dot(nrm) < 0.0 {
                [p[0], p[2], p[1]]
            } else {
                p
            };
            mb.tri(p, [nrm; 3]);
        }
    }
    o.add("paint", mb.0);
    // Stays: tubes across the underside, running on toward the frame.
    for k in 0..f.stays {
        let (q, d) = f.stay_at(k);
        let c = q - d * 0.011;
        o.add(
            "stay",
            tube(
                &[
                    Vec3::new(c.x, -hw - 0.1, c.y),
                    Vec3::new(c.x, hw - lr.max(0.02) - 0.01, c.y),
                ],
                0.014,
                12,
            ),
        );
    }
    if f.flap {
        // A rubber flap under a clamping strip at the rear end.
        let (p, d) = path[np - 1];
        let down = Vec2::new(-d.y, d.x) * -1.0;
        let down = if down.y > 0.0 { -down } else { down };
        let len = 0.45 * f.radius as f32;
        let a = p + d * (t + 0.002) - down * 0.04;
        let quat = gen::frame(Vec3::new(down.x, 0.0, down.y), Vec3::new(d.x, 0.0, d.y));
        o.add(
            "rubber",
            place(
                gen::brick(Vec3::new(len + 0.04, w - 0.04, 0.008), 0.002),
                quat,
                Vec3::new(a.x, -0.01, a.y)
                    + Vec3::new(down.x, 0.0, down.y) * (0.5 * (len + 0.04))
                    + Vec3::new(d.x, 0.0, d.y) * 0.002,
            ),
        );
        o.add(
            "stay",
            place(
                gen::brick(Vec3::new(0.035, w - 0.06, 0.005), 0.0015),
                quat,
                Vec3::new(a.x, -0.01, a.y)
                    + Vec3::new(down.x, 0.0, down.y) * 0.02
                    + Vec3::new(d.x, 0.0, d.y) * 0.007,
            ),
        );
    }
    if f.side == Side::Right {
        o.mirror_y();
    }
    o.0
}

// ---------------------------------------------------------------------------
// dump_body and tailgate

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum RibStyle {
    #[default]
    Box,
    Flat,
    None,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct DumpBody {
    pub length: f64,
    pub width: f64,
    // Side height above the floor at the front.
    pub height: f64,
    // The floor rises toward the rear by this.
    pub floor_rake_deg: f64,
    // Uprights per side.
    pub ribs: usize,
    pub rib_style: RibStyle,
    // Top rail section height.
    pub top_rail: f64,
    // Length of the guard over the cab (0 = none).
    pub cab_guard: f64,
    // The headboard stands this much above the sides.
    pub headboard_extra: f64,
    // A rail along the sides at mid height.
    pub mid_rail: bool,
    // Tip hinge distance from the front (default: length - 0.5).
    pub hinge_x: Option<f64>,
    // Hoist lug distance from the front.
    pub hoist_x: f64,
    // Depth of the longitudinal sills under the floor.
    pub sill: f64,
}

impl Default for DumpBody {
    fn default() -> Self {
        Self {
            length: 4.2,
            width: 2.3,
            height: 0.9,
            floor_rake_deg: 0.0,
            ribs: 6,
            rib_style: RibStyle::Box,
            top_rail: 0.09,
            cab_guard: 0.5,
            headboard_extra: 0.25,
            mid_rail: true,
            hinge_x: None,
            hoist_x: 1.4,
            sill: 0.14,
        }
    }
}

const PLATE: f32 = 0.012;

impl DumpBody {
    pub fn check(&self) -> Result<(), String> {
        within("length", self.length, 1.0, 12.0)?;
        within("width", self.width, 0.8, 6.0)?;
        within("height", self.height, 0.2, 3.0)?;
        within("floor_rake_deg", self.floor_rake_deg, 0.0, 15.0)?;
        if (self.floor_rake_deg.to_radians().tan() * self.length) > self.height - 0.15 {
            return Err("floor_rake_deg lifts the floor to the top of the sides: lower it".into());
        }
        count("ribs", self.ribs, 0, 16)?;
        within("top_rail", self.top_rail, 0.04, 0.3)?;
        within("cab_guard", self.cab_guard, 0.0, 2.5)?;
        within("headboard_extra", self.headboard_extra, 0.0, 1.5)?;
        within("sill", self.sill, 0.06, 0.5)?;
        within("hoist_x", self.hoist_x, 0.3, self.length - 0.3)?;
        if let Some(x) = self.hinge_x {
            within("hinge_x", x, 0.5 * self.length, self.length - 0.1)?;
        }
        Ok(())
    }

    fn rake(&self) -> f32 {
        (self.floor_rake_deg as f32).to_radians().tan()
    }

    /// Floor top at x (x <= 0: the body runs from 0 back to -length).
    fn floor_z(&self, x: f32) -> f32 {
        self.sill as f32 + PLATE + self.rake() * (-x)
    }

    fn top_z(&self) -> f32 {
        self.sill as f32 + PLATE + self.height as f32
    }

    fn hinge(&self) -> f32 {
        -(self.hinge_x.unwrap_or(self.length - 0.5) as f32)
    }

    fn sill_y(&self) -> f32 {
        (0.19 * self.width as f32).clamp(0.25, 0.6)
    }

    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        let (l, hw) = (self.length as f32, 0.5 * self.width as f32);
        let sy = self.sill_y();
        let hx = self.hinge();
        named(vec![
            ("tip_pin_l", Vec3::new(hx, sy, -0.055)),
            ("tip_pin_r", Vec3::new(hx, -sy, -0.055)),
            ("hoist_lug", Vec3::new(-(self.hoist_x as f32), 0.0, 0.035)),
            (
                "tailgate_pivot_l",
                Vec3::new(-l - 0.045, hw + 0.03, self.top_z() + 0.03),
            ),
            (
                "tailgate_pivot_r",
                Vec3::new(-l - 0.045, -hw - 0.03, self.top_z() + 0.03),
            ),
            (
                "tailgate_latch_l",
                Vec3::new(-l - 0.045, hw + 0.03, self.floor_z(-l) + 0.06),
            ),
            (
                "tailgate_latch_r",
                Vec3::new(-l - 0.045, -hw - 0.03, self.floor_z(-l) + 0.06),
            ),
            (
                "floor_centre",
                Vec3::new(-0.5 * l, 0.0, self.floor_z(-0.5 * l)),
            ),
        ])
    }
}

impl DumpBody {
    /// The load slides along the floor and rubs the inside walls.
    pub(crate) fn rub(&self) -> vs_scene::Rub {
        let (l, hw) = (self.length as f32, 0.5 * self.width as f32);
        let (z0, z1) = (self.floor_z(0.0).min(self.floor_z(-l)), self.top_z());
        vs_scene::Rub {
            node: 0,
            origin: [-0.5 * l, 0.0, self.floor_z(-0.5 * l)],
            along: [-1.0, 0.0, 0.0],
            up: [0.0, 0.0, 1.0],
            reach: l,
            height: z1 - z0,
            bed: Some([[-l, -hw, z0], [0.0, hw, z1]]),
            hollow: None,
        }
    }
}

/// The part of a body plate's thickness that is its load side.
const LOAD: f32 = 0.004;

pub(crate) fn dump_body(d: &DumpBody) -> Vec<(String, MeshData)> {
    let mut o = Out::default();
    let (l, w, hw) = (d.length as f32, d.width as f32, 0.5 * d.width as f32);
    let hs = d.sill as f32;
    let top = d.top_z();
    let rk = d.rake();
    let fz = |x: f32| d.floor_z(x);
    let v2 = Vec2::new;
    // Floor plate: painted below, its load side a role of its own.
    for (role, a, b, e) in [
        ("paint", 0.0, PLATE - LOAD, 0.0),
        ("inside", PLATE - LOAD - 0.001, PLATE, 0.0015),
    ] {
        o.add(
            role,
            xz(
                &[
                    v2(-e, hs + a),
                    v2(-l + e, fz(-l) - PLATE + a),
                    v2(-l + e, fz(-l) - PLATE + b),
                    v2(-e, hs + b),
                ],
                &[],
                0.0,
                w - 2.0 * e,
                0.001,
            ),
        );
    }
    // Longitudinal sills (deeper at the rear when the floor rakes).
    let sy = d.sill_y();
    for s in [1.0f32, -1.0] {
        o.add(
            "paint",
            xz(
                &[
                    v2(-0.02, 0.0),
                    v2(-l + 0.05, 0.0),
                    v2(-l + 0.05, fz(-l + 0.05) - PLATE + 0.004),
                    v2(-0.02, hs + 0.004),
                ],
                &[],
                s * sy,
                0.1,
                0.006,
            ),
        );
    }
    // Rib stations along the body.
    let nr = d.ribs;
    let rib_x: Vec<f32> = (0..nr)
        .map(|k| -l * (k as f32 + 1.0) / (nr as f32 + 1.0))
        .collect();
    // Cross bearers under the floor at each station, between and beyond
    // the sills.
    let mut stations = rib_x.clone();
    stations.push(-0.06);
    stations.push(-l + 0.12);
    for &x in &stations {
        let zt = fz(x) - PLATE + 0.004;
        let zb = (zt - 0.09).max(0.01);
        for (a, b) in [
            (-sy + 0.046, sy - 0.046),
            (sy + 0.046, hw - 0.02),
            (-hw + 0.02, -sy - 0.046),
        ] {
            o.add(
                "paint",
                boxed(
                    Vec3::new(x - 0.035, a, zb),
                    Vec3::new(x + 0.035, b, zt),
                    0.004,
                ),
            );
        }
    }
    let rail = d.top_rail as f32;
    let rd = 0.07;
    for s in [1.0f32, -1.0] {
        let yi = s * (hw - PLATE);
        let yo = s * hw;
        let ord = |a: f32, b: f32| (a.min(b), a.max(b));
        // Side sheet, its load side a role of its own.
        for (role, a, b, e) in [
            ("paint", yo, yi + s * LOAD, 0.0),
            ("inside", yi + s * (LOAD + 0.001), yi, 0.0015),
        ] {
            o.add(
                role,
                xz(
                    &[
                        v2(-e, hs + 0.002 + e),
                        v2(-l + e, fz(-l) - PLATE + 0.002 + e),
                        v2(-l + e, top - e),
                        v2(-e, top - e),
                    ],
                    &[],
                    0.5 * (a + b),
                    (a - b).abs(),
                    0.001,
                ),
            );
        }
        let (y0, y1) = ord(yo - s * 0.004, yo + s * rd);
        // Top rail and bottom rub rail.
        o.add(
            "paint",
            boxed(
                Vec3::new(-l + 0.005, y0, top - rail),
                Vec3::new(-0.005, y1, top + 0.012),
                0.008,
            ),
        );
        let (b0, b1) = ord(yo - s * 0.004, yo + s * 0.055);
        o.add(
            "paint",
            xz(
                &[
                    v2(-0.01, hs - 0.03),
                    v2(-l + 0.01, fz(-l) - PLATE - 0.03),
                    v2(-l + 0.01, fz(-l) + 0.045),
                    v2(-0.01, hs + PLATE + 0.045),
                ],
                &[],
                0.5 * (b0 + b1),
                b1 - b0,
                0.008,
            ),
        );
        // Uprights.
        let (rw, rdp) = match d.rib_style {
            RibStyle::Box => (0.075, 0.05),
            RibStyle::Flat => (0.09, 0.014),
            RibStyle::None => (0.0, 0.0),
        };
        let mut posts: Vec<f32> = Vec::new();
        if d.rib_style != RibStyle::None {
            for &x in &rib_x {
                let (u0, u1) = ord(yo - s * 0.004, yo + s * rdp);
                o.add(
                    "paint",
                    boxed(
                        Vec3::new(x - 0.5 * rw, u0, fz(x) + 0.041),
                        Vec3::new(x + 0.5 * rw, u1, top - rail + 0.004),
                        if d.rib_style == RibStyle::Box {
                            0.008
                        } else {
                            0.003
                        },
                    ),
                );
                posts.push(x);
            }
        }
        // Mid rail in lengths between the uprights; a rope hook in each bay.
        let mut edges = vec![0.0 - 0.02];
        for &x in &posts {
            edges.push(x + 0.5 * rw);
            edges.push(x - 0.5 * rw);
        }
        edges.push(-l + 0.02);
        for bay in edges.chunks(2) {
            let (xa, xb) = (bay[0], bay[1]);
            if xa - xb < 0.12 {
                continue;
            }
            let xm = 0.5 * (xa + xb);
            let zm = 0.5 * (fz(xm) + top - rail) + 0.02;
            if d.mid_rail {
                let (m0, m1) = ord(yo - s * 0.004, yo + s * 0.03);
                let e = if posts.is_empty() { 0.0 } else { 0.004 };
                o.add(
                    "paint",
                    boxed(
                        Vec3::new(xb - e, m0, zm - 0.03),
                        Vec3::new(xa + e, m1, zm + 0.03),
                        0.006,
                    ),
                );
            }
            let zh = top - rail - 0.09;
            if zh > zm + 0.08 {
                let (h0, h1) = ord(yo - s * 0.003, yo + s * 0.03);
                o.add(
                    "metal",
                    boxed(
                        Vec3::new(xm - 0.03, h0, zh - 0.012),
                        Vec3::new(xm + 0.03, h1, zh + 0.012),
                        0.004,
                    ),
                );
                o.add(
                    "metal",
                    boxed(
                        Vec3::new(
                            xm - 0.008,
                            h0.min(h1 - 0.001) + if s > 0.0 { 0.02 } else { -0.0 },
                            zh - 0.05,
                        ),
                        Vec3::new(
                            xm + 0.008,
                            h0.min(h1 - 0.001) + if s > 0.0 { 0.034 } else { 0.014 },
                            zh + 0.004,
                        ),
                        0.003,
                    ),
                );
            }
        }
        // Rear corner post with the tailgate's pivot boss and latch lug.
        let (p0, p1) = ord(yo - s * 0.004, yo + s * 0.075);
        o.add(
            "paint",
            boxed(
                Vec3::new(-l - 0.005, p0, fz(-l) - PLATE - 0.03),
                Vec3::new(-l + 0.085, p1, top + 0.014),
                0.008,
            ),
        );
        // Flange beside the tailgate's edge: no daylight round it. The
        // blocks at the pivot and the latch take the pins.
        let (f0, f1) = ord(yo + s * 0.002, yo + s * 0.016);
        for (z0, z1) in [
            (fz(-l) - PLATE - 0.028, fz(-l) + 0.03),
            (fz(-l) + 0.09, top - 0.055),
        ] {
            o.add(
                "paint",
                boxed(
                    Vec3::new(-l - 0.06, f0, z0),
                    Vec3::new(-l + 0.004, f1, z1),
                    0.003,
                ),
            );
        }
        let piv = Vec3::new(-l - 0.045, yo + s * 0.03, top + 0.03);
        o.add(
            "paint",
            boxed(
                Vec3::new(-l - 0.085, p0, top - 0.06),
                Vec3::new(-l + 0.01, p1, top + 0.045),
                0.012,
            ),
        );
        // A bored boss on the block's outer face.
        o.add(
            "metal",
            place(
                gen::ring(0.019, 0.034, -0.003, 0.012, 20),
                Quat::from_rotation_x(-s * FRAC_PI_2),
                Vec3::new(piv.x, yo + s * 0.075, piv.z),
            ),
        );
        let lat = Vec3::new(-l - 0.045, yo + s * 0.03, fz(-l) + 0.06);
        o.add(
            "metal",
            boxed(
                Vec3::new(-l - 0.075, p0 + 0.004, lat.z - 0.035),
                Vec3::new(-l + 0.004, p1 - 0.004, lat.z + 0.035),
                0.006,
            ),
        );
        // Tip hinge: lug under the sill with a bored boss.
        let hx = d.hinge();
        let zs = fz(hx) - PLATE;
        let ys = s * sy;
        o.add(
            "paint",
            xz(
                &round_convex(
                    &[
                        v2(hx - 0.11, 0.02),
                        v2(hx - 0.05, -0.105),
                        v2(hx + 0.05, -0.105),
                        v2(hx + 0.11, 0.02),
                    ],
                    0.04,
                ),
                &[],
                ys,
                0.06,
                0.005,
            ),
        );
        let _ = zs;
        for side in [1.0f32, -1.0] {
            o.add(
                "metal",
                place(
                    gen::ring(0.024, 0.045, -0.003, 0.014, 24),
                    Quat::from_rotation_x(-side * FRAC_PI_2),
                    Vec3::new(hx, ys + side * 0.03, -0.055),
                ),
            );
        }
    }
    // Headboard with uprights and the cab guard.
    let hb_top = top + d.headboard_extra as f32;
    for (role, a, b, e) in [
        ("inside", -PLATE, LOAD + 0.001 - PLATE, 0.0015),
        ("paint", LOAD - PLATE, 0.0, 0.0),
    ] {
        o.add(
            role,
            boxed(
                Vec3::new(a, -hw + 0.002 + e, hs + 0.002 + e),
                Vec3::new(b, hw - 0.002 - e, hb_top - e),
                0.001,
            ),
        );
    }
    o.add(
        "paint",
        boxed(
            Vec3::new(-0.05, -hw - 0.066, hb_top - 0.07),
            Vec3::new(0.03, hw + 0.066, hb_top + 0.012),
            0.008,
        ),
    );
    let nh = ((w / 0.6).round() as usize).clamp(2, 6);
    for k in 0..nh {
        let y = -hw + w * (k as f32 + 0.5) / nh as f32;
        o.add(
            "paint",
            boxed(
                Vec3::new(-0.004, y - 0.04, hs + 0.03),
                Vec3::new(0.05, y + 0.04, hb_top - 0.066),
                0.008,
            ),
        );
    }
    let cg = d.cab_guard as f32;
    if cg > 0.05 {
        o.add(
            "paint",
            boxed(
                Vec3::new(0.026, -hw - 0.02, hb_top - 0.012),
                Vec3::new(cg, hw + 0.02, hb_top + 0.004),
                0.003,
            ),
        );
        // Lip round the guard and gussets back to the headboard.
        o.add(
            "paint",
            boxed(
                Vec3::new(cg - 0.012, -hw - 0.02, hb_top - 0.07),
                Vec3::new(cg + 0.004, hw + 0.02, hb_top + 0.004),
                0.003,
            ),
        );
        for s in [1.0f32, -1.0] {
            let y = s * (hw + 0.014);
            o.add(
                "paint",
                xz(
                    &[
                        v2(0.02, hb_top - 0.3f32.min(0.8 * (hb_top - hs))),
                        v2(cg - 0.006, hb_top - 0.066),
                        v2(cg - 0.006, hb_top),
                        v2(0.02, hb_top),
                    ],
                    &[],
                    y,
                    0.012,
                    0.002,
                ),
            );
        }
    }
    // Hoist lug: two plates under the floor with a pin between them, on a
    // bearer across the sills.
    let xh = -(d.hoist_x as f32);
    let zt = fz(xh) - PLATE + 0.004;
    o.add(
        "paint",
        boxed(
            Vec3::new(xh - 0.07, -sy + 0.046, (zt - 0.1).max(0.02)),
            Vec3::new(xh + 0.07, sy - 0.046, zt),
            0.006,
        ),
    );
    for s in [1.0f32, -1.0] {
        o.add(
            "paint",
            xz(
                &round_convex(
                    &[
                        v2(xh - 0.085, zt - 0.03),
                        v2(xh - 0.045, -0.02),
                        v2(xh + 0.045, -0.02),
                        v2(xh + 0.085, zt - 0.03),
                    ],
                    0.035,
                ),
                &[],
                s * 0.05,
                0.02,
                0.004,
            ),
        );
    }
    o.add(
        "metal",
        place(
            gen::rcyl(0.022, -0.056, 0.056, 0.003, 20),
            gen::q_y(),
            Vec3::new(xh, 0.0, 0.035),
        ),
    );
    let _ = rk;
    o.0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Tailgate {
    pub width: f64,
    pub height: f64,
    // Uprights between the side frames.
    pub ribs: usize,
    // Rails between top and bottom frames.
    pub rails: usize,
}

impl Default for Tailgate {
    fn default() -> Self {
        Self {
            width: 2.3,
            height: 0.9,
            ribs: 2,
            rails: 2,
        }
    }
}

impl Tailgate {
    pub fn check(&self) -> Result<(), String> {
        within("width", self.width, 0.8, 6.0)?;
        within("height", self.height, 0.2, 3.0)?;
        count("ribs", self.ribs, 0, 8)?;
        count("rails", self.rails, 0, 5)
    }

    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        let hw = 0.5 * self.width as f32;
        let h = self.height as f32;
        named(vec![
            ("pivot_l", Vec3::new(0.0, hw + 0.03, 0.0)),
            ("pivot_r", Vec3::new(0.0, -hw - 0.03, 0.0)),
            ("latch_l", Vec3::new(0.0, hw + 0.03, -h + 0.03)),
            ("latch_r", Vec3::new(0.0, -hw - 0.03, -h + 0.03)),
        ])
    }
}

pub(crate) fn tailgate(t: &Tailgate) -> Vec<(String, MeshData)> {
    let mut o = Out::default();
    let (hw, h) = (0.5 * t.width as f32 - 0.008, t.height as f32);
    // Sheet just behind the pivot line, frame and ribs on the outside (-X).
    let xs = 0.012;
    for (role, a, b, e) in [
        ("paint", 0.0, PLATE - LOAD, 0.0),
        ("inside", PLATE - LOAD - 0.001, PLATE, 0.0015),
    ] {
        o.add(
            role,
            boxed(
                Vec3::new(xs + a, -hw + 0.004 + e, -h - 0.03 + e),
                Vec3::new(xs + b, hw - 0.004 - e, 0.02 - e),
                0.001,
            ),
        );
    }
    let fd = 0.055;
    let x0 = xs + 0.004 - fd;
    // Frame: top tube carrier, bottom, sides.
    o.add(
        "paint",
        boxed(
            Vec3::new(x0, -hw, -0.045),
            Vec3::new(xs + 0.004, hw, 0.04),
            0.01,
        ),
    );
    o.add(
        "paint",
        boxed(
            Vec3::new(x0, -hw, -h - 0.04),
            Vec3::new(xs + 0.004, hw, -h + 0.04),
            0.01,
        ),
    );
    for s in [1.0f32, -1.0] {
        let (a, b) = if s > 0.0 {
            (hw - 0.08, hw)
        } else {
            (-hw, -hw + 0.08)
        };
        o.add(
            "paint",
            boxed(
                Vec3::new(x0 + 0.004, a, -h + 0.036),
                Vec3::new(xs + 0.004, b, -0.041),
                0.008,
            ),
        );
        // Trunnion and latch pin.
        o.add(
            "metal",
            place(
                gen::rcyl(0.018, -0.03, 0.1, 0.003, 18),
                Quat::from_rotation_x(-s * FRAC_PI_2),
                Vec3::new(0.0, s * hw, 0.0),
            ),
        );
        o.add(
            "metal",
            place(
                gen::rcyl(0.014, -0.03, 0.07, 0.003, 16),
                Quat::from_rotation_x(-s * FRAC_PI_2),
                Vec3::new(0.0, s * hw, -h + 0.03),
            ),
        );
    }
    // Uprights full height; rails in lengths between them.
    let nr = t.ribs;
    let ys: Vec<f32> = (0..nr)
        .map(|k| -hw + 2.0 * hw * (k as f32 + 1.0) / (nr as f32 + 1.0))
        .collect();
    for &y in &ys {
        o.add(
            "paint",
            boxed(
                Vec3::new(x0 + 0.008, y - 0.035, -h + 0.036),
                Vec3::new(xs + 0.004, y + 0.035, -0.041),
                0.008,
            ),
        );
    }
    let mut edges = vec![-hw + 0.08];
    for &y in &ys {
        edges.push(y - 0.035);
        edges.push(y + 0.035);
    }
    edges.push(hw - 0.08);
    for k in 0..t.rails {
        let z = -h * (k as f32 + 1.0) / (t.rails as f32 + 1.0);
        for bay in edges.chunks(2) {
            if bay[1] - bay[0] < 0.08 {
                continue;
            }
            o.add(
                "paint",
                boxed(
                    Vec3::new(x0 + 0.016, bay[0] - 0.004, z - 0.03),
                    Vec3::new(xs + 0.004, bay[1] + 0.004, z + 0.03),
                    0.006,
                ),
            );
        }
    }
    o.0
}

// ---------------------------------------------------------------------------
// cab_shell

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct CabShell {
    pub width: f64,
    // Front to rear at the floor.
    pub depth: f64,
    pub height: f64,
    // The front leans back by this.
    pub front_rake_deg: f64,
    // Pillar width between the openings.
    pub pillar: f64,
    // Radius of the corner pillars.
    pub corner: f64,
    pub door_side: Side,
    // Doors on both sides, as on a truck (door_side is then of no matter).
    pub both_doors: bool,
    // Which edge of a door the hinges are on; the handle is at the other.
    pub hinges: DoorHinges,
    // A second pane low in the front, under a cross bar.
    pub lower_front_pane: bool,
    // A pane in the door's lower half.
    pub door_half_pane: bool,
    pub rear_window: bool,
    pub roof_crown: f64,
    pub roof_overhang: f64,
    // Height of the waist (lower edge of the main windows).
    pub sill: f64,
    pub handle_height: f64,
    // Length of the door opening (0 = from the depth). A long one leaves no
    // room for the small window behind it.
    pub door_length: f64,
    // Trim panels on the inside: walls, pillars, roof, door cards.
    pub lining: bool,
    // One tall windscreen almost to the floor and a full-length pane in
    // each door, as on a present-day loader or hauler.
    pub full_glass: bool,
    // The roof cap's thickness.
    pub roof_thickness: f64,
    // Wipers on the front and rear glass.
    pub wipers: bool,
}

impl Default for CabShell {
    fn default() -> Self {
        Self {
            width: 1.0,
            depth: 1.5,
            height: 1.65,
            front_rake_deg: 8.0,
            pillar: 0.07,
            corner: 0.07,
            door_side: Side::Left,
            both_doors: false,
            hinges: DoorHinges::Rear,
            lower_front_pane: true,
            door_half_pane: true,
            rear_window: true,
            roof_crown: 0.03,
            roof_overhang: 0.03,
            sill: 0.75,
            handle_height: 0.9,
            door_length: 0.0,
            lining: false,
            full_glass: false,
            roof_thickness: 0.07,
            wipers: false,
        }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum DoorHinges {
    #[default]
    Rear,
    Front,
}

const WALL: f32 = 0.04;

struct CabLay {
    hw: f32,
    hd: f32,
    h: f32,
    tan: f32,
    cos: f32,
    r: f32,
    p: f32,
    /// Wall top (just inside the roof).
    zt: f32,
    waist: f32,
    /// x of the door's rear edge at the floor.
    xb: f32,
}

impl CabShell {
    pub fn check(&self) -> Result<(), String> {
        within("width", self.width, 0.7, 3.0)?;
        within("depth", self.depth, 0.9, 3.5)?;
        within("height", self.height, 1.2, 2.6)?;
        within("front_rake_deg", self.front_rake_deg, 0.0, 25.0)?;
        within("pillar", self.pillar, 0.04, 0.16)?;
        within("corner", self.corner, 0.03, 0.16)?;
        within("roof_crown", self.roof_crown, 0.0, 0.1)?;
        within("roof_overhang", self.roof_overhang, 0.0, 0.2)?;
        within("roof_thickness", self.roof_thickness, 0.05, 0.2)?;
        within("sill", self.sill, 0.3, self.height - 0.6)?;
        if self.door_length != 0.0 {
            let most = self.depth - 2.0 * self.corner - 1.2 * self.pillar - 0.06;
            within("door_length", self.door_length, 0.45, most)?;
        }
        within("handle_height", self.handle_height, 0.3, self.height - 0.3)
    }

    fn lay(&self) -> CabLay {
        let a = (self.front_rake_deg as f32).to_radians();
        let (hd, h) = (0.5 * self.depth as f32, self.height as f32);
        let door = if self.door_length > 0.0 {
            self.door_length as f32
        } else {
            (0.56 * self.depth as f32).clamp(0.55, 0.85)
        };
        CabLay {
            hw: 0.5 * self.width as f32,
            hd,
            h,
            tan: a.tan(),
            cos: a.cos(),
            r: self.corner as f32,
            p: self.pillar as f32,
            zt: h - self.roof_crown as f32 - self.roof_thickness as f32 + 0.012,
            waist: self.sill as f32,
            xb: hd - self.corner as f32 / a.cos() - self.pillar as f32 * 0.6 - door,
        }
    }

    fn roof(&self) -> Slab {
        let l = self.lay();
        let oh = self.roof_overhang as f32;
        let roof_z1 = l.h - self.roof_crown as f32;
        let roof_t = self.roof_thickness as f32;
        Slab {
            top_r: (0.45 * roof_t).max(0.03),
            bot_r: 0.012,
            crown: self.roof_crown as f32,
            ..Slab::new(
                rrect(
                    -l.hd - oh,
                    self.front_x(roof_z1 - roof_t) + oh + 0.03,
                    -l.hw - oh,
                    l.hw + oh,
                    l.r + oh,
                ),
                roof_z1 - roof_t,
                roof_z1,
            )
        }
    }

    /// x of the middle of the door handle.
    fn handle_x(&self) -> f32 {
        let l = self.lay();
        match self.hinges {
            DoorHinges::Rear => {
                self.front_x(self.handle_height as f32) - l.r / l.cos - l.p * 0.6 - 0.1
            }
            DoorHinges::Front => l.xb + 0.1,
        }
    }

    /// x of the front face (outside) at height z.
    fn front_x(&self, z: f32) -> f32 {
        let l = self.lay();
        l.hd - l.tan * z
    }

    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        let l = self.lay();
        let ds = match self.door_side {
            Side::Left => 1.0,
            Side::Right => -1.0,
        };
        let hh = self.handle_height as f32;
        let fx = |z: f32| self.front_x(z);
        let (_, rb) = self.roof().build(&[]);
        let on = |x: f32, y: f32| rb.on_top(Vec2::new(x, y));
        let wz = if self.full_glass { 0.16 } else { l.waist } - 0.03;
        named(vec![
            ("seat_mount", Vec3::new(-0.3 * l.hd, 0.0, 0.02)),
            ("door_handle", Vec3::new(self.handle_x(), ds * l.hw, hh)),
            ("wiper_pivot", Vec3::new(fx(wz), 0.0, wz)),
            (
                "mirror_l",
                Vec3::new(fx(0.75 * l.h) - l.r, l.hw, 0.75 * l.h),
            ),
            (
                "mirror_r",
                Vec3::new(fx(0.75 * l.h) - l.r, -l.hw, 0.75 * l.h),
            ),
            ("roof_light_l", on(fx(l.h) - 0.05, 0.6 * l.hw)),
            ("roof_light_r", on(fx(l.h) - 0.05, -0.6 * l.hw)),
            ("roof_centre", on(0.5 * (fx(l.h) - l.hd), 0.0)),
            ("beacon", on(-l.hd + 0.2, 0.0)),
        ])
    }
}

/// A parked wiper in a wall's own plane (see `glazing`): its spindle under
/// the glass at (`u`, `v0`), the arm up over it, the blade on the pane.
fn wiper(u: f32, v0: f32, v1: f32) -> Vec<MeshData> {
    let face = 0.5 * WALL;
    let pane = face - 0.0105;
    let h = v1 - v0;
    let (b0, b1) = (v0 + 0.14 * h, v0 + 0.8 * h);
    let bar = |lo: Vec3, hi: Vec3, b: f32| boxed(lo, hi, b);
    let ym = 0.5 * (b0 + b1);
    let mut arm = gen::at(
        gen::rcyl(0.019, -0.003, 0.034, 0.005, 20),
        Vec3::new(u, v0 - 0.032, face),
    );
    merge(
        &mut arm,
        bar(
            Vec3::new(u - 0.0085, v0 - 0.034, face + 0.018),
            Vec3::new(u + 0.0085, ym + 0.02, face + 0.027),
            0.002,
        ),
    );
    merge(
        &mut arm,
        bar(
            Vec3::new(u - 0.006, b0 + 0.06, face + 0.008),
            Vec3::new(u + 0.006, b1 - 0.06, face + 0.0185),
            0.002,
        ),
    );
    let blade = bar(
        Vec3::new(u - 0.0035, b0, pane - 0.0005),
        Vec3::new(u + 0.0035, b1, face + 0.009),
        0.001,
    );
    vec![arm, blade]
}

/// A window in a wall: the seal ring and the pane, in the wall's own
/// plane (w = 0 at the wall's middle, outside toward +w).
fn glazing(hole: &[Vec2], r: f32) -> (MeshData, MeshData) {
    let seal = crate::profile::prism(
        &round_convex(&offset_convex(hole, -0.0012), (r - 0.0012).max(0.005)),
        &[round_convex(
            &offset_convex(hole, -0.014),
            (r - 0.014).max(0.004),
        )],
        0.014,
        0.004,
    );
    let pane = crate::profile::prism(
        &round_convex(&offset_convex(hole, -0.0148), (r - 0.0148).max(0.003)),
        &[],
        0.005,
        0.0,
    );
    let z = 0.5 * WALL - 0.005 - 0.007;
    (
        gen::at(seal, Vec3::new(0.0, 0.0, z)),
        gen::at(pane, Vec3::new(0.0, 0.0, z - 0.001)),
    )
}

/// Thickness of the trim panels inside a cab.
const LINE_T: f32 = 0.012;

/// A trim panel on the inside of a wall (same plane as `glazing`: w = 0 at
/// the wall's middle), with a surround running out to the seal of each
/// window.
fn lining(outline: &[Vec2], holes: &[Vec<Vec2>], panes: &[Vec<Vec2>], r: f32) -> MeshData {
    let w = -0.5 * WALL - 0.5 * LINE_T + 0.001;
    let mut m = gen::at(
        crate::profile::prism(outline, holes, LINE_T, 0.003),
        Vec3::new(0.0, 0.0, w),
    );
    for p in panes {
        let ring = crate::profile::prism(
            &round_convex(&offset_convex(p, 0.012), r + 0.012),
            &[round_convex(
                &offset_convex(p, -0.009),
                (r - 0.009).max(0.005),
            )],
            0.008,
            0.003,
        );
        merge(&mut m, gen::at(ring, Vec3::new(0.0, 0.0, w - 0.0095)));
        let reveal = crate::profile::prism(
            &round_convex(&offset_convex(p, -0.0015), (r - 0.0015).max(0.005)),
            &[round_convex(
                &offset_convex(p, -0.0085),
                (r - 0.0085).max(0.004),
            )],
            0.032,
            0.001,
        );
        merge(&mut m, gen::at(reveal, Vec3::new(0.0, 0.0, -0.0165)));
    }
    m
}

/// A trim cover on the cab side of a round corner pillar: a slice of a
/// slightly larger post, from `a` to `b` (horizontal sections), facing
/// (dx, dy).
fn pillar_cover(a: Vec3, b: Vec3, r: f32, dx: f32, dy: f32) -> MeshData {
    let n = 14;
    let mid = dy.atan2(dx);
    let ring = |c: Vec3| -> Vec<Vec3> {
        (0..=n)
            .map(|i| {
                let t = mid + (i as f32 / n as f32 - 0.5) * 1.15 * PI;
                c + Vec3::new(t.cos(), t.sin(), 0.0) * r
            })
            .collect()
    };
    let (ra, rb) = (ring(a), ring(b));
    let mut m = MeshData::default();
    m.positions
        .extend(ra.iter().chain(&rb).map(|p| p.to_array()));
    let k = (n + 1) as u32;
    for i in 0..k {
        let j = (i + 1) % k;
        m.indices.extend([i, j, j + k, i, j + k, i + k]);
    }
    for i in 1..k - 1 {
        m.indices.extend([0, i + 1, i]);
        m.indices.extend([k, k + i, k + i + 1]);
    }
    m.normals = (0..2 * k)
        .map(|i| {
            let t = mid + ((i % k) as f32 / n as f32 - 0.5) * 1.15 * PI;
            [t.cos(), t.sin(), 0.0]
        })
        .collect();
    m
}

pub(crate) fn cab_shell(c: &CabShell) -> Vec<(String, MeshData)> {
    let l = c.lay();
    let mut o = Out::default();
    let v2 = Vec2::new;
    let rw = (0.8 * l.r).max(0.03);
    let fx = |z: f32| c.front_x(z);
    let back = l.r / l.cos;
    // ---- Side walls, drawn as the right-hand one (outside toward -Y),
    // mirrored for the left.
    let side_outline = vec![
        v2(-l.hd + l.r, 0.0),
        v2(fx(0.0) - back, 0.0),
        v2(fx(l.zt) - back, l.zt),
        v2(-l.hd + l.r, l.zt),
    ];
    let head = l.zt - l.p - 0.01;
    // Front edge of the openings: the corner pillar plus a little.
    let fe = |z: f32| fx(z) - back - 0.6 * l.p;
    let rear_edge = -l.hd + l.r + 0.6 * l.p;
    let quarter = vec![
        v2(rear_edge, l.waist),
        v2(l.xb - l.p, l.waist),
        v2(l.xb - l.p, head),
        v2(rear_edge, head),
    ];
    let has_quarter = l.xb - l.p - rear_edge > 0.16;
    let front_win = vec![
        v2(l.xb, l.waist),
        v2(fe(l.waist), l.waist),
        v2(fe(head), head),
        v2(l.xb, head),
    ];
    let door_open = vec![
        v2(l.xb, 0.05),
        v2(fe(0.05), 0.05),
        v2(fe(head + 0.02), head + 0.02),
        v2(l.xb, head + 0.02),
    ];
    let to_side =
        |m: MeshData, y: f32| place(m, Quat::from_rotation_x(FRAC_PI_2), Vec3::new(0.0, y, 0.0));
    let yw = -(l.hw - 0.5 * WALL);
    for side in [Side::Right, Side::Left] {
        let is_door = c.both_doors || side == c.door_side;
        let mut paint = MeshData::default();
        let mut leaf = MeshData::default();
        let mut seal = MeshData::default();
        let mut glass = MeshData::default();
        let mut trim = MeshData::default();
        let mut line = MeshData::default();
        let mut holes: Vec<Vec<Vec2>> = Vec::new();
        let mut panes: Vec<Vec<Vec2>> = Vec::new();
        if has_quarter {
            holes.push(round_convex(&quarter, rw));
            panes.push(quarter.clone());
        }
        if is_door {
            holes.push(round_convex(&door_open, 0.035));
        } else {
            holes.push(round_convex(&front_win, rw));
            panes.push(front_win.clone());
        }
        merge(
            &mut paint,
            to_side(
                crate::profile::prism(&side_outline, &holes, WALL, 0.006),
                yw,
            ),
        );
        if c.lining {
            merge(
                &mut line,
                to_side(lining(&side_outline, &holes, &panes, rw), yw),
            );
        }
        for pn in &panes {
            let (s, g) = glazing(pn, rw);
            merge(&mut seal, to_side(s, yw));
            merge(&mut glass, to_side(g, yw));
        }
        if is_door {
            // The door: its own panel in the opening, a gap all round.
            let gap = 0.006;
            let door = offset_convex(&door_open, -gap);
            let mut dh: Vec<Vec<Vec2>> = Vec::new();
            let mut dp: Vec<Vec<Vec2>> = Vec::new();
            let dfe = |z: f32| fe(z) - gap - l.p * 0.8;
            let wd = if c.full_glass {
                0.05 + gap + 1.5 * l.p
            } else {
                l.waist
            };
            let upper = vec![
                v2(l.xb + gap + l.p * 0.8, wd),
                v2(dfe(wd), wd),
                v2(dfe(head - l.p * 0.6), head - l.p * 0.6),
                v2(l.xb + gap + l.p * 0.8, head - l.p * 0.6),
            ];
            dh.push(round_convex(&upper, rw * 0.8));
            dp.push(upper);
            if c.door_half_pane && l.waist > 0.5 && !c.full_glass {
                let lower = vec![
                    v2(l.xb + gap + l.p * 0.8, 0.05 + gap + l.p),
                    v2(dfe(0.2), 0.05 + gap + l.p),
                    v2(dfe(l.waist - l.p * 0.9), l.waist - l.p * 0.9),
                    v2(l.xb + gap + l.p * 0.8, l.waist - l.p * 0.9),
                ];
                dh.push(round_convex(&lower, rw * 0.8));
                dp.push(lower);
            }
            let dt = WALL - 0.006;
            let yd = -(l.hw - 0.5 * dt);
            merge(
                &mut leaf,
                to_side(
                    crate::profile::prism(&round_convex(&door, 0.03), &dh, dt, 0.005),
                    yd,
                ),
            );
            for pn in &dp {
                let (s, g) = glazing(pn, rw * 0.8);
                // Same depth behind the outer face as in the walls.
                merge(&mut seal, to_side(s, yw));
                merge(&mut glass, to_side(g, yw));
            }
            if c.lining {
                // The door's own card, clear of the opening's edge.
                let card = round_convex(&offset_convex(&door_open, -0.009), 0.03);
                merge(&mut line, to_side(lining(&card, &dh, &dp, rw * 0.8), yw));
                if c.hinges == DoorHinges::Front {
                    // Armrest and a pocket below it.
                    let (xa, xb) = (l.xb + 0.14, fe(l.waist) - 0.12);
                    let yi = -(l.hw - WALL - LINE_T + 0.002);
                    if xb - xa > 0.25 && l.waist > 0.6 {
                        // (On an all-glass door: a bar from frame to frame.)
                        let (z0, z1) = (l.waist - 0.2, l.waist - 0.13);
                        let far = fe(z0).min(fe(z1)) - gap - 0.012;
                        let bar = (z0, z1, 0.06, l.xb + gap + 0.012, far);
                        let on_card = [
                            (z0, z1, 0.06, xa, xb),
                            (0.12, 0.3, 0.045, 0.5 * (xa + xb) - 0.05, xb),
                        ];
                        let all: &[_] = if c.full_glass { &[bar] } else { &on_card };
                        for &(z0, z1, d, x0, xb) in all {
                            merge(
                                &mut line,
                                boxed(Vec3::new(x0, yi, z0), Vec3::new(xb, yi + d, z1), 0.012),
                            );
                        }
                    }
                }
            }
            // Two hinges on one edge, a handle near the other.
            let hinge_x = |z: f32| match c.hinges {
                DoorHinges::Rear => l.xb + 0.5 * gap,
                DoorHinges::Front => fe(z) - 0.5 * gap,
            };
            for z in [0.28 * l.zt, 0.8 * l.zt] {
                if let Ok(parts) = gen::expand(&Detail::Hinge(gen::Hinge {
                    length: 0.11,
                    diameter: 0.02,
                    knuckles: 3,
                    leaf_width: 0.045,
                })) {
                    let q = gen::frame(Vec3::X, Vec3::NEG_Y);
                    for (_, m) in parts {
                        merge(&mut trim, place(m, q, Vec3::new(hinge_x(z), -l.hw, z)));
                    }
                }
            }
            let hh = c.handle_height as f32;
            let handle = match c.hinges {
                DoorHinges::Rear => fe(hh) - gap - 0.1,
                DoorHinges::Front => l.xb + gap + 0.1,
            };
            if let Ok(parts) = gen::expand(&Detail::Latch(gen::Latch { length: 0.15 })) {
                let q = gen::frame(Vec3::X, Vec3::NEG_Y);
                for (_, m) in parts {
                    merge(&mut trim, place(m, q, Vec3::new(handle, -l.hw, hh)));
                }
            }
        }
        if side == Side::Left {
            for m in [
                &mut paint, &mut leaf, &mut seal, &mut glass, &mut trim, &mut line,
            ] {
                mirror_y(m);
            }
        }
        o.add("frame", paint);
        o.add("door", leaf);
        o.add("seal", seal);
        o.add("glass", glass);
        o.add("trim", trim);
        if c.lining {
            o.add("lining", line);
        }
    }
    // ---- Front wall, in its own raked plane: u across (+Y), v up the
    // rake, outside toward +w.
    let up = Vec3::new(-l.tan * l.cos, 0.0, l.cos);
    let out = Vec3::new(l.cos, 0.0, l.tan * l.cos);
    let qf = Quat::from_mat3(&glam::Mat3::from_cols(Vec3::Y, up, out));
    let slant = l.zt / l.cos;
    let fy = l.hw - l.r;
    let to_front = |m: MeshData| place(m, qf, Vec3::new(l.hd, 0.0, 0.0) - out * (0.5 * WALL));
    let vw = if c.full_glass { 0.16 } else { l.waist } / l.cos;
    let vh = head / l.cos;
    let wy = fy - 0.6 * l.p;
    let screen = vec![v2(-wy, vw), v2(wy, vw), v2(wy, vh), v2(-wy, vh)];
    let mut fholes = vec![round_convex(&screen, rw)];
    let mut fpanes = vec![screen];
    if c.lower_front_pane && l.waist > 0.45 && !c.full_glass {
        let low = vec![
            v2(-wy, 0.16),
            v2(wy, 0.16),
            v2(wy, vw - l.p),
            v2(-wy, vw - l.p),
        ];
        fholes.push(round_convex(&low, rw));
        fpanes.push(low);
    }
    o.add(
        "frame",
        to_front(crate::profile::prism(
            &[v2(-fy, 0.0), v2(fy, 0.0), v2(fy, slant), v2(-fy, slant)],
            &fholes,
            WALL,
            0.006,
        )),
    );
    // ---- Rear wall: u across (-Y), v up, outside toward -X.
    let qr = Quat::from_mat3(&glam::Mat3::from_cols(Vec3::NEG_Y, Vec3::Z, Vec3::NEG_X));
    let to_rear = |m: MeshData| place(m, qr, Vec3::new(-l.hd + 0.5 * WALL, 0.0, 0.0));
    let mut rholes = Vec::new();
    let mut rpanes = Vec::new();
    if c.rear_window {
        let rwin = vec![
            v2(-wy, l.waist + 0.1),
            v2(wy, l.waist + 0.1),
            v2(wy, head),
            v2(-wy, head),
        ];
        rholes.push(round_convex(&rwin, rw));
        rpanes.push(rwin);
    }
    if c.lining {
        o.add(
            "lining",
            to_front(lining(
                &[v2(-fy, 0.0), v2(fy, 0.0), v2(fy, slant), v2(-fy, slant)],
                &fholes,
                &fpanes,
                rw,
            )),
        );
        o.add(
            "lining",
            to_rear(lining(
                &[v2(-fy, 0.0), v2(fy, 0.0), v2(fy, l.zt), v2(-fy, l.zt)],
                &rholes,
                &rpanes,
                rw,
            )),
        );
        // Pillars and the roof.
        let rp = l.r + 0.006;
        for sy in [1.0f32, -1.0] {
            let y = sy * (l.hw - l.r);
            let (zl, zh) = (0.012, l.zt - 0.004);
            o.add(
                "lining",
                pillar_cover(
                    Vec3::new(fx(zl) - back, y, zl),
                    Vec3::new(fx(zh) - back, y, zh),
                    rp,
                    -1.0,
                    -sy,
                ),
            );
            o.add(
                "lining",
                pillar_cover(
                    Vec3::new(-l.hd + l.r, y, zl),
                    Vec3::new(-l.hd + l.r, y, zh),
                    rp,
                    1.0,
                    -sy,
                ),
            );
        }
        let zr = l.h - c.roof_crown as f32 - c.roof_thickness as f32;
        o.add("lining", {
            // Its corners are cut off just clear of the pillars.
            let (xa, xb) = (-l.hd + 0.5 * WALL, fx(zr) - 0.5 * WALL);
            let y = l.hw - 0.5 * WALL;
            let cut = (rp + 0.002) * std::f32::consts::SQRT_2 + 2.0 * l.r - WALL;
            let slack = back - l.r + 0.012 * l.tan;
            gen::bevel_prism(
                &[
                    v2(xa + cut, -y),
                    v2(xb - cut - slack, -y),
                    v2(xb, -y + cut + slack),
                    v2(xb, y - cut - slack),
                    v2(xb - cut - slack, y),
                    v2(xa + cut, y),
                    v2(xa, y - cut),
                    v2(xa, -y + cut),
                ],
                zr - 0.012,
                zr + 0.006,
                0.0,
                0.003,
            )
        });
    }
    for pn in &fpanes {
        let (s, g) = glazing(pn, rw);
        o.add("seal", to_front(s));
        o.add("glass", to_front(g));
    }
    o.add(
        "frame",
        to_rear(crate::profile::prism(
            &[v2(-fy, 0.0), v2(fy, 0.0), v2(fy, l.zt), v2(-fy, l.zt)],
            &rholes,
            WALL,
            0.006,
        )),
    );
    for pn in &rpanes {
        let (s, g) = glazing(pn, rw);
        o.add("seal", to_rear(s));
        o.add("glass", to_rear(g));
    }
    // ---- Corner pillars: round posts the walls run into.
    for sy in [1.0f32, -1.0] {
        let y = sy * (l.hw - l.r);
        o.add(
            "frame",
            tube(
                &[
                    Vec3::new(fx(0.0) - back, y, 0.0),
                    Vec3::new(fx(l.zt) - back, y, l.zt),
                ],
                l.r,
                32,
            ),
        );
        o.add(
            "frame",
            tube(
                &[
                    Vec3::new(-l.hd + l.r, y, 0.0),
                    Vec3::new(-l.hd + l.r, y, l.zt),
                ],
                l.r,
                32,
            ),
        );
    }
    if c.wipers {
        for m in wiper(-0.3 * wy, vw, vh) {
            o.add("trim", to_front(m));
        }
        if c.rear_window {
            for m in wiper(0.0, l.waist + 0.1, head) {
                o.add("trim", to_rear(m));
            }
        }
    }
    // ---- Roof: crowned, a drip rail round its edge.
    let roof_z1 = l.h - c.roof_crown as f32;
    let roof = c.roof();
    let (rm, rb) = roof.build(&[]);
    o.add("paint", rm);
    let rail: Vec<Vec3> = rb
        .wall
        .cols
        .iter()
        .map(|k| (k.p + k.n * 0.003).extend(roof_z1 - c.roof_thickness as f32 + 0.02))
        .collect();
    o.add("paint", smooth::sweep(&rail, true, 0.008, 8));
    // ---- Floor.
    o.add(
        "floor",
        gen::at(
            gen::bevel_prism(
                &gen::crect(l.hd - 0.5 * WALL, l.hw - 0.5 * WALL, l.r),
                -0.003,
                0.02,
                0.0,
                0.003,
            ),
            Vec3::ZERO,
        ),
    );
    o.0
}

/// The anchors of a body piece (None for other details): the points other
/// parts connect to, in the piece's own frame.
pub fn anchors(d: &Detail) -> Option<Vec<(&'static str, [f64; 3])>> {
    Some(match d {
        Detail::HouseShell(p) => p.anchors(),
        Detail::Counterweight(p) => p.anchors(),
        Detail::Canopy(p) => p.anchors(),
        Detail::CabShell(p) => p.anchors(),
        Detail::OperatorStation(p) => p.anchors(),
        Detail::Hood(p) => p.anchors(),
        Detail::Fender(p) => p.anchors(),
        Detail::DumpBody(p) => p.anchors(),
        Detail::Tailgate(p) => p.anchors(),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Edges (welded by position) not shared by exactly two triangles.
    fn open_edges(m: &MeshData) -> usize {
        open_edges_at(m, 2e4)
    }

    fn open_edges_at(m: &MeshData, scale: f64) -> usize {
        let key = |i: u32| m.positions[i as usize].map(|v| (v as f64 * scale).round() as i64);
        let mut edges: HashMap<([i64; 3], [i64; 3]), i32> = HashMap::new();
        for t in m.indices.chunks_exact(3) {
            for k in 0..3 {
                let (a, b) = (key(t[k]), key(t[(k + 1) % 3]));
                if a == b {
                    continue;
                }
                let e = if a < b { (a, b) } else { (b, a) };
                *edges.entry(e).or_insert(0) += 1;
            }
        }
        edges.values().filter(|&&c| c != 2).count()
    }

    #[test]
    fn a_right_fender_keeps_its_flap_behind() {
        let left = Fender {
            flap: true,
            ..Default::default()
        };
        let right = Fender {
            side: Side::Right,
            ..left.clone()
        };
        let box_of = |f: &Fender, role: &str| {
            let (_, m) = fender(f).into_iter().find(|(r, _)| r == role).unwrap();
            let k = |i: usize| m.positions.iter().map(move |p| p[i]);
            (
                k(0).fold(f32::MAX, f32::min),
                k(1).fold(f32::MAX, f32::min),
                k(1).fold(f32::MIN, f32::max),
            )
        };
        assert_eq!(box_of(&left, "rubber").0, box_of(&right, "rubber").0);
        assert!(box_of(&right, "rubber").0 < -0.5);
        // Stays run in toward the frame: -Y on the left, +Y on the right.
        let (l, r) = (box_of(&left, "stay"), box_of(&right, "stay"));
        assert!((l.1 + r.2).abs() < 1e-5 && r.2 > 0.29, "{l:?} {r:?}");
        let (a, b) = (left.anchors(), right.anchors());
        assert!(a.iter().zip(&b).all(|(a, b)| a.1[1] == -b.1[1]));
    }

    #[test]
    fn a_truck_cab_has_two_front_hung_doors() {
        let one = CabShell::default();
        let two = CabShell {
            both_doors: true,
            hinges: DoorHinges::Front,
            ..one.clone()
        };
        let trim = |c: &CabShell, s: f32| {
            let (_, m) = cab_shell(c).into_iter().find(|(r, _)| r == "trim").unwrap();
            m.positions.iter().filter(|p| p[1] * s > 0.0).count()
        };
        assert_eq!(trim(&one, -1.0), 0);
        assert_eq!(trim(&two, -1.0), trim(&two, 1.0));
        let x = |c: &CabShell| c.anchors().iter().find(|a| a.0 == "door_handle").unwrap().1[0];
        assert!(x(&two) < x(&one) - 0.2);
    }

    /// Signed volume: positive when the faces point outward.
    fn volume(m: &MeshData) -> f32 {
        m.indices
            .chunks_exact(3)
            .map(|t| {
                let p = [0, 1, 2].map(|k| Vec3::from(m.positions[t[k] as usize]));
                p[0].dot(p[1].cross(p[2])) / 6.0
            })
            .sum()
    }

    #[test]
    fn slab_and_patch_are_closed_with_pockets() {
        let slab = Slab {
            top_r: 0.04,
            crown: 0.01,
            draft: 0.004,
            ..Slab::new(
                rrect4(-0.5, 0.4, -0.3, 0.3, [0.06, 0.06, 0.3, 0.3]),
                0.0,
                0.4,
            )
        };
        let w = slab.wall();
        let s = w.nearest(Vec2::new(-0.5, 0.0));
        let k = Pocket {
            s0: s - 0.2,
            s1: s + 0.2,
            z0: 0.1,
            z1: 0.3,
            r: 0.03,
            depth: 0.014,
            lip: 0.002,
        };
        let (plain, _) = slab.build(&[]);
        assert_eq!(open_edges(&plain), 0);
        let (m, b) = slab.build(&[k]);
        assert_eq!(open_edges(&m), 0, "slab with a pocket");
        assert!(volume(&m) > 0.0 && volume(&m) < volume(&plain));
        let open = Pocket {
            s0: s - 0.1,
            s1: s + 0.1,
            z0: 0.16,
            z1: 0.26,
            r: 0.008,
            depth: 0.014,
            lip: 0.0015,
        };
        let door = patch(
            &b.wall,
            k.s0 + 0.005,
            k.s1 - 0.005,
            0.105,
            0.295,
            0.025,
            0.0006,
            0.02,
            &[open],
        );
        assert_eq!(open_edges(&door), 0, "door with an opening");
        assert!(volume(&door) > 0.0);
        let sl = slats(
            &b.wall,
            s - 0.1,
            s + 0.1,
            0.16,
            0.26,
            5,
            0.002,
            0.009,
            0.004,
            0.008,
        );
        assert_eq!(open_edges(&sl), 0);
        assert!(volume(&sl) > 0.0);
    }

    fn mesh_of(d: &Detail) -> Vec<(String, MeshData)> {
        d.check().expect("default settings pass their own check");
        gen::expand(d).expect("expands")
    }

    fn tris(parts: &[(String, MeshData)]) -> usize {
        parts.iter().map(|(_, m)| m.indices.len() / 3).sum()
    }

    /// Distance from `p` to the nearest surface of any part.
    fn dist(parts: &[(String, MeshData)], p: Vec3) -> f32 {
        let mut best = f32::MAX;
        for (_, m) in parts {
            for t in m.indices.chunks_exact(3) {
                let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(m.positions[t[k] as usize]));
                // Closest point on the triangle, by sampling its plane
                // point and its three edges.
                let n = (b - a).cross(c - a);
                let mut d = f32::MAX;
                if n.length_squared() > 1e-18 {
                    let n = n.normalize();
                    let q = p - n * (p - a).dot(n);
                    let inside = (b - a).cross(q - a).dot(n) >= 0.0
                        && (c - b).cross(q - b).dot(n) >= 0.0
                        && (a - c).cross(q - c).dot(n) >= 0.0;
                    if inside {
                        d = (p - q).length();
                    }
                }
                for (u, v) in [(a, b), (b, c), (c, a)] {
                    let e = v - u;
                    let t = ((p - u).dot(e) / e.length_squared().max(1e-18)).clamp(0.0, 1.0);
                    d = d.min((p - (u + e * t)).length());
                }
                best = best.min(d);
            }
        }
        best
    }

    fn all() -> Vec<(Detail, usize)> {
        vec![
            (Detail::HouseShell(HouseShell::default()), 30_000),
            (Detail::Counterweight(Counterweight::default()), 6_000),
            (Detail::Canopy(Canopy::default()), 17_000),
            (Detail::CabShell(CabShell::default()), 25_000),
            (Detail::OperatorStation(OperatorStation::default()), 36_000),
            (Detail::Hood(Hood::default()), 12_000),
            (Detail::Fender(Fender::default()), 2_000),
            (Detail::DumpBody(DumpBody::default()), 14_000),
            (Detail::Tailgate(Tailgate::default()), 2_000),
        ]
    }

    #[test]
    fn every_piece_keeps_its_budget_and_its_roles() {
        for (d, budget) in all() {
            let parts = mesh_of(&d);
            let n = tris(&parts);
            assert!(n > 200 && n <= budget, "{}: {n} triangles", d.name());
            for (role, m) in &parts {
                assert!(
                    d.roles().contains(&role.as_str()),
                    "{}: role {role} is not listed",
                    d.name()
                );
                assert!(
                    m.positions.iter().flatten().all(|v| v.is_finite()),
                    "{}: {role} has a bad vertex",
                    d.name()
                );
                assert_eq!(m.positions.len(), m.normals.len());
            }
            for r in d.roles() {
                assert!(DOC.contains(r), "{}: role {r} not in DOC", d.name());
            }
            let an = anchors(&d).expect("a body piece");
            assert!(!an.is_empty());
            for (name, _) in an {
                for word in name.split('_') {
                    assert!(
                        word.chars().all(|c| c.is_ascii_digit()) || DOC.contains(word),
                        "{}: anchor {name} not in DOC",
                        d.name()
                    );
                }
            }
        }
    }

    #[test]
    fn stretched_settings_still_build() {
        let odd = [
            r#"{"kind":"house_shell","width":2.9,"front":1.4,"rear":2.6,"tail_round":0.0,"height":1.3,"counterweight_height":0.0,"tower_width":0.9,"tower_height":1.2,"boom_slot":0.5,"operator_side":"right","swing_mount":false,"floor_pattern":"ribs"}"#,
            r#"{"kind":"house_shell","width":1.0,"front":0.5,"rear":0.55,"height":0.6,"counterweight_height":0.25,"tower_width":0.25,"tower_height":0.5,"seat_base_height":0.4,"floor_height":0.2,"skirt_radius":0.3,"engine_front":-0.3}"#,
            r#"{"kind":"counterweight","width":0.9,"depth":0.3,"height":0.4,"tail_round":1.0,"radius":0.04,"lifting_eyes":0,"recess":false}"#,
            r#"{"kind":"canopy","style":"two_post","width":1.2,"depth":0.9,"height":2.0,"guard_bar":true}"#,
            r#"{"kind":"canopy","width":0.8,"rear_width":0.5,"depth":0.7,"height":1.3,"rear_rise":0.4,"post_lean_deg":14.0,"lights":0,"mirrors":1,"mirror_reach":0.5,"mirror_size":[0.2,0.3],"grab_handle":"both"}"#,
            r#"{"kind":"house_shell","frame_height":0.2,"band_gap":0.05,"band_step":0.05,"rear_lamps":0,"floor_height":0.2,"seat_base_height":0.45}"#,
            r#"{"kind":"operator_station","floor_drop":0.0,"console_width":0.1,"console_length":0.35,"safety_lever":"both","armrests":false}"#,
            r#"{"kind":"cab_shell","width":1.6,"depth":2.0,"height":1.9,"front_rake_deg":0.0,"door_side":"right","lower_front_pane":false,"door_half_pane":false,"rear_window":false,"roof_crown":0.0}"#,
            r#"{"kind":"operator_station","seat_width":0.55,"headrest":false,"suspension":false,"travel_levers":0,"pedals":false,"blade_lever":false,"throttle":false,"display":false,"hoses":false,"mat":[0.0,0.0]}"#,
            r#"{"kind":"hood","length":2.4,"width":1.8,"height":1.2,"front_width":1.0,"drop":0.0,"crown":0.0,"grille":[1.2,0.8],"slats":12,"slats_along":"vertical","lamps":"square","side_louvres":0,"split":0.0}"#,
            r#"{"kind":"hood","length":0.6,"width":0.5,"height":0.35,"shoulder":0.03,"corner":0.05,"grille":[0.0,0.0],"lamps":"none","lamp_size":0.06}"#,
            r#"{"kind":"fender","side":"right","flap":true}"#,
            r#"{"kind":"cab_shell","both_doors":true,"hinges":"front","lower_front_pane":false,"width":2.0}"#,
            r#"{"kind":"fender","radius":0.3,"width":0.2,"arc_deg":180.0,"flat_top":0.4,"tilt_deg":20.0,"lip":0.0,"stays":4,"flap":true}"#,
            r#"{"kind":"dump_body","length":6.5,"width":2.5,"height":1.4,"floor_rake_deg":6.0,"ribs":10,"rib_style":"flat","cab_guard":0.0,"headboard_extra":0.0,"mid_rail":false}"#,
            r#"{"kind":"dump_body","length":1.6,"width":1.1,"height":0.35,"ribs":0,"rib_style":"none","hoist_x":0.5,"sill":0.08}"#,
            r#"{"kind":"tailgate","width":1.1,"height":0.35,"ribs":0,"rails":0}"#,
        ];
        for text in odd {
            let d: Detail = serde_json::from_str(text).unwrap_or_else(|e| panic!("{text}: {e}"));
            d.check().unwrap_or_else(|e| panic!("{text}: {e}"));
            let parts = gen::expand(&d).unwrap_or_else(|e| panic!("{text}: {e}"));
            assert!(tris(&parts) > 100, "{text}");
            for (_, m) in &parts {
                assert!(
                    m.positions.iter().flatten().all(|v| v.is_finite()),
                    "{text}"
                );
            }
            assert!(anchors(&d).is_some());
        }
    }

    #[test]
    fn pressed_covers_are_closed_solids() {
        for d in [
            Detail::Hood(Hood::default()),
            Detail::Counterweight(Counterweight::default()),
            Detail::Fender(Fender::default()),
            Detail::Fender(Fender {
                lip: 0.0,
                flat_top: 0.3,
                ..Fender::default()
            }),
        ] {
            for (role, m) in mesh_of(&d) {
                if role != "paint" && role != "counterweight" {
                    continue;
                }
                assert_eq!(
                    open_edges(&m).min(open_edges_at(&m, 1e6)),
                    0,
                    "{} {role}",
                    d.name()
                );
                assert!(volume(&m) > 0.0, "{} {role}", d.name());
            }
        }
    }

    /// Every anchor something is pinned or bolted to has material at it.
    #[test]
    fn anchors_sit_on_material() {
        let cases: Vec<(Detail, Vec<(&str, f32)>)> = vec![
            (
                Detail::HouseShell(HouseShell::default()),
                vec![
                    ("swing_pin_bottom", 0.05),
                    ("swing_pin_top", 0.05),
                    ("seat_mount", 0.01),
                    ("operator_floor", 0.01),
                    ("canopy_foot_fl", 0.01),
                    ("canopy_foot_fr", 0.01),
                    ("canopy_foot_rl", 0.01),
                    ("canopy_foot_rr", 0.01),
                    ("tower_top", 0.01),
                    ("exhaust", 0.01),
                    ("filler", 0.01),
                    ("entry_step", 0.01),
                ],
            ),
            (
                Detail::Counterweight(Counterweight::default()),
                vec![
                    ("mount_top_l", 0.02),
                    ("mount_top_r", 0.02),
                    ("mount_bottom_l", 0.02),
                    ("mount_bottom_r", 0.02),
                    ("lift_eye_0", 0.05),
                    ("lift_eye_1", 0.05),
                    ("tail", 0.03),
                ],
            ),
            (
                Detail::Canopy(Canopy::default()),
                vec![
                    ("foot_fl", 0.01),
                    ("foot_fr", 0.01),
                    ("foot_rl", 0.01),
                    ("foot_rr", 0.01),
                    ("roof_centre", 0.01),
                    ("light_l", 0.01),
                    ("light_r", 0.01),
                    ("mirror_l", 0.01),
                    ("mirror_r", 0.01),
                    ("rear_light", 0.01),
                ],
            ),
            (
                Detail::CabShell(CabShell::default()),
                vec![
                    ("seat_mount", 0.01),
                    ("door_handle", 0.03),
                    ("wiper_pivot", 0.01),
                    ("mirror_l", 0.01),
                    ("mirror_r", 0.01),
                    ("roof_light_l", 0.01),
                    ("roof_light_r", 0.01),
                    ("roof_centre", 0.01),
                    ("beacon", 0.01),
                ],
            ),
            (
                Detail::OperatorStation(OperatorStation::default()),
                vec![
                    ("joystick_l", 0.05),
                    ("joystick_r", 0.05),
                    ("travel_l", 0.05),
                    ("travel_r", 0.05),
                    ("blade", 0.05),
                    ("throttle", 0.05),
                    ("display", 0.06),
                    ("safety_lever", 0.02),
                ],
            ),
            (
                Detail::Hood(Hood::default()),
                vec![
                    ("lamp_l", 0.02),
                    ("lamp_r", 0.02),
                    ("grille_centre", 0.04),
                    ("top_rear", 0.01),
                    ("exhaust", 0.01),
                    ("hinge_l", 0.01),
                    ("hinge_r", 0.01),
                ],
            ),
            (
                Detail::Fender(Fender::default()),
                vec![
                    ("stay_0", 0.016),
                    ("stay_1", 0.016),
                    ("top", 0.001),
                    ("front_end", 0.001),
                    ("rear_end", 0.001),
                ],
            ),
            (
                Detail::DumpBody(DumpBody::default()),
                vec![
                    ("tip_pin_l", 0.03),
                    ("tip_pin_r", 0.03),
                    ("hoist_lug", 0.025),
                    ("tailgate_pivot_l", 0.03),
                    ("tailgate_pivot_r", 0.03),
                    ("tailgate_latch_l", 0.04),
                    ("tailgate_latch_r", 0.04),
                    ("floor_centre", 0.001),
                ],
            ),
            (
                Detail::Tailgate(Tailgate::default()),
                vec![
                    ("pivot_l", 0.02),
                    ("pivot_r", 0.02),
                    ("latch_l", 0.02),
                    ("latch_r", 0.02),
                ],
            ),
        ];
        for (d, want) in cases {
            let parts = mesh_of(&d);
            let an = anchors(&d).expect("a body piece");
            for (name, tol) in want {
                let p = an
                    .iter()
                    .find(|(n, _)| *n == name)
                    .unwrap_or_else(|| panic!("{}: no anchor {name}", d.name()))
                    .1;
                let p = Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32);
                let gap = dist(&parts, p);
                assert!(
                    gap <= tol,
                    "{}: anchor {name} is {gap} m from any material",
                    d.name()
                );
            }
        }
    }

    /// The canopy and the house draw their own lights, mirrors, handle and
    /// lamps by default; each can be switched off, and switching them off
    /// leaves the anchors where they were.
    #[test]
    fn built_in_fittings_can_be_switched_off() {
        let has = |d: &Detail, role: &str| mesh_of(d).iter().any(|(r, _)| r == role);
        let full = Detail::Canopy(Canopy::default());
        let bare = Detail::Canopy(Canopy {
            lights: 0,
            mirrors: 0,
            grab_handle: HandleSide::None,
            ..Canopy::default()
        });
        assert!(has(&full, "lens") && has(&full, "glass"));
        assert!(!has(&bare, "lens") && !has(&bare, "glass"));
        assert!(tris(&mesh_of(&full)) > tris(&mesh_of(&bare)) + 2_000);
        assert_eq!(anchors(&full), anchors(&bare));
        let one = Detail::Canopy(Canopy {
            mirrors: 1,
            ..Canopy::default()
        });
        let glass = |d: &Detail| {
            mesh_of(d)
                .iter()
                .find(|(r, _)| r == "glass")
                .map_or(0, |(_, m)| m.indices.len())
        };
        assert_eq!(2 * glass(&one), glass(&full));
        let house = Detail::HouseShell(HouseShell::default());
        let plain = Detail::HouseShell(HouseShell {
            rear_lamps: 0,
            ..HouseShell::default()
        });
        assert!(has(&house, "lens") && !has(&plain, "lens"));
        assert_eq!(anchors(&house), anchors(&plain));
        // No underframe: no step out of it; everything else stays put.
        let low = Detail::HouseShell(HouseShell {
            frame_height: 0.0,
            ..HouseShell::default()
        });
        let (a, b) = (anchors(&house).unwrap(), anchors(&low).unwrap());
        assert_eq!(a.len(), b.len() + 1);
        assert!(b.iter().all(|x| a.contains(x)));
        let st = Detail::OperatorStation(OperatorStation::default());
        let no = Detail::OperatorStation(OperatorStation {
            safety_lever: HandleSide::None,
            armrests: false,
            ..OperatorStation::default()
        });
        assert!(has(&st, "safety") && !has(&no, "safety"));
        assert!(anchors(&no)
            .unwrap()
            .iter()
            .all(|(n, _)| *n != "safety_lever"));
    }

    /// The tailgate's pins meet the body's bosses when it hangs from the
    /// pivot anchors.
    #[test]
    fn tailgate_hangs_in_the_dump_body() {
        let body = DumpBody::default();
        let gate = Tailgate {
            width: body.width,
            height: body.height,
            ..Tailgate::default()
        };
        let find = |a: &[(&'static str, [f64; 3])], n: &str| {
            a.iter().find(|(k, _)| *k == n).expect("anchor").1
        };
        let (b, g) = (body.anchors(), gate.anchors());
        for (bn, gn) in [
            ("tailgate_pivot_l", "pivot_l"),
            ("tailgate_pivot_r", "pivot_r"),
            ("tailgate_latch_l", "latch_l"),
            ("tailgate_latch_r", "latch_r"),
        ] {
            let (p, q, top, origin) = (
                find(&b, bn),
                find(&g, gn),
                find(&b, "tailgate_pivot_l"),
                find(&g, "pivot_l"),
            );
            // Gate origin sits midway between the body's pivots.
            assert!((p[0] - top[0] - (q[0] - origin[0])).abs() < 1e-3, "{bn} x");
            assert!((p[1] - q[1]).abs() < 1e-3, "{bn} y");
            assert!((p[2] - top[2] - (q[2] - origin[2])).abs() < 1e-3, "{bn} z");
        }
    }
}
