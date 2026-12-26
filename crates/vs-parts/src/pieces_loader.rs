//! Ready-made pieces for an articulated wheel loader: the two frames, the
//! lift arms, the Z-bar linkage and the bucket.

use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::generators::Out;
use crate::kit::*;
use crate::pieces_haul::o_block;
use crate::smooth::place;

pub const DOC: &str = r#"- loader_front: a wheel loader's front frame, origin = the articulation pin on the ground (the machine's origin), facing +X: hitch ears, the two frame plates, the tower the arms hinge in, the drive axle with its differential and planetary hubs, cylinder mounts, head lamps on posts. axle [x, z] ([1.675, 0.78]; z = the tyre's radius less a little squat), track (2.06, tyre centre to centre), tyre [diameter, width] ([1.6, 0.6]), arm_pivot [x, z] ([0.92, 2.02]), arm_spacing (1.0 between the arms' middles), arm_thickness (0.065), bucket_cylinder [x, z] ([1.165, 2.12] its base pin, x at least 0.1 ahead of arm_pivot), bucket_lug (true; false when the bucket cylinder stands on the arms, as in a pack), bucket_radius (0.085), lift [x, z] ([0.77, 0.62] lift cylinders' base pins, in the arms' planes), lift_radius (0.075), steer [x, y, z] ([0.5, 0.43, 0.92] rod pins of the steering cylinders), steer_radius (0.05), hitch_z [lower, upper] ([0.5, 1.3]), lamps (true), fenders (true: over the tyres, on brackets off the tower). Anchors: arm_pivot, bucket_cylinder_base, lift_base_l/r, steer_rod_l/r, axle, wheel_l/r (the tyres' centres).
- loader_rear: the rear frame, same origin: hitch forks with their pins, rails, oscillating rear axle in its cradle, cab platform with ladder and walkway, fuel tank and battery box, engine hood with louvred side doors, grille, counterweight, tail lamps, exhaust and pre-cleaner. axle [x, z] ([-1.675, 0.78]), track, tyre, steer [x, y, z] ([-0.75, 0.46, 0.92] base pins), steer_radius, hitch_z (as the front's), platform_z (1.78: over the tyres, so the walkway runs on beside the cab and the door opens over it), cab [front x, rear x] ([-0.27, -1.66]), cab_width (1.4), hood_top (2.5), hood_drop (0.2 to the tail), tail (-3.85 x of the counterweight's back), fenders (true). Anchors: cab_mount, steer_base_l/r, wheel_l/r, axle, exhaust_tip, beacon. Roles of both frames: paint, hood, chassis (hitch and rails), weight (the counterweight), all three as paint when left out (real machines have the last two in dark grey), lip (fender edge, rubber), dark, cast, metal, tread, lens, red, amber, exhaust, rubber. A drive shaft with its joint crosses the hinge.
- loader_arms: both slab arms with their cross tube, the bellcrank's ears, pins. Origin = the arm pivot, drawn with the bucket on the ground, hinge y about -77 (full lift) to 0. tip [x, z] ([2.48, -1.74] bucket pins), crank [x, z] ([1.66, -0.68] bellcrank pin), tube [x, z] ([2.08, -0.88]), spacing (1.0), thickness (0.065), depth (0.36 of the arm at its knee), lift [x, z] ([1.2, -0.77] lift rod pins), lift_radius. Roles paint, pin, keeper, bolt. Anchors: tip, crank, lift_l/r.
- bellcrank: the Z-bar's lever; origin = its pin in the arms, lower end at [length,0,0], upper end (the bucket cylinder) at [-upper,0,0]. length (0.735), upper (0.54), cylinder_radius (0.085), link_width (0.11). Roles paint, metal. Anchors: link_pin, cylinder_pin.
- loader_link: the bar from the bucket's link pin (origin) to the bellcrank's lower end at [length,0,0]. length (0.945), width (0.11). Roles paint, pin, keeper, bolt.
- loader_bucket: general purpose bucket, origin = middle between the arm pins, floor level, facing +X. width (2.9), depth (1.25 pins to cutting edge), height (1.26 floor to lip), drop (0.28 pins above the floor), link_pin [x, z] ([-0.1, 0.36]), link_width (0.11), arm_spacing, arm_thickness, teeth (0; or a count). Roles paint, inside (worn steel), edge, bolt. Anchors: link_pin, cutting_edge, arm_pin_l/r.
Joining them: root part = loader_rear; loader_front on a hinge about z (-38 to 38) at [0,0,0]; loader_arms at arm_pivot, hinge y -77 to 0; loader_bucket at the arms' tip, hinge y -40 (rolled back on the ground) to 121 (dumped at full lift); bellcrank: parent the arms, position = crank, "follow":{"kind":"reach","target":"bucket","point":<link_pin>,"length":0.735,"reach":0.945}; loader_link: parent the bucket, position = link_pin, "follow":{"kind":"aim","target":"bellcrank","point":[0.735,0,0]}. Cylinders: lift_l/r front -> arms, bucket front -> bellcrank, steer_l/r rear -> front. The default sizes close through the whole range; if you change one, scale them all alike."#;

/// The lift cylinder's foot: a box whose outer lower edge is swept in, so
/// rock slides past it.
fn across_x(o: &mut Out, x: (f32, f32), y: (f32, f32), z: (f32, f32)) {
    across(
        o,
        "paint",
        &rounded(
            &[
                v2(y.0, z.0),
                v2(y.0 + 0.45 * (y.1 - y.0), z.0),
                v2(y.1, z.1 - 0.35 * (z.1 - z.0)),
                v2(y.1, z.1),
                v2(y.0, z.1),
            ],
            0.012,
        ),
        &[],
        x,
    );
}

/// The drive axle: banjo housing, differential bowl, planetary hubs whose
/// faces meet the tyres' discs. `d`: which way the pinion points.
pub(crate) fn planet_axle(
    o: &mut Out,
    (cast, metal): (&str, &str),
    c: Vec3,
    track: f32,
    tyre: [f64; 2],
    d: f32,
) {
    let (dia, wid) = (tyre[0] as f32, tyre[1] as f32);
    let face = 0.5 * track + 0.1 * wid - 0.008 * dia - 0.0006;
    let k = dia / 1.6;
    turned(
        o,
        cast,
        v3(c.x - 0.2 * k * d, c.y, c.z),
        Vec3::X * d,
        &[
            (0.0, 0.0),
            (0.12 * k, 0.005 * k),
            (0.2 * k, 0.05 * k),
            (0.235 * k, 0.13 * k),
            (0.235 * k, 0.2 * k),
            (0.27 * k, 0.205 * k),
            (0.27 * k, 0.245 * k),
            (0.21 * k, 0.25 * k),
            (0.12 * k, 0.36 * k),
            (0.1 * k, 0.43 * k),
            (0.075 * k, 0.43 * k),
            (0.075 * k, 0.46 * k),
            (0.0, 0.46 * k),
        ],
    );
    bolt_circle(
        o,
        metal,
        v3(c.x + 0.045 * k * d, c.y, c.z),
        Vec3::X * d,
        0.252 * k,
        14,
        0.02 * k,
    );
    // (Each tube ends inside the bowl.)
    let half = [
        (0.0, 0.03 * k),
        (0.17 * k, 0.03 * k),
        (0.2 * k, 0.1 * k),
        (0.135 * k, 0.26 * k),
        (0.13 * k, 0.5 * track - 0.42 * wid),
        (0.2 * k, 0.5 * track - 0.34 * wid),
        (0.22 * k, 0.5 * track - 0.33 * wid),
        (0.22 * k, 0.5 * track - 0.27 * wid),
        (0.255 * k, 0.5 * track - 0.265 * wid),
        (0.255 * k, face - 0.01),
        (0.245 * k, face),
        (0.0, face),
    ];
    for s in [-1.0f32, 1.0] {
        turned(o, cast, c, Vec3::Y * s, &half);
    }
    for s in [-1.0f32, 1.0] {
        bolt_circle(
            o,
            metal,
            v3(c.x, c.y + s * (0.5 * track - 0.265 * wid), c.z),
            -Vec3::Y * s,
            0.238 * k,
            12,
            0.016 * k,
        );
    }
}

/// Two plates above and below a level cylinder's eye whose pin stands
/// upright (a steering cylinder), standing on `foot` (x, y).
pub(crate) fn cyl_lug_flat(o: &mut Out, role: &str, p: Vec3, r: f32, foot: &[Vec2]) {
    let mut c = vec![(v2(p.x, p.y), 1.12 * r)];
    c.extend(foot.iter().map(|q| (*q, 0.0)));
    let ol = lug(&c);
    for s in [-1.0f32, 1.0] {
        flat(
            o,
            role,
            &ol,
            &[],
            sorted(p.z + s * 0.92 * r, p.z + s * 1.36 * r),
        );
        collar(
            o,
            role,
            v3(p.x, p.y, p.z + s * 1.34 * r),
            Vec3::Z * s,
            (0.4 * r, 0.8 * r),
            0.16 * r,
        );
    }
}

/// A square lamp facing `d` (+1 forward) on a stub, its foot at `p`.
pub(crate) fn box_lamp(o: &mut Out, p: Vec3, d: f32) {
    let bx = |a: f32, b: f32| sorted(p.x + d * a, p.x + d * b);
    o_block(
        o,
        "dark",
        bx(-0.03, 0.03),
        (p.y - 0.03, p.y + 0.03),
        (p.z - 0.004, p.z + 0.034),
    );
    o_block(
        o,
        "dark",
        bx(-0.05, 0.05),
        (p.y - 0.085, p.y + 0.085),
        (p.z + 0.03, p.z + 0.144),
    );
    o_block(
        o,
        "metal",
        bx(0.048, 0.0525),
        (p.y - 0.075, p.y + 0.075),
        (p.z + 0.04, p.z + 0.134),
    );
    for iy in 0..3 {
        for iz in 0..2 {
            let c = v3(
                p.x + d * 0.0535,
                p.y + 0.047 * (iy as f32 - 1.0),
                p.z + 0.087 + 0.043 * (iz as f32 - 0.5),
            );
            o.add(
                "lens",
                place(crate::generators::optic(0.0205), along(Vec3::X * d), c),
            );
        }
    }
}

/// Wheel guards both sides over the tyres at `c` (x, z), stays inboard.
/// Returns the stays' inner ends on the left.
fn guards(o: &mut Out, c: Vec2, track: f32, tyre: [f64; 2], arc: f64, tilt: f64) -> Vec<Vec3> {
    let f = crate::pieces_body::Fender {
        radius: 0.5 * tyre[0] + 0.09 * tyre[0] / 1.6,
        width: 0.94 * tyre[1],
        arc_deg: arc,
        tilt_deg: tilt,
        stays: 2,
        flap: true,
        ..Default::default()
    };
    let at = v3(c.x, 0.5 * track + 0.02, c.y);
    both_sides(o, |o| {
        // A rubber extension out over the tyre's edge.
        let edge = crate::pieces_body::Fender {
            radius: f.radius + f.thickness + 0.0005,
            width: 0.115,
            thickness: 0.012,
            lip: 0.05,
            stays: 0,
            ..f.clone()
        };
        for (_, m) in crate::pieces_body::fender(&edge) {
            let y = 0.5 * f.width as f32 - 0.012;
            o.add("lip", crate::generators::at(m, at + Vec3::Y * y));
        }
        for (role, m) in crate::pieces_body::fender(&f) {
            let role = if role == "stay" {
                "dark"
            } else {
                role.as_str()
            };
            o.add(role, crate::generators::at(m, at));
        }
    });
    f.anchors()
        .into_iter()
        .filter(|(n, _)| n.starts_with("stay"))
        .map(|(_, p)| at + v3(p[0] as f32, p[1] as f32, p[2] as f32))
        .collect()
}

pub(crate) const FRAME_ROLES: &[&str] = &[
    "paint", "dark", "cast", "metal", "tread", "lens", "red", "amber", "exhaust", "rubber",
    "chassis", "weight", "hood", "lip",
];

/// The drive shaft across the articulation: a fork on the half whose
/// bulkhead is at `x` and the cross's upright pin on the hinge line.
pub(crate) fn shaft_fork(o: &mut Out, x: f32, z: f32) {
    let d = x.signum();
    rod(
        o,
        "metal",
        &[v3(x, 0.0, z), v3(0.066 * d, 0.0, z)],
        0.036,
        0.0,
    );
    boss(
        o,
        "metal",
        v3(0.104 * d, 0.0, z),
        -Vec3::X * d,
        0.056,
        0.042,
    );
    for s in [-1.0f32, 1.0] {
        flat(
            o,
            "metal",
            &lug(&[
                (v2(0.0, 0.0), 0.036),
                (v2(0.086 * d, -0.045), 0.0),
                (v2(0.086 * d, 0.045), 0.0),
            ]),
            &[],
            sorted(z + s * 0.041, z + s * 0.056),
        );
        bolt(o, "metal", v3(0.0, 0.0, z + s * 0.056), Vec3::Z * s, 0.016);
    }
    boss(o, "metal", v3(0.0, 0.0, z - 0.043), Vec3::Z, 0.0178, 0.086);
    seal_ring(o, x, z);
}

/// The other half: an eye round the cross's pin, 0.5 mm clear of it.
pub(crate) fn shaft_eye(o: &mut Out, x: f32, z: f32) {
    let d = x.signum();
    collar(
        o,
        "metal",
        v3(0.0, 0.0, z - 0.034),
        Vec3::Z,
        (0.0184, 0.044),
        0.068,
    );
    rod(
        o,
        "metal",
        &[v3(x, 0.0, z), v3(0.0405 * d, 0.0, z)],
        0.031,
        0.0,
    );
    boss(o, "metal", v3(0.15 * d, 0.0, z), Vec3::X * d, 0.042, 0.05);
    seal_ring(o, x, z);
}

/// A bolted cover where a shaft goes through a bulkhead at `x`.
fn seal_ring(o: &mut Out, x: f32, z: f32) {
    let d = x.signum();
    boss(
        o,
        "dark",
        v3(x + 0.004 * d, 0.0, z),
        -Vec3::X * d,
        0.09,
        0.02,
    );
    bolt_circle(
        o,
        "metal",
        v3(x - 0.016 * d, 0.0, z),
        -Vec3::X * d,
        0.07,
        6,
        0.012,
    );
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct LoaderFront {
    pub axle: [f64; 2],
    pub track: f64,
    pub tyre: [f64; 2],
    pub arm_pivot: [f64; 2],
    pub arm_spacing: f64,
    pub arm_thickness: f64,
    pub bucket_cylinder: [f64; 2],
    /// The lug on the tower for the bucket cylinder; off when that cylinder
    /// stands on the arms instead.
    pub bucket_lug: bool,
    pub bucket_radius: f64,
    pub lift: [f64; 2],
    pub lift_radius: f64,
    pub steer: [f64; 3],
    pub steer_radius: f64,
    pub hitch_z: [f64; 2],
    pub lamps: bool,
    pub fenders: bool,
}

impl Default for LoaderFront {
    fn default() -> Self {
        Self {
            axle: [1.675, 0.78],
            track: 2.06,
            tyre: [1.6, 0.6],
            arm_pivot: [0.92, 2.02],
            arm_spacing: 1.0,
            arm_thickness: 0.065,
            bucket_cylinder: [1.165, 2.12],
            bucket_lug: true,
            bucket_radius: 0.085,
            lift: [0.77, 0.62],
            lift_radius: 0.075,
            steer: [0.5, 0.43, 0.92],
            steer_radius: 0.05,
            hitch_z: [0.5, 1.3],
            lamps: true,
            fenders: true,
        }
    }
}

pub const LOADER_FRONT_ROLES: &[&str] = FRAME_ROLES;

fn check_wheels(track: f64, tyre: [f64; 2]) -> Result<(), String> {
    within("tyre diameter", tyre[0], 0.8, 2.6)?;
    within("tyre width", tyre[1], 0.2, 1.0)?;
    within("track", track, 1.0 + tyre[1], 3.6)
}

impl LoaderFront {
    pub fn check(&self) -> Result<(), String> {
        check_wheels(self.track, self.tyre)?;
        within("axle x", self.axle[0], 1.0, 2.6)?;
        within(
            "axle z",
            self.axle[1],
            0.4 * self.tyre[0],
            0.5 * self.tyre[0],
        )?;
        within(
            "arm_spacing",
            self.arm_spacing,
            0.84,
            self.track - self.tyre[1] - 0.2,
        )?;
        within("arm_thickness", self.arm_thickness, 0.04, 0.12)?;
        within("arm_pivot x", self.arm_pivot[0], 0.7, 1.6)?;
        within("arm_pivot z", self.arm_pivot[1], 1.5, 3.0)?;
        within(
            "bucket_cylinder x",
            self.bucket_cylinder[0],
            self.arm_pivot[0] + 0.1,
            1.9,
        )?;
        within("bucket_cylinder z", self.bucket_cylinder[1], 1.5, 3.2)?;
        within("lift x", self.lift[0], 0.62, 1.2)?;
        within("lift z", self.lift[1], 0.5, 1.2)?;
        within("steer y", self.steer[1], 0.36, 0.7)?;
        within(
            "steer z",
            self.steer[2],
            self.hitch_z[0] + 0.2,
            self.hitch_z[1] - 0.2,
        )?;
        within("hitch_z", self.hitch_z[1] - self.hitch_z[0], 0.6, 1.4)
    }

    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        let y = 0.5 * self.arm_spacing as f32;
        let (lx, lz) = (self.lift[0] as f32, self.lift[1] as f32);
        let s = self.steer.map(|v| v as f32);
        let (ax, az) = (self.axle[0] as f32, self.axle[1] as f32);
        let t = 0.5 * self.track as f32;
        named(vec![
            (
                "arm_pivot",
                v3(self.arm_pivot[0] as f32, 0.0, self.arm_pivot[1] as f32),
            ),
            (
                "bucket_cylinder_base",
                v3(
                    self.bucket_cylinder[0] as f32,
                    0.0,
                    self.bucket_cylinder[1] as f32,
                ),
            ),
            ("lift_base_l", v3(lx, y, lz)),
            ("lift_base_r", v3(lx, -y, lz)),
            ("steer_rod_l", v3(s[0], s[1], s[2])),
            ("steer_rod_r", v3(s[0], -s[1], s[2])),
            ("axle", v3(ax, 0.0, az)),
            ("wheel_l", v3(ax, t, az)),
            ("wheel_r", v3(ax, -t, az)),
        ])
    }
}

/// Half the distance between the frame plates.
const FY: f32 = 0.27;

pub(crate) fn loader_front(f: &LoaderFront, o: &mut Out) {
    let (ax, az) = (f.axle[0] as f32, f.axle[1] as f32);
    let (px, pz) = (f.arm_pivot[0] as f32, f.arm_pivot[1] as f32);
    let (cx, cz) = (f.bucket_cylinder[0] as f32, f.bucket_cylinder[1] as f32);
    let cr = f.bucket_radius as f32;
    let ys = 0.5 * f.arm_spacing as f32;
    let (lx, lz, lr) = (f.lift[0] as f32, f.lift[1] as f32, f.lift_radius as f32);
    let (h0, h1) = (f.hitch_z[0] as f32, f.hitch_z[1] as f32);
    let zb = h0 - 0.08;
    let top = pz.max(cz) + 0.18;
    let gap = 0.5 * f.arm_thickness as f32 + 0.0295; // arm boss to cheek
    let saddle = az + 0.17 * f.tyre[0] as f32 / 1.6;
    let t = 0.028;
    planet_axle(
        o,
        ("cast", "metal"),
        v3(ax, 0.0, az),
        f.track as f32,
        f.tyre,
        -1.0,
    );
    // Hitch ears, bored for the pins.
    let bore = circle(v2(0.0, 0.0), 0.0615, 24);
    for z in [h0, h1] {
        flat(
            o,
            "chassis",
            &lug(&[
                (v2(0.0, 0.0), 0.15),
                (v2(0.37, -0.26), 0.0),
                (v2(0.37, 0.26), 0.0),
            ]),
            std::slice::from_ref(&bore),
            (z - 0.03, z + 0.03),
        );
        // Gussets from the bulkhead onto the ear.
        let s = if z == h0 { -1.0f32 } else { 1.0 };
        for y in [-0.15f32, 0.15] {
            side(
                o,
                "chassis",
                &[
                    v2(0.353, z + s * 0.028),
                    v2(0.205, z + s * 0.028),
                    v2(0.353, z + s * if s > 0.0 { 0.15 } else { 0.075 }),
                ],
                &[],
                (y - 0.011, y + 0.011),
            );
        }
    }
    shaft_eye(o, 0.352, f.axle[1] as f32 + 0.02);
    // Rear bulkhead between the frame plates.
    o_block(
        o,
        "chassis",
        (0.35, 0.378),
        (-FY - 0.002, FY + 0.002),
        (zb + 0.01, h1 + 0.14),
    );
    both_sides(o, |o| {
        // Frame plate: hitch, tower and axle saddle in one.
        let ol = rounded(
            &[
                v2(0.34, zb),
                v2(ax - 0.62, zb),
                v2(ax - 0.3, saddle),
                v2(ax + 0.3, saddle),
                v2(ax + 0.34, saddle + 0.3),
                v2(ax - 0.05, saddle + 0.62),
                v2(cx + 0.16, top - 0.12),
                v2(cx + 0.02, top),
                v2(px - 0.16, top),
                v2(px - 0.3, pz - 0.02),
                v2(0.34, h1 + 0.2),
            ],
            0.06,
        );
        let hole = rounded(
            &[
                v2(px - 0.04, h1 - 0.12),
                v2(ax - 0.36, h1 - 0.12),
                v2(ax - 0.4, h1 + 0.28),
                v2(px + 0.02, h1 + 0.28),
            ],
            0.09,
        );
        side(o, "paint", &ol, &[hole], (FY - 0.5 * t, FY + 0.5 * t));
        // Axle pads with their studs.
        o_block(
            o,
            "cast",
            (ax - 0.2, ax + 0.2),
            (FY - 0.11, FY + 0.11),
            (saddle - 0.075, saddle + 0.004),
        );
        for x in [ax - 0.15, ax + 0.15] {
            for y in [FY - 0.075, FY + 0.075] {
                bolt(o, "metal", v3(x, y, saddle + 0.004), Vec3::Z, 0.03);
            }
        }
        // Tower cheeks round the arm's boss, closed behind and below.
        let zs = (pz - 0.78).max(lz + 0.42);
        let cheek = lug(&[
            (v2(px, pz), 0.125),
            (v2(px - 0.4, zs), 0.0),
            (v2(px - 0.1, zs), 0.0),
            (v2(px - 0.38, pz - 0.14), 0.02),
        ]);
        let bored = circle(v2(px, pz), 0.0462, 24);
        for s in [-1.0f32, 1.0] {
            side(
                o,
                "paint",
                &cheek,
                std::slice::from_ref(&bored),
                sorted(ys + s * gap, ys + s * (gap + 0.032)),
            );
        }
        let y0 = FY + 0.5 * t - 0.002;
        for (a, b) in [(y0, ys - gap - 0.03), (ys - gap - 0.002, ys + gap + 0.002)] {
            o_block(
                o,
                "paint",
                (px - 0.395, px - 0.105),
                (a, b),
                (zs + 0.002, zs + 0.028),
            );
            o_block(
                o,
                "paint",
                (px - 0.392, px - 0.366),
                (a, b),
                (zs + 0.02, pz - 0.15),
            );
        }

        weld(
            o,
            "paint",
            &[
                v3(px - 0.38, FY + 0.5 * t, zs + 0.029),
                v3(px - 0.11, FY + 0.5 * t, zs + 0.029),
            ],
            0.012,
        );
        // Lift cylinder's base: a box off the frame plate, two ears on it.
        let zl = lz - 1.35 * lr;
        // (Swept up at both ends into the frame, its edges welded.)
        let ye = ys + 1.36 * lr + 0.012;
        across_x(
            o,
            (lx - 0.22, lx + 0.13),
            (FY + 0.5 * t - 0.002, ye),
            (zb + 0.002, zl),
        );
        weld(
            o,
            "paint",
            &[
                v3(lx - 0.21, FY + 0.5 * t + 0.001, zl + 0.001),
                v3(lx + 0.12, FY + 0.5 * t + 0.001, zl + 0.001),
            ],
            0.013,
        );
        side(
            o,
            "paint",
            &[
                v2(lx + 0.125, zb + 0.004),
                v2(lx + 0.34, zb + 0.004),
                v2(lx + 0.34, zb + 0.03),
                v2(lx + 0.125, zl - 0.02),
            ],
            &[],
            (FY + 0.5 * t - 0.002, FY + 0.5 * t + 0.09),
        );
        // Bulkhead fittings the lift cylinder's hoses screw into.
        o_block(
            o,
            "metal",
            (lx + 0.03, lx + 0.25),
            (FY + 0.5 * t - 0.002, FY + 0.5 * t + 0.01),
            (1.0, 1.1),
        );
        for x in [lx + 0.06, lx + 0.22] {
            bolt(o, "metal", v3(x, FY + 0.5 * t + 0.01, 1.05), Vec3::Y, 0.012);
        }
        cyl_lug(
            o,
            "paint",
            v3(lx, ys, lz),
            lr,
            &[v2(lx - 0.17, zl - 0.004), v2(lx + 0.1, zl - 0.004)],
        );
        // Steering cylinder's rod pin.
        let s = f.steer.map(|v| v as f32);
        cyl_lug_flat(
            o,
            "paint",
            v3(s[0], s[1], s[2]),
            f.steer_radius as f32,
            &[
                v2(s[0] - 0.1, FY + 0.5 * t - 0.002),
                v2(s[0] + 0.1, FY + 0.5 * t - 0.002),
            ],
        );
        // Lamp on a bent post off the tower.
        if f.lamps {
            let yl = 0.5 * f.track as f32 - 0.12;
            let x = px - 0.25;
            let y1 = ys + gap + 0.031;
            rod(
                o,
                "dark",
                &[
                    v3(x, y1, pz - 0.35),
                    v3(x, yl, pz - 0.35),
                    v3(x, yl, pz - 0.02),
                ],
                0.021,
                0.07,
            );
            boss(
                o,
                "dark",
                v3(x, y1 - 0.001, pz - 0.35),
                Vec3::Y,
                0.045,
                0.01,
            );
            box_lamp(o, v3(x, yl, pz - 0.022), 1.0);
            // Amber-free marker: a round reflector below it.
            boss(
                o,
                "metal",
                v3(x + 0.019, yl, pz - 0.2),
                Vec3::X,
                0.012,
                0.006,
            );
        }
    });
    if f.fenders {
        let ends = guards(o, v2(ax, az), f.track as f32, f.tyre, 100.0, -32.0);
        let (a, b) = (ends[1], ends[0]);
        both_sides(o, |o| {
            // A strap through both stays, on an arm off the tower's cheek.
            let (ya, u) = (a.y, (b - a).normalize());
            let p = v3(a.x, ya, a.z);
            let foot = p - u * ((a.x - px + 0.13) / u.x);
            beam(
                o,
                "paint",
                foot - u * 0.05,
                v3(b.x, ya, b.z) + u * 0.04,
                0.016,
                0.07,
            );
            beam(
                o,
                "paint",
                v3(foot.x, ys + gap + 0.03, foot.z + 0.01),
                v3(foot.x, ya, foot.z + 0.01),
                0.07,
                0.06,
            );
        });
    }
    // Cross members: the bucket cylinder's seat, the sloped front plate,
    // the floor.
    let seat = (cx - 0.4, cx - 0.22);
    o_block(
        o,
        "paint",
        seat,
        (-FY - 0.002, FY + 0.002),
        (cz - 0.16, cz + 0.12),
    );
    if f.bucket_lug {
        cyl_lug(
            o,
            "paint",
            v3(cx, 0.0, cz),
            cr,
            &[v2(seat.1 - 0.004, cz - 0.14), v2(seat.1 - 0.004, cz + 0.1)],
        );
    }
    side(
        o,
        "paint",
        &band(
            &[
                v2(ax + 0.29, saddle + 0.3),
                v2(ax - 0.06, saddle + 0.585),
                v2(ax - 0.24, saddle + 0.78),
            ],
            0.02,
        ),
        &[],
        (-FY + 0.012, FY - 0.012),
    );
    flat(
        o,
        "paint",
        &rect(0.37, ax - 0.64, -FY - 0.002, FY + 0.002, 0.0),
        &[],
        (zb + 0.004, zb + 0.026),
    );
    // Steel lines from the hitch up to the bucket cylinder's seat.
    for k in 0..2 {
        let y = -0.05 + 0.1 * k as f32;
        rod(
            o,
            "metal",
            &[
                v3(0.376, y, h1 - 0.1),
                v3(0.45, y, h1 - 0.1),
                v3(0.62, y, cz - 0.06),
                v3(seat.0 + 0.002, y, cz - 0.06),
            ],
            0.013,
            0.06,
        );
    }
}

// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct LoaderArms {
    pub tip: [f64; 2],
    pub crank: [f64; 2],
    pub tube: [f64; 2],
    pub spacing: f64,
    pub thickness: f64,
    pub depth: f64,
    pub lift: [f64; 2],
    pub lift_radius: f64,
}

impl Default for LoaderArms {
    fn default() -> Self {
        Self {
            tip: [2.48, -1.74],
            crank: [1.66, -0.68],
            tube: [2.08, -0.88],
            spacing: 1.0,
            thickness: 0.065,
            depth: 0.36,
            lift: [1.2, -0.77],
            lift_radius: 0.075,
        }
    }
}

pub const LOADER_ARMS_ROLES: &[&str] = &["paint", "pin", "keeper", "bolt"];

impl LoaderArms {
    pub fn check(&self) -> Result<(), String> {
        within("tip x", self.tip[0], 1.4, 4.0)?;
        within("tip z", self.tip[1], -2.8, -0.8)?;
        within("crank x", self.crank[0], 0.8, self.tip[0] - 0.3)?;
        within(
            "tube x",
            self.tube[0],
            self.crank[0] + 0.2,
            self.tip[0] - 0.1,
        )?;
        within("spacing", self.spacing, 0.6, 2.0)?;
        within("thickness", self.thickness, 0.04, 0.12)?;
        within("depth", self.depth, 0.2, 0.8)?;
        within("lift x", self.lift[0], 0.5, self.crank[0])
    }

    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        let y = 0.5 * self.spacing as f32;
        let p = |a: [f64; 2], y: f32| v3(a[0] as f32, y, a[1] as f32);
        named(vec![
            ("tip", p(self.tip, 0.0)),
            ("crank", p(self.crank, 0.0)),
            ("lift_l", p(self.lift, y)),
            ("lift_r", p(self.lift, -y)),
        ])
    }

    /// The arm's middle line with half depths.
    fn line(&self) -> Vec<(Vec2, f32)> {
        let h = 0.5 * self.depth as f32;
        let (b, t) = (
            v2(self.tip[0] as f32, self.tip[1] as f32),
            v2(self.tube[0] as f32, self.tube[1] as f32),
        );
        let knee = t + v2(0.02, -0.02);
        vec![
            (Vec2::ZERO, 0.125),
            (0.3 * knee + v2(0.0, 0.03), 0.72 * h),
            (0.62 * knee + v2(0.0, 0.05), 0.96 * h),
            (0.86 * knee + v2(0.0, 0.035), h),
            (knee, 0.98 * h),
            (knee.lerp(b, 0.45) + v2(0.015, 0.01), 0.76 * h),
            (b, 0.125),
        ]
    }
}

/// The outline of a bar with rounded ends whose half depth varies along a
/// smoothed middle line.
pub(crate) fn blade_outline(line: &[(Vec2, f32)]) -> Vec<Vec2> {
    // Catmull-Rom through the points, so the edges sweep in one curve.
    let at = |i: isize| line[i.clamp(0, line.len() as isize - 1) as usize];
    let mut c: Vec<(Vec2, f32)> = Vec::new();
    for i in 0..line.len() as isize - 1 {
        let (a, b, d, e) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        for k in 0..6 {
            let t = k as f32 / 6.0;
            let (t2, t3) = (t * t, t * t * t);
            let w = [
                -0.5 * t3 + t2 - 0.5 * t,
                1.5 * t3 - 2.5 * t2 + 1.0,
                -1.5 * t3 + 2.0 * t2 + 0.5 * t,
                0.5 * t3 - 0.5 * t2,
            ];
            c.push((
                a.0 * w[0] + b.0 * w[1] + d.0 * w[2] + e.0 * w[3],
                a.1 * w[0] + b.1 * w[1] + d.1 * w[2] + e.1 * w[3],
            ));
        }
    }
    c.push(line[line.len() - 1]);
    let n = c.len();
    let dir = |i: usize| (c[(i + 1).min(n - 1)].0 - c[i.saturating_sub(1)].0).normalize_or(Vec2::X);
    let mut out = Vec::new();
    let cap = |out: &mut Vec<Vec2>, p: Vec2, r: f32, from: Vec2| {
        for k in 1..12 {
            let a = -std::f32::consts::PI * k as f32 / 12.0;
            out.push(p + Vec2::from_angle(a).rotate(from) * r);
        }
    };
    for (i, (p, h)) in c.iter().enumerate() {
        out.push(*p + dir(i).perp() * *h);
    }
    cap(&mut out, c[n - 1].0, c[n - 1].1, dir(n - 1).perp());
    for (i, (p, h)) in c.iter().enumerate().rev() {
        out.push(*p - dir(i).perp() * *h);
    }
    cap(&mut out, c[0].0, c[0].1, -dir(0).perp());
    out.reverse();
    out
}

pub(crate) fn loader_arms(a: &LoaderArms, o: &mut Out) {
    let ys = 0.5 * a.spacing as f32;
    let h = 0.5 * a.thickness as f32;
    let b = v2(a.tip[0] as f32, a.tip[1] as f32);
    let t = v2(a.tube[0] as f32, a.tube[1] as f32);
    let c = v2(a.crank[0] as f32, a.crank[1] as f32);
    let (e, er) = (v2(a.lift[0] as f32, a.lift[1] as f32), a.lift_radius as f32);
    let line = a.line();
    let ol = blade_outline(&line);
    // The arm's underside near the lift pin.
    let under = |x: f32| {
        (0..ol.len())
            .map(|i| (ol[i], ol[(i + 1) % ol.len()]))
            .filter(|(a, b)| (a.x - x) * (b.x - x) <= 0.0 && (a.x - b.x).abs() > 1e-6)
            .map(|(a, b)| a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x))
            .fold(f32::MAX, f32::min)
    };
    both_sides(o, |o| {
        side(o, "paint", &ol, &[], (ys - h, ys + h));
        for p in [Vec2::ZERO, b] {
            for s in [-1.0f32, 1.0] {
                boss(
                    o,
                    "paint",
                    v3(p.x, ys + s * (h - 0.003), p.y),
                    Vec3::Y * s,
                    0.105,
                    0.03,
                );
            }
        }
        pin(o, v3(0.0, ys, 0.0), (ys - h - 0.063, ys + h + 0.063), 0.09);
        pin(o, v3(b.x, ys, b.y), (ys - h - 0.071, ys + h + 0.071), 0.09);
        // Lift rod's ears under a pad across the slab.
        let pad = |up: f32| -> Vec<Vec2> {
            (0..=6)
                .map(|k| {
                    let x = e.x - 0.17 + 0.34 * k as f32 / 6.0;
                    v2(x, under(x) + up)
                })
                .collect()
        };
        let mut p = pad(-0.022);
        let mut q = pad(0.02);
        q.reverse();
        let foot = [p[1] + v2(0.0, 0.01), p[5] + v2(0.0, 0.01)];
        p.extend(q);
        side(
            o,
            "paint",
            &p,
            &[],
            (ys - 1.36 * er - 0.004, ys + 1.36 * er + 0.004),
        );
        cyl_lug(o, "paint", v3(e.x, ys, e.y), er, &foot);
        // Weld round the cross tube's foot.
        let ring: Vec<Vec3> = (0..=20)
            .map(|k| {
                let q = t + Vec2::from_angle(std::f32::consts::TAU * k as f32 / 20.0) * 0.102;
                v3(q.x, ys - h - 0.001, q.y)
            })
            .collect();
        weld(o, "paint", &ring, 0.014);
    });
    boss(
        o,
        "paint",
        v3(t.x, -ys + h - 0.003, t.y),
        Vec3::Y,
        0.1,
        2.0 * (ys - h) + 0.006,
    );
    // The bellcrank's ears on the tube.
    let ear = lug(&[(c, 0.105), (t, 0.135)]);
    let tube = circle(t, 0.0985, 28);
    for s in [-1.0f32, 1.0] {
        side(
            o,
            "paint",
            &ear,
            std::slice::from_ref(&tube),
            sorted(s * 0.118, s * 0.15),
        );
    }
    pin(o, v3(c.x, 0.0, c.y), (-0.15, 0.15), 0.085);
}

// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Bellcrank {
    pub length: f64,
    pub upper: f64,
    pub cylinder_radius: f64,
    pub link_width: f64,
}

impl Default for Bellcrank {
    fn default() -> Self {
        Self {
            length: 0.735,
            upper: 0.54,
            cylinder_radius: 0.085,
            link_width: 0.11,
        }
    }
}

pub const BELLCRANK_ROLES: &[&str] = &["paint", "metal"];

impl Bellcrank {
    pub fn check(&self) -> Result<(), String> {
        within("length", self.length, 0.4, 1.4)?;
        within("upper", self.upper, 0.4, 1.4)?;
        within("cylinder_radius", self.cylinder_radius, 0.05, 0.14)?;
        within("link_width", self.link_width, 0.06, 0.2)
    }

    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        named(vec![
            ("link_pin", v3(self.length as f32, 0.0, 0.0)),
            ("cylinder_pin", v3(-self.upper as f32, 0.0, 0.0)),
        ])
    }
}

pub(crate) fn bellcrank(b: &Bellcrank, o: &mut Out) {
    let (l, u) = (b.length as f32, b.upper as f32);
    let r = b.cylinder_radius as f32;
    let hw = 0.5 * b.link_width as f32 + 0.003;
    let outer = 1.36 * r;
    let (xa, xb) = (-u + 1.35 * r, l - 0.125);
    // Web, with a rim cast round it.
    let ol = rounded(
        &[
            v2(xa - 0.02, -0.075),
            v2(-0.1, -0.13),
            v2(0.12, -0.135),
            v2(xb + 0.02, -0.08),
            v2(xb + 0.02, 0.08),
            v2(0.12, 0.135),
            v2(-0.1, 0.13),
            v2(xa - 0.02, 0.075),
        ],
        0.07,
    );
    side(o, "paint", &ol, &[], (-0.03, 0.03));
    for s in [-1.0f32, 1.0] {
        let mut p = vec![
            v2(xa, 0.072 * s),
            v2(-0.1, 0.128 * s),
            v2(0.12, 0.133 * s),
            v2(xb, 0.078 * s),
        ];
        if s > 0.0 {
            p.reverse();
        }
        side(o, "paint", &band(&p, 0.026), &[], (-0.068, 0.068));
    }
    for s in [-1.0f32, 1.0] {
        collar(
            o,
            "paint",
            v3(0.0, s * 0.027, 0.0),
            Vec3::Y * s,
            (0.0432, 0.1),
            0.0885,
        );
    }
    // Upper fork round the cylinder's eye, lower fork round the link.
    o_block(
        o,
        "paint",
        (xa - 0.004, xa + 0.055),
        (-outer, outer),
        (-0.078, 0.078),
    );
    cyl_lug(
        o,
        "paint",
        v3(-u, 0.0, 0.0),
        r,
        &[v2(xa + 0.02, -0.07), v2(xa + 0.02, 0.07)],
    );
    let oy = hw + 0.036;
    o_block(
        o,
        "paint",
        (xb - 0.055, xb + 0.002),
        (-oy, oy),
        (-0.082, 0.082),
    );
    let bore = circle(v2(l, 0.0), 0.0362, 20);
    for s in [-1.0f32, 1.0] {
        side(
            o,
            "paint",
            &lug(&[
                (v2(l, 0.0), 0.078),
                (v2(xb - 0.03, -0.074), 0.0),
                (v2(xb - 0.03, 0.074), 0.0),
            ]),
            std::slice::from_ref(&bore),
            sorted(s * hw, s * oy),
        );
    }
    // Grease nipples on the main boss and the lower fork.
    boss(o, "metal", v3(0.0, 0.07, 0.098), Vec3::Z, 0.006, 0.02);
    boss(o, "metal", v3(l, hw + 0.018, 0.076), Vec3::Z, 0.006, 0.018);
}

// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct LoaderLink {
    pub length: f64,
    pub width: f64,
}

impl Default for LoaderLink {
    fn default() -> Self {
        Self {
            length: 0.945,
            width: 0.11,
        }
    }
}

pub const LOADER_LINK_ROLES: &[&str] = &["paint", "pin", "keeper", "bolt"];

impl LoaderLink {
    pub fn check(&self) -> Result<(), String> {
        within("length", self.length, 0.4, 1.6)?;
        within("width", self.width, 0.06, 0.2)
    }

    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        named(vec![("crank_pin", v3(self.length as f32, 0.0, 0.0))])
    }
}

pub(crate) fn loader_link(k: &LoaderLink, o: &mut Out) {
    let l = k.length as f32;
    let hw = 0.5 * k.width as f32;
    let ol = blade_outline(&[
        (v2(0.0, 0.0), 0.082),
        (v2(0.2 * l, 0.0), 0.062),
        (v2(0.5 * l, 0.0), 0.056),
        (v2(0.8 * l, 0.0), 0.062),
        (v2(l, 0.0), 0.082),
    ]);
    side(o, "paint", &ol, &[], (-0.034, 0.034));
    for x in [0.0, l] {
        for s in [-1.0f32, 1.0] {
            boss(
                o,
                "paint",
                v3(x, s * 0.031, 0.0),
                Vec3::Y * s,
                0.076,
                hw - 0.031,
            );
        }
        pin(o, v3(x, 0.0, 0.0), (-hw - 0.04, hw + 0.04), 0.07);
    }
}

// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct LoaderBucket {
    pub width: f64,
    pub depth: f64,
    pub height: f64,
    pub drop: f64,
    pub link_pin: [f64; 2],
    pub link_width: f64,
    pub arm_spacing: f64,
    pub arm_thickness: f64,
    pub teeth: usize,
}

impl Default for LoaderBucket {
    fn default() -> Self {
        Self {
            width: 2.9,
            depth: 1.25,
            height: 1.26,
            drop: 0.28,
            link_pin: [-0.1, 0.36],
            link_width: 0.11,
            arm_spacing: 1.0,
            arm_thickness: 0.065,
            teeth: 0,
        }
    }
}

pub const LOADER_BUCKET_ROLES: &[&str] = &["paint", "inside", "edge", "bolt"];

const SHELL: f32 = 0.022;

impl LoaderBucket {
    /// The floor slides into the pile behind its edge.
    pub(crate) fn rub(&self) -> vs_scene::Rub {
        vs_scene::Rub {
            node: 0,
            origin: [self.depth as f32, 0.0, -self.drop as f32],
            along: [1.0, 0.0, 0.0],
            up: [0.0, 0.0, 1.0],
            reach: 0.95 * self.depth as f32,
            height: 0.75 * self.height as f32,
            bed: None,
            hollow: Some((
                [
                    0.45 * self.depth as f32,
                    0.0,
                    0.45 * self.height as f32 - self.drop as f32,
                ],
                0.6 * (self.depth as f32).hypot(self.height as f32),
            )),
        }
    }

    pub fn check(&self) -> Result<(), String> {
        within("width", self.width, 1.4, 5.0)?;
        within("depth", self.depth, 0.9, 2.2)?;
        within("height", self.height, 0.8, 2.2)?;
        within("drop", self.drop, 0.2, 0.5)?;
        within("arm_spacing", self.arm_spacing, 0.6, self.width - 0.6)?;
        within("arm_thickness", self.arm_thickness, 0.04, 0.12)?;
        within("link_pin x", self.link_pin[0], -0.3, 0.05)?;
        within("link_pin z", self.link_pin[1], 0.24, 0.5 * self.height)?;
        count("teeth", self.teeth, 0, 14)
    }

    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        let y = 0.5 * self.arm_spacing as f32;
        named(vec![
            (
                "link_pin",
                v3(self.link_pin[0] as f32, 0.0, self.link_pin[1] as f32),
            ),
            (
                "cutting_edge",
                v3(self.depth as f32, 0.0, -self.drop as f32),
            ),
            ("arm_pin_l", v3(0.0, y, 0.0)),
            ("arm_pin_r", v3(0.0, -y, 0.0)),
        ])
    }

    /// The shell's inner face from the cutting edge back and up to the lip.
    fn path(&self) -> Vec<Vec2> {
        let z0 = -self.drop as f32 + SHELL;
        let top = z0 + self.height as f32 - SHELL;
        let d = self.depth as f32;
        let r = 0.38;
        let xb = 0.19;
        let mut p = vec![v2(d - 0.24, z0)];
        for k in 0..=14 {
            // From straight down round to the back wall, a little past level.
            let a = -std::f32::consts::FRAC_PI_2 - 1.72 * k as f32 / 14.0;
            p.push(v2(xb + r, z0 + r) + Vec2::from_angle(a) * r);
        }
        let e = p[p.len() - 1];
        let lip = v2(0.42 * d, top);
        for k in 1..=10 {
            let t = k as f32 / 10.0;
            // Leaves the arc along its tangent, bends over to the lip.
            let c = e + v2(0.11, 0.72 * (top - e.y));
            p.push(e * (1.0 - t).powi(2) + c * 2.0 * t * (1.0 - t) + lip * t * t);
        }
        p
    }
}

/// Points of a polyline between two heights on its rising back part.
fn between(p: &[Vec2], z0: f32, z1: f32) -> Vec<Vec2> {
    let at = |z: f32| {
        p[1..]
            .windows(2)
            .find(|w| w[0].y <= z && w[1].y >= z && w[1].y > w[0].y)
            .map(|w| w[0].lerp(w[1], (z - w[0].y) / (w[1].y - w[0].y)))
            .unwrap_or(p[p.len() - 1])
    };
    let mut v = vec![at(z0)];
    v.extend(
        p[2..]
            .iter()
            .copied()
            .filter(|q| q.y > z0 + 1e-3 && q.y < z1 - 1e-3),
    );
    v.push(at(z1));
    v
}

pub(crate) fn loader_bucket(b: &LoaderBucket, o: &mut Out) {
    let hw = 0.5 * b.width as f32;
    let d = b.depth as f32;
    let path = b.path();
    let zf = -b.drop as f32;
    let lip = path[path.len() - 1];
    // Shell in one bent plate, painted outside, scoured inside.
    side(
        o,
        "paint",
        &band(&path, SHELL),
        &[],
        (-hw + 0.004, hw - 0.004),
    );
    let mut liner = path.clone();
    liner.reverse();
    side(
        o,
        "inside",
        &band(&liner, 0.0035),
        &[],
        (-hw + 0.021, hw - 0.021),
    );
    // Middle of the shell's thickness, where plates standing on it end.
    let mut mid = band(&path, 0.55 * SHELL).split_off(path.len());
    mid.reverse();
    both_sides(o, |o| {
        // Side plate, its front edge hollowed.
        let mut ol: Vec<Vec2> = path.clone();
        ol.extend([
            v2(0.60 * d, lip.y - 0.3),
            v2(0.76 * d, 0.34 * lip.y),
            v2(d - 0.1, zf + 0.2),
            v2(d - 0.06, zf + SHELL),
        ]);
        side(o, "paint", &ol, &[], (hw - 0.02, hw));
        // Side cutter on its front edge, corner wear plate below.
        let cut = [
            v2(0.79 * d, 0.3 * lip.y),
            v2(d - 0.085, zf + 0.2),
            v2(d - 0.05, zf + SHELL + 0.004),
            v2(d - 0.21, zf + SHELL + 0.004),
            v2(d - 0.22, zf + 0.2),
            v2(0.69 * d, 0.3 * lip.y),
        ];
        side(
            o,
            "edge",
            &rounded(&cut, 0.012),
            &[],
            (hw - 0.002, hw + 0.016),
        );
        for (x, z) in [
            (0.755 * d, 0.2 * lip.y),
            (d - 0.16, zf + 0.26),
            (d - 0.13, zf + 0.12),
        ] {
            bolt(o, "bolt", v3(x, hw + 0.016, z), Vec3::Y, 0.024);
        }
        // Arm ears: two plates round each arm's boss.
        let ys = 0.5 * b.arm_spacing as f32;
        let gap = 0.5 * b.arm_thickness as f32 + 0.0295;
        for s in [-1.0f32, 1.0] {
            let y = sorted(ys + s * gap, ys + s * (gap + 0.04));
            side(
                o,
                "paint",
                &ear(&mid, Vec2::ZERO, 0.125, zf + 0.09, 0.46),
                &[circle(Vec2::ZERO, 0.0462, 22)],
                y,
            );
        }
    });
    let k = v2(b.link_pin[0] as f32, b.link_pin[1] as f32);
    let g = 0.5 * b.link_width as f32 + 0.003;
    for s in [-1.0f32, 1.0] {
        side(
            o,
            "paint",
            &ear(&mid, k, 0.085, k.y - 0.36, k.y + 0.26),
            &[circle(k, 0.0362, 20)],
            sorted(s * g, s * (g + 0.036)),
        );
    }
    // Stiffeners: a tube along the lip, a flat along the back.
    boss(
        o,
        "paint",
        v3(lip.x - 0.03, -hw + 0.006, lip.y + 0.022),
        Vec3::Y,
        0.036,
        2.0 * hw - 0.012,
    );
    let w = 0.62 * hw;
    o_block(
        o,
        "paint",
        (lip.x - 0.044, lip.x - 0.028),
        (-w, w),
        (lip.y + 0.045, lip.y + 0.17),
    );
    // Base edge welded to the floor, bolted cutting edges under it.
    o_block(
        o,
        "paint",
        (d - 0.262, d - 0.06),
        (-hw + 0.003, hw - 0.003),
        (zf + 0.0225, zf + 0.0525),
    );
    let n = if hw > 1.2 { 4 } else { 2 };
    let seg = 2.0 * hw / n as f32;
    for i in 0..n {
        let y0 = -hw + seg * i as f32;
        let ol = [
            v2(d - 0.238, zf),
            v2(d, zf),
            v2(d - 0.03, zf + 0.0232),
            v2(d - 0.238, zf + 0.0232),
        ];
        side(o, "edge", &ol, &[], (y0 + 0.0015, y0 + seg - 0.0015));
        for j in 0..5 {
            let y = y0 + seg * (j as f32 + 0.5) / 5.0;
            bolt(o, "bolt", v3(d - 0.14, y, zf + 0.0525), Vec3::Z, 0.022);
        }
    }
    for i in 0..b.teeth {
        let y = -hw + 0.09 + (2.0 * hw - 0.18) * i as f32 / (b.teeth.max(2) - 1) as f32;
        let ol = [
            v2(d - 0.055, zf + 0.0525),
            v2(d - 0.055, zf + 0.024),
            v2(d - 0.026, zf + 0.022),
            v2(d + 0.004, zf - 0.0005),
            v2(d + 0.17, zf + 0.004),
            v2(d + 0.05, zf + 0.06),
            v2(d - 0.055, zf + 0.09),
        ];
        side(o, "edge", &ol, &[], (y - 0.045, y + 0.045));
    }
}

/// An ear's outline: round a pin at `c`, its foot on the shell between two
/// heights.
fn ear(shell: &[Vec2], c: Vec2, r: f32, z0: f32, z1: f32) -> Vec<Vec2> {
    let mut ol = between(shell, z0, z1);
    let top = ol[ol.len() - 1];
    let foot = ol[0];
    // Tangent angles from the foot and top points to the circle.
    let tan = |p: Vec2, s: f32| {
        let v = p - c;
        let a = (r / v.length().max(r * 1.001)).acos();
        v.y.atan2(v.x) + s * a
    };
    let a0 = tan(top, 1.0);
    let mut a1 = tan(foot, -1.0);
    while a1 < a0 {
        a1 += std::f32::consts::TAU;
    }
    for i in 0..=16 {
        ol.push(c + Vec2::from_angle(a0 + (a1 - a0) * i as f32 / 16.0) * r);
    }
    ol
}

// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct LoaderRear {
    pub axle: [f64; 2],
    pub track: f64,
    pub tyre: [f64; 2],
    pub steer: [f64; 3],
    pub steer_radius: f64,
    pub hitch_z: [f64; 2],
    pub platform_z: f64,
    pub cab: [f64; 2],
    pub cab_width: f64,
    pub hood_top: f64,
    pub tail: f64,
    pub hood_drop: f64,
    pub fenders: bool,
    /// (The articulated hauler's tractor is this frame turned round.)
    #[serde(skip)]
    pub nose: bool,
}

impl Default for LoaderRear {
    fn default() -> Self {
        Self {
            axle: [-1.675, 0.78],
            track: 2.06,
            tyre: [1.6, 0.6],
            steer: [-0.75, 0.46, 0.92],
            steer_radius: 0.05,
            hitch_z: [0.5, 1.3],
            platform_z: 1.78,
            cab: [-0.27, -1.66],
            cab_width: 1.4,
            hood_top: 2.5,
            tail: -3.85,
            hood_drop: 0.2,
            fenders: true,
            nose: false,
        }
    }
}

pub const LOADER_REAR_ROLES: &[&str] = FRAME_ROLES;

impl LoaderRear {
    pub fn check(&self) -> Result<(), String> {
        check_wheels(self.track, self.tyre)?;
        within("axle x", self.axle[0], -2.6, -1.0)?;
        within(
            "axle z",
            self.axle[1],
            0.4 * self.tyre[0],
            0.5 * self.tyre[0],
        )?;
        within("hitch_z", self.hitch_z[1] - self.hitch_z[0], 0.6, 1.4)?;
        within("platform_z", self.platform_z, self.hitch_z[1] + 0.16, 2.4)?;
        within("cab front", self.cab[0], -0.8, -0.2)?;
        within("cab length", self.cab[0] - self.cab[1], 1.0, 2.0)?;
        within(
            "cab_width",
            self.cab_width,
            1.0,
            self.track - self.tyre[1] + 0.1,
        )?;
        within(
            "hood_top",
            self.hood_top,
            self.platform_z + 0.5,
            self.platform_z + 1.4,
        )?;
        within("steer x", self.steer[0], -1.1, -0.6)?;
        within("hood_drop", self.hood_drop, 0.0, 0.7)?;
        within("steer y", self.steer[1], 0.36, 0.7)?;
        within(
            "tail",
            self.tail,
            self.axle[0] - 3.5,
            self.axle[0] - 0.5 * self.tyre[0] - 0.6,
        )
    }

    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        let s = self.steer.map(|v| v as f32);
        let (ax, az) = (self.axle[0] as f32, self.axle[1] as f32);
        let t = 0.5 * self.track as f32;
        let e = self.stack();
        named(vec![
            (
                "cab_mount",
                v3(
                    0.5 * (self.cab[0] + self.cab[1]) as f32,
                    0.0,
                    self.platform_z as f32,
                ),
            ),
            ("steer_base_l", v3(s[0], s[1], s[2])),
            ("steer_base_r", v3(s[0], -s[1], s[2])),
            ("axle", v3(ax, 0.0, az)),
            ("wheel_l", v3(ax, t, az)),
            ("wheel_r", v3(ax, -t, az)),
            ("exhaust_tip", self.stack_tip()),
            (
                "beacon",
                v3(
                    self.tail as f32 + 0.5,
                    0.0,
                    self.top_at(self.tail as f32 + 0.5),
                ),
            ),
        ])
    }

    /// The hood's top at `x`: level, then falling to the tail.
    fn top_at(&self, x: f32) -> f32 {
        let (x0, x1) = (self.cab[1] as f32 - 0.9, self.tail as f32 + 0.1);
        let t = ((x - x0) / (x1 - x0)).clamp(0.0, 1.0);
        self.hood_top as f32 - self.hood_drop as f32 * t * t * (1.4 - 0.4 * t)
    }

    /// The outlet: rearward on a loader's tail, outward on a nose (never at
    /// the windscreen behind it).
    fn stack_tip(&self) -> Vec3 {
        let e = self.stack();
        if self.nose {
            v3(e.x, e.y + 0.1, e.z + 0.72)
        } else {
            v3(e.x - 0.1, e.y, e.z + 0.72)
        }
    }

    fn stack(&self) -> Vec3 {
        let x = self.cab[1] as f32 - 0.5;
        // (A hauler's stands beside the cab's post, out of the view ahead.)
        let y = if self.nose { 0.52 } else { -0.3 };
        let x = if self.nose {
            self.cab[1] as f32 - 0.2
        } else {
            x
        };
        v3(x, y, self.top_at(x) - if self.nose { 0.03 } else { 0.0 })
    }
}

pub(crate) fn loader_rear(f: &LoaderRear, o: &mut Out) {
    let (ax, az) = (f.axle[0] as f32, f.axle[1] as f32);
    let k = f.tyre[0] as f32 / 1.6;
    let tr = 0.5 * f.tyre[0] as f32;
    let (h0, h1) = (f.hitch_z[0] as f32, f.hitch_z[1] as f32);
    let zp = f.platform_z as f32;
    let (cf, cb) = (f.cab[0] as f32, f.cab[1] as f32);
    let cw = 0.5 * f.cab_width as f32;
    let tail = f.tail as f32;
    let inner = 0.5 * (f.track - f.tyre[1]) as f32; // tyres' inner side
    let ry = 0.25; // rails
    let zr = az + 0.24 * k; // rails' underside over the axle
    let zt = zp - 0.13; // rails' top
    let xb = -0.46; // hitch bulkhead
    planet_axle(
        o,
        ("cast", "metal"),
        v3(ax, 0.0, az),
        f.track as f32,
        f.tyre,
        1.0,
    );
    // ---- hitch: a fork round each front ear, its pin through all three
    for z in [h0, h1] {
        let ol = lug(&[
            (v2(0.0, 0.0), 0.15),
            (v2(xb - 0.01, -ry), 0.0),
            (v2(xb - 0.01, ry), 0.0),
        ]);
        for s in [-1.0f32, 1.0] {
            flat(o, "chassis", &ol, &[], sorted(z + s * 0.032, z + s * 0.074));
        }
        let s = if z == h0 { -1.0f32 } else { 1.0 };
        for y in [-0.17f32, 0.17] {
            side(
                o,
                "chassis",
                &[
                    v2(xb - 0.003, z + s * 0.072),
                    v2(-0.24, z + s * 0.072),
                    v2(xb - 0.003, z + s * if s > 0.0 { 0.2 } else { 0.098 }),
                ],
                &[],
                (y - 0.011, y + 0.011),
            );
        }
        boss(o, "metal", v3(0.0, 0.0, z - 0.1), Vec3::Z, 0.06, 0.2);
        turned(
            o,
            "cast",
            v3(0.0, 0.0, z + 0.072),
            Vec3::Z,
            &[
                (0.0, 0.0),
                (0.1, 0.0),
                (0.095, 0.02),
                (0.05, 0.034),
                (0.0, 0.036),
            ],
        );
        bolt_circle(o, "metal", v3(0.0, 0.0, z + 0.09), Vec3::Z, 0.08, 6, 0.014);
    }
    shaft_fork(o, xb - 0.002, az + 0.02);
    o_block(
        o,
        "chassis",
        (xb - 0.03, xb),
        (-ry - 0.01, ry + 0.01),
        (h0 - 0.1, h1 + 0.1),
    );
    both_sides(o, |o| {
        // Frame rail: deep at the hitch, stepped up over the axle.
        let ol = rounded(
            &[
                v2(xb - 0.004, h0 - 0.1),
                v2(xb - 0.004, zt),
                v2(tail + 0.3, zt),
                v2(tail + 0.3, zr + 0.02),
                v2(ax + 0.36 * k, zr),
                v2(ax + 0.62 * k, h0 - 0.1),
            ],
            0.05,
        );
        side(o, "chassis", &ol, &[], (ry - 0.018, ry + 0.018));
        // Steering cylinder's base.
        let s = f.steer.map(|v| v as f32);
        cyl_lug_flat(
            o,
            "chassis",
            v3(s[0], s[1], s[2]),
            f.steer_radius as f32,
            &[v2(s[0] - 0.12, ry + 0.016), v2(s[0] + 0.12, ry + 0.016)],
        );
    });
    // ---- axle cradle: a trunnion each side of the bowl, hung in blocks
    for s in [-1.0f32, 1.0] {
        let x = ax + s * 0.31 * k;
        let (x0, x1) = sorted(x - 0.05, x + 0.05);
        across(
            o,
            "cast",
            &rounded(
                &[
                    v2(-ry - 0.004, zr + 0.16),
                    v2(-ry - 0.004, zr + 0.02),
                    v2(-0.16 * k, az - 0.02),
                    v2(-0.1 * k, az - 0.15 * k),
                    v2(0.1 * k, az - 0.15 * k),
                    v2(0.16 * k, az - 0.02),
                    v2(ry + 0.004, zr + 0.02),
                    v2(ry + 0.004, zr + 0.16),
                ],
                0.03,
            ),
            &[circle(v2(0.0, az), 0.1 * k + 0.001, 26)],
            (x0, x1),
        );
        for y in [-0.18f32, 0.18] {
            bolt(
                o,
                "metal",
                v3(x + s * 0.05, y, zr + 0.1),
                Vec3::X * s,
                0.026,
            );
        }
    }
    // (The rear trunnion: the bowl's back bearing.)
    boss(
        o,
        "cast",
        v3(ax - 0.15 * k, 0.0, az),
        -Vec3::X,
        0.0995 * k,
        0.24 * k,
    );
    // Drive shaft from the gearbox to the pinion.
    rod(
        o,
        "metal",
        &[v3(ax + 0.24 * k, 0.0, az), v3(xb - 0.014, 0.0, az + 0.02)],
        0.036,
        0.0,
    );
    // ---- cab floor and walkway, on brackets off the rails
    o_block(
        o,
        "dark",
        (cb + 0.02, cf - 0.02),
        (-cw + 0.06, cw - 0.06),
        (zt - 0.004, zp),
    );
    let yw = 0.5 * f.track as f32 + 0.5 * f.tyre[1] as f32 - 0.06; // walkway's edge
    let xw = ax + tr + 0.1; // its rear end, before the tyre
    both_sides(o, |o| {
        flat(
            o,
            "tread",
            &rect(xw, cf + 0.02, cw - 0.07, yw, 0.03),
            &[],
            (zp - 0.034, zp - 0.012),
        );
        across(
            o,
            "paint",
            &[
                v2(cw - 0.075, zt + 0.01),
                v2(yw - 0.02, zp - 0.075),
                v2(yw - 0.02, zp - 0.032),
                v2(cw - 0.075, zp - 0.032),
            ],
            &[],
            (cf - 0.06, cf - 0.03),
        );
        // High enough over the tyre it runs on along the cab, so the
        // door opens onto it; its rail stands clear of the door's swing.
        if zp - 0.1 > az + tr + 0.095 * k {
            flat(
                o,
                "tread",
                &rect(cb + 0.0, xw - 0.002, cw - 0.07, yw, 0.03),
                &[],
                (zp - 0.034, zp - 0.012),
            );
            o_block(
                o,
                "paint",
                (cb + 0.0, xw + 0.03),
                (yw - 0.03, yw - 0.008),
                (zp - 0.075, zp - 0.032),
            );
            o_block(
                o,
                "chassis",
                (cb + 0.03, cb + 0.09),
                (cw - 0.09, yw - 0.028),
                (zp - 0.075, zp - 0.032),
            );
            let (r0, r1) = (cb + 0.03, cf - 1.02);
            if r1 - r0 > 0.2 {
                let y = yw - 0.022;
                rod(
                    o,
                    "dark",
                    &[
                        v3(r0, y, zp - 0.02),
                        v3(r0, y, zp + 0.95),
                        v3(r1, y, zp + 0.95),
                        v3(r1, y, zp - 0.02),
                    ],
                    0.017,
                    0.09,
                );
                rod(
                    o,
                    "dark",
                    &[v3(r0, y, zp + 0.5), v3(r1, y, zp + 0.5)],
                    0.013,
                    0.0,
                );
                for x in [r0, r1] {
                    boss(o, "dark", v3(x, y, zp - 0.0125), Vec3::Z, 0.034, 0.008);
                }
            }
        }
        o_block(
            o,
            "paint",
            (xw + 0.032, cf - 0.0),
            (yw - 0.03, yw - 0.008),
            (zp - 0.09, zp - 0.032),
        );
        // Side box under it: tank left, batteries right.
        // (Clear of the steering cylinder's sweep, hung from the walkway.)
        let (z0, z1) = (h0 + 0.12, zp - 0.032);
        let (b0, b1) = (cw + 0.02, yw - 0.1);
        let sect = |x: f32| st(x, 0.5 * (b0 + b1), 0.5 * (z0 + z1), b1 - b0, z1 - z0, 0.04);
        moulded(o, "paint", &[sect(xw + 0.03), sect(cf - 0.09)], 0.012);
        // Ladder: two stiles, three treads.
        let yl = yw + 0.02;
        for x in [xw + 0.05, cf - 0.07] {
            o_block(
                o,
                "dark",
                (x - 0.012, x + 0.012),
                (yl - 0.035, yl + 0.035),
                (0.42, zp - 0.034),
            );
        }
        let steps = ((zp - 0.6) / 0.32).round().max(2.0) as usize;
        for i in 0..steps {
            let z = 0.46 + (zp - 0.46) / (steps as f32 + 0.06) * i as f32;
            o_block(
                o,
                "tread",
                (xw + 0.06, cf - 0.08),
                (yl - 0.075, yl + 0.06),
                (z, z + 0.026),
            );
        }
        // A grab hoop on the ladder's hitch side, a grab tube on the
        // other stile: nothing stands across the door.
        let g = xw + 0.05;
        rail(
            o,
            "dark",
            &[v3(g, yl + 0.095, 0.95), v3(g, yl + 0.095, zp - 0.12)],
            -Vec3::Y,
            0.061,
            0.013,
        );
        for x in [cf - 0.04] {
            rod(
                o,
                "dark",
                &[
                    v3(x, yw - 0.022, zp - 0.02),
                    v3(x, yw - 0.022, zp + 0.95),
                    v3(x, cw + 0.16, zp + 0.95),
                    v3(x, cw + 0.16, zp - 0.02),
                ],
                0.017,
                0.09,
            );
            for y in [yw - 0.022, cw + 0.16] {
                boss(o, "dark", v3(x, y, zp - 0.0125), Vec3::Z, 0.034, 0.008);
            }
        }
    });
    if f.fenders {
        let ends = guards(o, v2(ax, az), f.track as f32, f.tyre, 120.0, -6.0);
        both_sides(o, |o| {
            for e in &ends {
                beam(
                    o,
                    "paint",
                    v3(e.x, ry + 0.01, zt - 0.06),
                    v3(e.x, e.y, zt - 0.06),
                    0.07,
                    0.05,
                );
                beam(
                    o,
                    "paint",
                    v3(e.x, e.y, zt - 0.08),
                    v3(e.x, e.y, e.z + 0.02),
                    0.03,
                    0.05,
                );
            }
        });
    }
    // Filler on the left tank.
    let yt = yw - 0.14;
    boss(
        o,
        "dark",
        v3(cf - 0.093, yt, h0 + 0.6),
        Vec3::X,
        0.045,
        0.035,
    );
    // ---- hood
    let hy = (inner - 0.12).min(0.66); // half width
    let x0 = cb - 0.03;
    let x1 = tail + 0.12;
    let zh = zt - 0.03;
    let mut rings = Vec::new();
    let n = 12;
    for i in 0..=n {
        let x = x0 + (x1 - x0) * i as f32 / n as f32;
        let zt = f.top_at(x);
        let w = if i == n { 0.955 * hy } else { hy };
        // (Bottom corners tight, shoulders well rounded.)
        let r = 0.13;
        let mut ring = vec![v3(x, w - 0.004, zh), v3(x, w, zh + 0.03)];
        for k in 0..=8 {
            let a = std::f32::consts::FRAC_PI_2 * k as f32 / 8.0;
            ring.push(v3(x, w - r + r * a.cos(), zt - 0.02 - r + r * a.sin()));
        }
        for k in 1..8 {
            let y = (w - r) * (1.0 - k as f32 / 4.0);
            let c = 0.02 * (1.0 - (y / (w - r)).powi(2));
            ring.push(v3(x, y, zt - 0.02 + c));
        }
        for k in 0..=8 {
            let a = std::f32::consts::FRAC_PI_2 * (1.0 + k as f32 / 8.0);
            ring.push(v3(x, -w + r + r * a.cos(), zt - 0.02 - r + r * a.sin()));
        }
        ring.extend([v3(x, -w, zh + 0.03), v3(x, -w + 0.004, zh)]);
        rings.push(ring);
    }
    o.add("hood", skin(&rings));
    // Side doors with louvres.
    let xs = [x0 - 0.12, x0 + 0.5 * (x1 - x0) - 0.04, x1 + 0.16];
    both_sides(o, |o| {
        for i in 0..2 {
            let (a, b) = (xs[i] - 0.02, xs[i + 1] + 0.02);
            let (m, w) = (0.5 * (a + b), a - b);
            let zhi = f.top_at(b) - 0.17;
            let zlo = zh + 0.07;
            let y = hy - 0.0005;
            door(
                o,
                ("paint", "dark", "metal"),
                v3(m, y, 0.5 * (zlo + zhi)),
                Vec3::Y,
                (w, zhi - zlo),
                if i == 0 { -1.0 } else { 1.0 },
            );
            vent(
                o,
                ("dark", "dark"),
                v3(m, y + 0.0115, zlo + 0.6 * (zhi - zlo)),
                Vec3::Y,
                (0.62 * w, 0.42 * (zhi - zlo)),
                8,
            );
        }
    });
    // Radiator grille in the hood's tail.
    let zg = 0.5 * (zh + f.top_at(x1)) + 0.02;
    vent(
        o,
        ("dark", "dark"),
        v3(x1, 0.0, zg),
        -Vec3::X,
        (1.6 * hy, f.top_at(x1) - zh - 0.2),
        14,
    );
    let cy = 0.5 * f.track as f32 + 0.5 * f.tyre[1] as f32 - 0.1;
    let xc = ax - tr - 0.14;
    if f.nose {
        front_bumper(f, o, (xc, x1, hy, cy, zh));
    } else {
        counterweight(f, o, (xc, x1, hy, cy, zt));
    }
    // ---- on the hood: exhaust, pre-cleaner, grab rails
    let e = f.stack();
    turned(
        o,
        "exhaust",
        v3(e.x, e.y, e.z - 0.03),
        Vec3::Z,
        &[
            (0.0, 0.0),
            (0.12, 0.0),
            (0.12, 0.03),
            (0.055, 0.034),
            (0.055, 0.09),
            (0.095, 0.12),
            (0.095, 0.36),
            (0.06, 0.4),
            (0.0, 0.402),
        ],
    );
    pipe(
        o,
        "exhaust",
        &[
            v3(e.x, e.y, e.z + 0.36),
            v3(e.x, e.y, e.z + 0.62),
            f.stack_tip(),
        ],
        0.044,
        0.04,
        0.1,
    );
    turned(
        o,
        "rubber",
        v3(e.x, 0.3, e.z - 0.03),
        Vec3::Z,
        &[
            (0.0, 0.0),
            (0.065, 0.0),
            (0.065, 0.13),
            (0.075, 0.135),
            (0.13, 0.16),
            (0.135, 0.22),
            (0.1, 0.27),
            (0.0, 0.28),
        ],
    );
    both_sides(o, |o| {
        let a = x0 - 0.75;
        let pts: Vec<Vec3> = (0..4)
            .map(|i| {
                let x = a + (x1 + 0.35 - a) * i as f32 / 3.0;
                v3(x, hy - 0.16, f.top_at(x) + 0.09)
            })
            .collect();
        rail(o, "dark", &pts, -Vec3::Z, 0.106, 0.014);
    });
}

/// The loader's counterweight round the tail, tow pin and tail lamps.
fn counterweight(f: &LoaderRear, o: &mut Out, (xc, x1, hy, cy, zt): (f32, f32, f32, f32, f32)) {
    let tail = f.tail as f32;
    let (c0, c1) = (f.hitch_z[0] as f32 + 0.1, zt - 0.02);
    let zc = 0.5 * (c0 + c1);
    // One thick casting: rounded in plan, its belly rising to the tail,
    // a raised back that wraps the grille's foot.
    let h = c1 - c0;
    let up = |k: f32| (zc + 0.5 * k * h, (1.0 - k) * h);
    let (z_a, h_a) = up(0.4);
    let (z_b, h_b) = up(0.33);
    let (z_c, h_c) = up(0.2);
    let (z_d, h_d) = up(0.06);
    moulded(
        o,
        "weight",
        &[
            st(tail, 0.0, z_a - 0.03, 1.3 * cy, h_a - 0.12, 0.07),
            st(tail + 0.05, 0.0, z_a, 1.5 * cy, h_a - 0.03, 0.085),
            st(tail + 0.16, 0.0, z_b, 1.72 * cy, h_b, 0.09),
            st(tail + 0.36, 0.0, z_c, 1.92 * cy, h_c, 0.09),
            st(tail + 0.62, 0.0, z_d, 2.0 * cy, h_d, 0.08),
            st(xc - 0.06, 0.0, zc, 2.0 * cy, h, 0.075),
            st(xc, 0.0, zc + 0.03, 1.97 * cy, h - 0.08, 0.06),
        ],
        0.025,
    );
    // The step up under the hood's tail.
    let zu = c1 - 0.03;
    moulded(
        o,
        "weight",
        &[
            st(x1 - 0.17, 0.0, zu + 0.055, 1.5 * hy, 0.12, 0.045),
            st(x1 - 0.1, 0.0, zu + 0.075, 1.9 * hy, 0.17, 0.055),
            st(x1 - 0.005, 0.0, zu + 0.08, 2.05 * hy, 0.18, 0.055),
        ],
        0.015,
    );
    // Cast-in lifting eyes on the shoulders.
    both_sides(o, |o| {
        for x in [tail + 0.42, xc - 0.2] {
            side(
                o,
                "weight",
                &lug(&[
                    (v2(x, c1 + 0.035), 0.045),
                    (v2(x - 0.075, c1 - 0.02), 0.0),
                    (v2(x + 0.075, c1 - 0.02), 0.0),
                ]),
                &[circle(v2(x, c1 + 0.035), 0.022, 16)],
                (0.84 * cy, 0.84 * cy + 0.035),
            );
        }
    });
    let zc = z_a - 0.03;
    tow_jaw(o, tail, zc);
    both_sides(o, |o| {
        // Lamp cluster in one guarded housing.
        let yh = 0.42 * cy;
        o_block(
            o,
            "dark",
            (tail - 0.022, tail + 0.03),
            (yh - 0.19, yh + 0.19),
            (zc + 0.005, zc + 0.135),
        );
        for (i, role) in ["red", "amber", "lens"].into_iter().enumerate() {
            let y = yh + 0.12 - 0.12 * i as f32;
            lamp(
                o,
                ("dark", role),
                v3(tail - 0.03, y, zc + 0.07),
                -Vec3::X,
                0.045,
            );
        }
        box_lamp(o, v3(x1 + 0.1, 0.55 * hy, f.top_at(x1 + 0.1) - 0.022), -1.0);
    });
}

/// A flat outline (y, z) along x.
fn flat_x(o: &mut Out, role: &str, x: (f32, f32), ol: &[Vec2]) {
    across(o, role, ol, &[], x);
}

fn tow_jaw(o: &mut Out, tail: f32, zc: f32) {
    for z in [zc - 0.13, zc + 0.05] {
        o_block(
            o,
            "cast",
            (tail - 0.09, tail + 0.01),
            (-0.085, 0.085),
            (z - 0.016, z + 0.016),
        );
    }
    boss(
        o,
        "metal",
        v3(tail - 0.055, 0.0, zc - 0.18),
        Vec3::Z,
        0.021,
        0.27,
    );
    boss(
        o,
        "metal",
        v3(tail - 0.055, 0.0, zc + 0.085),
        Vec3::Z,
        0.032,
        0.012,
    );
}

/// The hauler's front bumper with head lamps let into its ends, a skid
/// plate under it and the radiator's lower guard.
fn front_bumper(f: &LoaderRear, o: &mut Out, (xc, x1, hy, cy, zh): (f32, f32, f32, f32, f32)) {
    let tail = f.tail as f32;
    let z0 = f.hitch_z[0] as f32 + 0.12;
    let (zc, h) = (z0 + 0.21, 0.42);
    let w = 0.94 * cy;
    moulded(
        o,
        "dark",
        &[
            st(tail, 0.0, zc, 1.62 * w, h - 0.06, 0.05),
            st(tail + 0.08, 0.0, zc, 1.9 * w, h, 0.055),
            st(tail + 0.22, 0.0, zc, 2.0 * w, h, 0.055),
            st((tail + 0.46).min(xc), 0.0, zc, 2.0 * w, h - 0.04, 0.05),
        ],
        0.015,
    );
    tow_jaw(o, tail, zc);
    // Skid plate from under the bumper back to the axle.
    side(
        o,
        "dark",
        &band(
            &[
                v2(tail + 0.12, zc - 0.5 * h + 0.03),
                v2(tail + 0.4, zc - 0.5 * h - 0.09),
                v2(xc + 0.02, zc - 0.5 * h - 0.09),
            ],
            0.016,
        ),
        &[],
        (-0.55, 0.55),
    );
    // Guard between bumper and hood, on the rails' ends.
    o_block(
        o,
        "paint",
        (x1 + 0.02, x1 + 0.32),
        (-hy + 0.02, hy - 0.02),
        (zc + 0.5 * h - 0.02, zh + 0.012),
    );
    vent(
        o,
        ("dark", "dark"),
        v3(x1 + 0.02, 0.0, 0.5 * (zc + 0.5 * h + zh)),
        -Vec3::X,
        (1.4 * hy, (zh - zc - 0.5 * h - 0.1).max(0.08)),
        6,
    );
    // On a long nose the engine bay behind the guard would stand open.
    if xc - x1 > 0.75 {
        let (a, b) = (x1 + 0.316, xc - 0.02);
        let zb = zc + 0.5 * h + 0.03;
        // Engine and sump over the skid plate.
        moulded(
            o,
            "cast",
            &[
                st(
                    a + 0.05,
                    0.0,
                    0.5 * (zc - 0.17 + zh),
                    0.62,
                    zh - zc + 0.17,
                    0.05,
                ),
                st(
                    b - 0.1,
                    0.0,
                    0.5 * (zc - 0.1 + zh),
                    0.62,
                    zh - zc + 0.1,
                    0.05,
                ),
            ],
            0.015,
        );
        both_sides(o, |o| {
            // The hood's lower side panel, cut up towards the wheel.
            side(
                o,
                "paint",
                &rounded(
                    &[
                        v2(a, zh + 0.012),
                        v2(b, zh + 0.012),
                        v2(b, zh - 0.16),
                        v2(a + 0.45 * (b - a), zb),
                        v2(a, zb),
                    ],
                    0.02,
                ),
                &[],
                (hy - 0.045, hy - 0.02),
            );
            vent(
                o,
                ("dark", "dark"),
                v3(a + 0.24 * (b - a), hy - 0.0205, 0.5 * (zb + zh)),
                Vec3::Y,
                (0.32 * (b - a), 0.5 * (zh - zb)),
                5,
            );
        });
    }
    both_sides(o, |o| {
        // Head lamps in one framed cluster: high, low, indicator.
        let yh = 0.56 * w;
        flat_x(
            o,
            "metal",
            (tail - 0.012, tail + 0.03),
            &rect(yh - 0.255, yh + 0.215, zc - 0.075, zc + 0.125, 0.035),
        );
        flat_x(
            o,
            "dark",
            (tail - 0.018, tail + 0.02),
            &rect(yh - 0.24, yh + 0.2, zc - 0.06, zc + 0.11, 0.028),
        );
        for (dy, r, role) in [
            (0.12f32, 0.066, "lens"),
            (-0.04, 0.066, "lens"),
            (-0.175, 0.045, "amber"),
        ] {
            lamp(
                o,
                ("dark", role),
                v3(tail - 0.03, yh + dy, zc + 0.025),
                -Vec3::X,
                r,
            );
        }
    });
}
