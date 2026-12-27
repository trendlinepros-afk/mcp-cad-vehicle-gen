//! Ready-made pieces for a six-wheel articulated dump truck: the tractor,
//! the rear frame with its bogie, and the body with sloped floor.

use glam::{Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::generators::Out;
use crate::kit::*;
use crate::pieces_haul::o_block;
use crate::pieces_loader::{cyl_lug_flat, loader_rear, planet_axle, LoaderRear, FRAME_ROLES};

pub const DOC: &str = r#"- hauler_tractor: an articulated dump truck's front half, origin = the articulation pin on the ground, facing +X: hitch forks, rails, front axle, cab platform with ladders and handrails, sloping engine hood with louvred doors, grille, bumper with head lamps, exhaust. axle [x, z] ([1.85, 0.78]), track (2.2), tyre [diameter, width] ([1.6, 0.6]), steer [x, y, z] ([0.8, 0.46, 0.92] base pins of the steering cylinders), steer_radius (0.05), hitch_z ([0.5, 1.3]), platform_z (1.78), cab [rear x, front x] ([0.54, 2.12]: its front a little ahead of the axle, as on real ones; the ladder fills the space between the tyre and the rear x, at least 0.35 m), cab_width (1.46), hood_top (2.5), hood_drop (0.55 to the nose), nose (4.3: well ahead of the wheels; from there on the engine bay is closed with side panels, shorter it looks like a loader's tail), fenders (true). Anchors: cab_mount, steer_base_l/r, axle, wheel_l/r, exhaust_tip.
- hauler_frame: the rear half on a hinge about z at the same origin: hitch ears, oscillation drum with its bolted ring, box rails, two drive axles on walking beams, body hinge ears, hoist cylinder bases, body rest pads. axles [x, x] ([-2.75, -4.45]), axle_z (0.78), track, tyre, steer [x, y, z] ([-0.445, 0.44, 0.92] rod pins), steer_radius, hitch_z, body_hinge [x, z] ([-5.0, 1.5]), hoist [x, y, z] ([-1.55, 0.62, 0.94]), hoist_radius (0.08). Anchors: body_hinge, hoist_base_l/r, steer_rod_l/r, wheel_ml/mr (middle axle), wheel_rl/rr, pads.
- haul_body: the dump body, origin = the hinge's middle, hinge y -68 (tipped) to 0: floor with chines, tail chute rising to the back, ribbed sides, leaning front wall with a rock guard, top rail. width (2.7), front (4.2 hinge to the floor's front), tail (0.75 behind the hinge), height (1.45 floor to rail), floor (0.24 floor above the hinge), tail_rise (0.5), ribs (5 a side), hoist [x, y, z] ([1.5, 0.62, 0.0] rod pins), hoist_radius (0.08), rail_y (0.36 = the frame's rails: its hinge ears and rest pads). Roles paint, inside (worn steel), metal, rubber. Anchors: hoist_l/r, floor_front, tail.
Joining them: root = hauler_tractor; hauler_frame at [0,0,0] on hinge z (-42 to 42) with contacts pin at [0,0,0.5] and [0,0,1.3]; haul_body at body_hinge. Cylinders: steer_l/r tractor -> frame, hoist_l/r frame -> body. Tyres (kind tyre, tread rock) are your own parts at the wheel anchors. Roles of both halves: paint, hood, chassis (frames and hitch), weight (the bumper), lip (fender edge), dark, cast, metal, tread, lens, red, amber, exhaust, rubber; chassis, weight and hood are paint when left out: give the first two a dark grey. A drive shaft with its joint crosses the hinge."#;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct HaulerTractor {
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
    pub hood_drop: f64,
    pub nose: f64,
    pub fenders: bool,
}

impl Default for HaulerTractor {
    fn default() -> Self {
        Self {
            axle: [1.85, 0.78],
            track: 2.2,
            tyre: [1.6, 0.6],
            steer: [0.8, 0.46, 0.92],
            steer_radius: 0.05,
            hitch_z: [0.5, 1.3],
            platform_z: 1.78,
            cab: [0.54, 2.12],
            cab_width: 1.46,
            hood_top: 2.5,
            hood_drop: 0.55,
            nose: 4.3,
            fenders: true,
        }
    }
}

pub const HAULER_TRACTOR_ROLES: &[&str] = FRAME_ROLES;

impl HaulerTractor {
    fn turned(&self) -> LoaderRear {
        LoaderRear {
            axle: [-self.axle[0], self.axle[1]],
            track: self.track,
            tyre: self.tyre,
            steer: [-self.steer[0], self.steer[1], self.steer[2]],
            steer_radius: self.steer_radius,
            hitch_z: self.hitch_z,
            platform_z: self.platform_z,
            cab: [-self.cab[0], -self.cab[1]],
            cab_width: self.cab_width,
            hood_top: self.hood_top,
            hood_drop: self.hood_drop,
            tail: -self.nose,
            fenders: self.fenders,
            nose: true,
        }
    }

    pub fn check(&self) -> Result<(), String> {
        self.turned()
            .check()
            .map_err(|e| format!("{e} (hauler_tractor counts x forward of the articulation: use the same number, positive)"))
    }

    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        self.turned()
            .anchors()
            .into_iter()
            .filter(|(n, _)| *n != "beacon")
            .map(|(n, p)| {
                // (Turned round: its left is this one's right.)
                let n = match n {
                    "steer_base_l" => "steer_base_r",
                    "steer_base_r" => "steer_base_l",
                    "wheel_l" => "wheel_r",
                    "wheel_r" => "wheel_l",
                    n => n,
                };
                (n, [-p[0], -p[1], p[2]])
            })
            .collect()
    }
}

pub(crate) fn hauler_tractor(h: &HaulerTractor, o: &mut Out) {
    let mut one = Out::default();
    loader_rear(&h.turned(), &mut one);
    set(
        o,
        one,
        Quat::from_rotation_z(std::f32::consts::PI),
        Vec3::ZERO,
    );
}

// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct HaulerFrame {
    pub axles: [f64; 2],
    pub axle_z: f64,
    pub track: f64,
    pub tyre: [f64; 2],
    pub steer: [f64; 3],
    pub steer_radius: f64,
    pub hitch_z: [f64; 2],
    pub body_hinge: [f64; 2],
    pub hoist: [f64; 3],
    pub hoist_radius: f64,
}

impl Default for HaulerFrame {
    fn default() -> Self {
        Self {
            axles: [-2.75, -4.45],
            axle_z: 0.78,
            track: 2.2,
            tyre: [1.6, 0.6],
            steer: [-0.445, 0.44, 0.92],
            steer_radius: 0.05,
            hitch_z: [0.5, 1.3],
            body_hinge: [-5.0, 1.5],
            hoist: [-1.55, 0.62, 0.94],
            hoist_radius: 0.08,
        }
    }
}

pub const HAULER_FRAME_ROLES: &[&str] = FRAME_ROLES;

impl HaulerFrame {
    pub fn check(&self) -> Result<(), String> {
        within("tyre diameter", self.tyre[0], 0.8, 2.6)?;
        within("tyre width", self.tyre[1], 0.2, 1.0)?;
        within("track", self.track, 1.3 + self.tyre[1], 3.6)?;
        within(
            "axle spacing",
            self.axles[0] - self.axles[1],
            self.tyre[0] + 0.05,
            3.0,
        )?;
        within(
            "middle axle x",
            self.axles[0],
            -4.5,
            -0.9 - 0.5 * self.tyre[0],
        )?;
        within(
            "axle_z",
            self.axle_z,
            0.4 * self.tyre[0],
            0.5 * self.tyre[0],
        )?;
        within("hitch_z", self.hitch_z[1] - self.hitch_z[0], 0.6, 1.4)?;
        within(
            "body_hinge x",
            self.body_hinge[0],
            self.axles[1] - 1.5,
            self.axles[1],
        )?;
        within("body_hinge z", self.body_hinge[1], self.axle_z + 0.55, 2.4)?;
        within("hoist x", self.hoist[0], self.axles[0] + 0.5, -0.9)?;
        within(
            "hoist y",
            self.hoist[1],
            0.55,
            0.5 * (self.track - self.tyre[1]) - 0.1,
        )?;
        within("steer y", self.steer[1], 0.36, 0.7)
    }

    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        let s = self.steer.map(|v| v as f32);
        let h = self.hoist.map(|v| v as f32);
        let t = 0.5 * self.track as f32;
        let (a, b, z) = (
            self.axles[0] as f32,
            self.axles[1] as f32,
            self.axle_z as f32,
        );
        named(vec![
            (
                "body_hinge",
                v3(self.body_hinge[0] as f32, 0.0, self.body_hinge[1] as f32),
            ),
            ("hoist_base_l", v3(h[0], h[1], h[2])),
            ("hoist_base_r", v3(h[0], -h[1], h[2])),
            ("steer_rod_l", v3(s[0], s[1], s[2])),
            ("steer_rod_r", v3(s[0], -s[1], s[2])),
            ("wheel_ml", v3(a, t, z)),
            ("wheel_mr", v3(a, -t, z)),
            ("wheel_rl", v3(b, t, z)),
            ("wheel_rr", v3(b, -t, z)),
            (
                "pads",
                v3(self.axles[0] as f32 + 1.0, 0.0, self.rails().1 + 0.045),
            ),
        ])
    }

    /// Rails' underside and top.
    fn rails(&self) -> (f32, f32) {
        let k = self.tyre[0] as f32 / 1.6;
        let z0 = self.axle_z as f32 + 0.245 * k;
        (z0, (self.body_hinge[1] as f32 - 0.05).max(z0 + 0.25))
    }
}

/// The rails' middle from the centre line, half their width.
const RY: f32 = 0.36;
const RW: f32 = 0.055;

pub(crate) fn hauler_frame(f: &HaulerFrame, o: &mut Out) {
    let k = f.tyre[0] as f32 / 1.6;
    let (xa, xb, az) = (f.axles[0] as f32, f.axles[1] as f32, f.axle_z as f32);
    let (h0, h1) = (f.hitch_z[0] as f32, f.hitch_z[1] as f32);
    let (hx, hz) = (f.body_hinge[0] as f32, f.body_hinge[1] as f32);
    let (z0, z1) = f.rails();
    let zm = 0.5 * (h0 + h1);
    for x in [xa, xb] {
        planet_axle(
            o,
            ("cast", "metal"),
            v3(x, 0.0, az),
            f.track as f32,
            f.tyre,
            1.0,
        );
    }
    // Drive shafts between the bowls and to the drum.
    rod(
        o,
        "metal",
        &[v3(xa - 0.19 * k, 0.0, az), v3(xb + 0.25 * k, 0.0, az)],
        0.036,
        0.0,
    );
    rod(
        o,
        "metal",
        &[v3(xa + 0.25 * k, 0.0, az), v3(-0.99, 0.0, zm - 0.02)],
        0.036,
        0.0,
    );
    // ---- hitch: ears, bulkhead, the drum the rear half rolls on
    let bore = circle(v2(0.0, 0.0), 0.0615, 24);
    for z in [h0, h1] {
        flat(
            o,
            "chassis",
            &lug(&[
                (v2(0.0, 0.0), 0.15),
                (v2(-0.37, -0.26), 0.0),
                (v2(-0.37, 0.26), 0.0),
            ]),
            std::slice::from_ref(&bore),
            (z - 0.03, z + 0.03),
        );
    }
    across(
        o,
        "chassis",
        &rounded(
            &[
                v2(-0.28, h0 - 0.06),
                v2(0.28, h0 - 0.06),
                v2(0.28, h1 + 0.06),
                v2(-0.28, h1 + 0.06),
            ],
            0.05,
        ),
        &[],
        (-0.405, -0.36),
    );
    crate::pieces_loader::shaft_eye(o, -0.362, az + 0.02);
    // Hoses on from the hitch, over the drum that turns below them.
    for i in 0..4 {
        let y = -0.12 + 0.08 * i as f32;
        rod(
            o,
            "rubber",
            &[
                v3(-0.4, y, h1 - 0.02),
                v3(-0.52, y, h1 - 0.02),
                v3(-0.66, y, h1 + 0.03),
                v3(-0.8, y, h1 - 0.02),
                v3(-0.935, y, h1 - 0.02),
            ],
            0.0125,
            0.1,
        );
    }
    o_block(
        o,
        "dark",
        (-0.68, -0.64),
        (-0.15, 0.15),
        (h1 - 0.014, h1 + 0.01),
    );
    both_sides(o, |o| {
        let s = f.steer.map(|v| v as f32);
        o_block(
            o,
            "chassis",
            (s[0] - 0.105, -0.362),
            (0.265, 0.295),
            (s[2] - 0.16, s[2] + 0.16),
        );
        cyl_lug_flat(
            o,
            "chassis",
            v3(s[0], s[1], s[2]),
            f.steer_radius as f32,
            &[v2(s[0] - 0.09, 0.293), v2(s[0] + 0.075, 0.293)],
        );
    });
    let rd = 0.27;
    turned(
        o,
        "cast",
        v3(-0.4, 0.0, zm),
        -Vec3::X,
        &[
            (0.0, 0.0),
            (rd - 0.03, 0.0),
            (rd - 0.03, 0.18),
            (rd + 0.05, 0.185),
            (rd + 0.05, 0.225),
            (rd + 0.02, 0.228),
            (rd + 0.02, 0.242),
            (rd + 0.05, 0.245),
            (rd + 0.05, 0.285),
            (rd, 0.29),
            (rd, 0.62),
            (0.0, 0.62),
        ],
    );
    bolt_circle(
        o,
        "metal",
        v3(-0.585, 0.0, zm),
        Vec3::X,
        rd + 0.022,
        20,
        0.02,
    );
    // ---- frame: neck plates from the drum up to the rails, the rails
    across(
        o,
        "chassis",
        &rounded(
            &[
                v2(-RY - RW + 0.004, zm - 0.33),
                v2(RY + RW - 0.004, zm - 0.33),
                v2(RY + RW - 0.004, z1 - 0.01),
                v2(-RY - RW + 0.004, z1 - 0.01),
            ],
            0.04,
        ),
        &[],
        (-0.99, -0.93),
    );
    let xe = hx - 0.16; // rails' rear end
    both_sides(o, |o| {
        let ol = rounded(
            &[
                v2(-0.935, zm - 0.32),
                v2(-0.935, z1),
                v2(xe, z1),
                v2(xe, z0 + 0.1),
                v2(xe + 0.3, z0),
                v2(xa + 0.62 * k, z0),
                v2(xa + 1.0 * k, zm - 0.32),
            ],
            0.05,
        );
        side(o, "chassis", &ol, &[], (RY - RW, RY + RW));
        // Flange strips along top and bottom, welded.
        o_block(
            o,
            "chassis",
            (xe + 0.02, -1.0),
            (RY - RW - 0.018, RY + RW + 0.018),
            (z1 - 0.004, z1 + 0.014),
        );
        weld(
            o,
            "chassis",
            &[
                v3(xe + 0.1, RY + RW + 0.001, z1 - 0.006),
                v3(-1.05, RY + RW + 0.001, z1 - 0.006),
            ],
            0.01,
        );
        // Walking beam: a box between the axles on a trunnion off the rail.
        let xm = 0.5 * (xa + xb);
        let y = RY + RW + 0.115;
        let ol = rounded(
            &[
                v2(xa + 0.13 * k, az - 0.02),
                v2(xa + 0.13 * k, az + 0.155 * k),
                v2(xa - 0.3 * k, az + 0.16 * k),
                v2(xm + 0.16, az + 0.29 * k),
                v2(xm - 0.16, az + 0.29 * k),
                v2(xb + 0.3 * k, az + 0.16 * k),
                v2(xb - 0.13 * k, az + 0.155 * k),
                v2(xb - 0.13 * k, az - 0.02),
                v2(xb + 0.24 * k, az - 0.06),
                v2(xm, az + 0.03 * k),
                v2(xa - 0.24 * k, az - 0.06),
            ],
            0.05,
        );
        side(o, "chassis", &ol, &[], (y - 0.05, y + 0.05));
        let zt = az + 0.17 * k;
        boss(o, "cast", v3(xm, y - 0.012, zt), Vec3::Y, 0.1, 0.085);
        boss(
            o,
            "cast",
            v3(xm, RY - 0.01, zt),
            Vec3::Y,
            0.07,
            y - RY - 0.02,
        );
        bolt_circle(o, "metal", v3(xm, y + 0.073, zt), Vec3::Y, 0.075, 6, 0.018);
        side(
            o,
            "chassis",
            &lug(&[
                (v2(xm, zt), 0.11),
                (v2(xm - 0.22, z0 + 0.03), 0.0),
                (v2(xm + 0.22, z0 + 0.03), 0.0),
            ]),
            &[],
            (RY - 0.03, RY + 0.03),
        );
        // Hoist base: a bracket off the rail's drop, two ears.
        let h = f.hoist.map(|v| v as f32);
        let r = f.hoist_radius as f32;
        o_block(
            o,
            "chassis",
            (h[0] - 0.05, h[0] + 0.24),
            (RY + RW - 0.004, h[1] + 1.36 * r + 0.012),
            (h[2] - 0.22, h[2] - 1.4 * r),
        );
        cyl_lug(
            o,
            "chassis",
            v3(h[0], h[1], h[2]),
            r,
            &[
                v2(h[0] - 0.02, h[2] - 1.4 * r - 0.004),
                v2(h[0] + 0.2, h[2] - 1.4 * r - 0.004),
            ],
        );
        // Body hinge ears and a rest pad.
        let bored = circle(v2(hx, hz), 0.0412, 20);
        for s in [-1.0f32, 1.0] {
            side(
                o,
                "chassis",
                &lug(&[
                    (v2(hx, hz), 0.095),
                    (v2(hx - 0.14, z1 - 0.06), 0.0),
                    (v2(hx + 0.2, z1 - 0.06), 0.0),
                ]),
                std::slice::from_ref(&bored),
                sorted(RY + s * (RW + 0.0005), RY + s * (RW + 0.028)),
            );
        }
        for x in [xa + 1.0, xm + 0.2] {
            o_block(
                o,
                "rubber",
                (x - 0.16, x + 0.16),
                (RY - 0.05, RY + 0.05),
                (z1 + 0.012, z1 + 0.045),
            );
        }
        // Lamp clusters in guarded housings on arms off the rails' ends.
        let (yl, zl) = (0.6f32, 0.5 * (z0 + 0.1 + z1) - 0.03);
        o_block(
            o,
            "chassis",
            (xe + 0.012, xe + 0.05),
            (RY + RW - 0.004, yl + 0.1),
            (zl - 0.03, zl + 0.03),
        );
        o_block(
            o,
            "dark",
            (xe - 0.035, xe + 0.014),
            (yl - 0.165, yl + 0.165),
            (zl - 0.065, zl + 0.065),
        );
        side(
            o,
            "dark",
            &[
                v2(xe - 0.085, zl + 0.063),
                v2(xe + 0.012, zl + 0.063),
                v2(xe + 0.012, zl + 0.071),
                v2(xe - 0.085, zl + 0.071),
            ],
            &[],
            (yl - 0.175, yl + 0.175),
        );
        for (i, role) in ["red", "amber", "lens"].into_iter().enumerate() {
            lamp(
                o,
                ("dark", role),
                v3(xe - 0.043, yl + 0.105 - 0.105 * i as f32, zl),
                -Vec3::X,
                0.042,
            );
        }
    });
    // Cross members.
    for x in [xa + 0.9, 0.5 * (xa + xb), xe + 0.12] {
        let zz = if x > xa { z0 + 0.08 } else { z0 + 0.13 };
        boss(
            o,
            "chassis",
            v3(x, -RY + 0.004, zz),
            Vec3::Y,
            0.065,
            2.0 * RY - 0.008,
        );
    }
    // Hoist and brake lines in clamps along the left rail.
    for i in 0..3 {
        let z = z1 - 0.07 - 0.035 * i as f32;
        rod(
            o,
            "metal",
            &[
                v3(-0.985, RY - RW - 0.017, z),
                v3(xb + 0.3, RY - RW - 0.017, z),
            ],
            0.008,
            0.0,
        );
    }
    let mut x = -1.3;
    while x > xb + 0.4 {
        o_block(
            o,
            "dark",
            (x - 0.02, x + 0.02),
            (RY - RW - 0.03, RY - RW + 0.004),
            (z1 - 0.165, z1 - 0.045),
        );
        x -= 0.7;
    }
}

// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct HaulBody {
    pub width: f64,
    pub front: f64,
    pub tail: f64,
    pub height: f64,
    pub floor: f64,
    pub tail_rise: f64,
    pub ribs: usize,
    pub hoist: [f64; 3],
    pub hoist_radius: f64,
    pub rail_y: f64,
}

impl Default for HaulBody {
    fn default() -> Self {
        Self {
            width: 2.7,
            front: 4.2,
            tail: 0.75,
            height: 1.45,
            floor: 0.24,
            tail_rise: 0.5,
            ribs: 5,
            hoist: [1.5, 0.62, 0.0],
            hoist_radius: 0.08,
            rail_y: 0.36,
        }
    }
}

pub const HAUL_BODY_ROLES: &[&str] = &["paint", "inside", "metal", "rubber"];

/// A plate through pairs of points along its run, `t` thick toward `n`.
fn strip(o: &mut Out, role: &str, rows: &[(Vec3, Vec3)], t: f32, inward: impl Fn(usize) -> Vec3) {
    let rings: Vec<Vec<Vec3>> = rows
        .iter()
        .enumerate()
        .map(|(i, (a, b))| {
            let n = inward(i) * t;
            vec![*a, *b, *b + n, *a + n]
        })
        .collect();
    o.add(role, skin(&rings));
}

impl HaulBody {
    /// Loads slide back over the floor and up the tail.
    pub(crate) fn rub(&self) -> vs_scene::Rub {
        let (f, t, hw) = (self.front as f32, self.tail as f32, 0.5 * self.width as f32);
        let (z0, h) = (self.floor as f32, self.height as f32);
        vs_scene::Rub {
            node: 0,
            origin: [0.5 * (f - t), 0.0, z0],
            along: [-1.0, 0.0, 0.0],
            up: [0.0, 0.0, 1.0],
            reach: f + t,
            height: h,
            // (Up to the headboard's foot: its ribs outside stay painted.)
            bed: Some([[-t, -hw, z0], [f, hw, z0 + h]]),
            hollow: None,
        }
    }

    pub fn check(&self) -> Result<(), String> {
        within("width", self.width, 1.8, 4.2)?;
        within("front", self.front, 2.4, 6.5)?;
        within("tail", self.tail, 0.3, 1.6)?;
        within("height", self.height, 0.7, 2.4)?;
        within("floor", self.floor, 0.2, 0.6)?;
        within("tail_rise", self.tail_rise, 0.1, 0.6 * self.height)?;
        count("ribs", self.ribs, 2, 9)?;
        within("hoist x", self.hoist[0], 0.8, 0.8 * self.front)?;
        within("hoist y", self.hoist[1], 0.4, 0.45 * self.width)?;
        within("hoist z", self.hoist[2], -0.2, self.floor - 0.2)?;
        within("rail_y", self.rail_y, 0.25, 0.6)
    }

    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        let h = self.hoist.map(|v| v as f32);
        named(vec![
            ("hoist_l", v3(h[0], h[1], h[2])),
            ("hoist_r", v3(h[0], -h[1], h[2])),
            ("floor_front", v3(self.front as f32, 0.0, self.floor as f32)),
            (
                "tail",
                v3(-self.tail as f32, 0.0, (self.floor + self.tail_rise) as f32),
            ),
        ])
    }

    /// Floor height, chine height, rail height and half width at `x`.
    fn at(&self, x: f32) -> (f32, f32, f32, f32) {
        let (fr, tl) = (self.front as f32, self.tail as f32);
        let fl = self.floor as f32;
        let kick = 0.75; // where the floor starts to rise
        let u = ((kick - x) / (kick + tl)).clamp(0.0, 1.0);
        let rise = self.tail_rise as f32 * (0.35 * u * u + 0.65 * u);
        let z = fl + rise;
        // The rail falls to the tail over the last third.
        let v = ((0.32 * fr - x) / (0.32 * fr + tl)).clamp(0.0, 1.0);
        let top = fl + self.height as f32 * (1.0 - 0.44 * v * (0.4 + 0.6 * v));
        let ch = z + 0.3 * (1.0 - 0.6 * u);
        (z, ch.min(top - 0.12), top, 0.5 * self.width as f32)
    }
}

pub(crate) fn haul_body(b: &HaulBody, o: &mut Out) {
    let (fr, tl) = (b.front as f32, b.tail as f32);
    let t = 0.014;
    let n = 22;
    let xs: Vec<f32> = (0..=n)
        .map(|i| fr - (fr + tl) * i as f32 / n as f32)
        .collect();
    let fy = 0.29 * b.width as f32; // half the flat of the floor
                                    // The front wall leans: the sides' front edges follow it.
    let (z_f, top_f) = (b.at(fr).0, b.at(fr).2);
    let lean = 0.36;
    let wt = top_f + 0.16;
    let fwd = move |x: f32, z: f32| {
        if x > fr - 1e-4 {
            x + lean * (z - z_f) / (wt - z_f)
        } else {
            x
        }
    };
    let floor: Vec<(Vec3, Vec3)> = xs
        .iter()
        .map(|&x| (v3(x, -fy - 0.004, b.at(x).0), v3(x, fy + 0.004, b.at(x).0)))
        .collect();
    let up = Vec3::Z;
    strip(o, "paint", &floor, -t, |_| up);
    let liner = |rows: &[(Vec3, Vec3)], k: f32| -> Vec<(Vec3, Vec3)> {
        rows.iter()
            .map(|(p, q)| {
                let d = (*q - *p).normalize() * k;
                (*p + d, *q - d)
            })
            .collect()
    };
    strip(o, "inside", &liner(&floor, 0.012), 0.003, |_| up);
    both_sides(o, |o| {
        // Chine and side, bent from one plate.
        let chine: Vec<(Vec3, Vec3)> = xs
            .iter()
            .map(|&x| {
                let (z, c, _, w) = b.at(x);
                (v3(x, fy, z), v3(fwd(x, c), w - 0.03, c))
            })
            .collect();
        let nc = |i: usize| {
            let d = chine[i].1 - chine[i].0;
            v3(0.0, -d.z, d.y).normalize()
        };
        strip(o, "paint", &chine, -t, nc);
        strip(o, "inside", &liner(&chine, 0.006), 0.003, nc);
        let wall: Vec<(Vec3, Vec3)> = xs
            .iter()
            .map(|&x| {
                let (_, c, top, w) = b.at(x);
                (v3(fwd(x, c), w - 0.03, c - 0.004), v3(fwd(x, top), w, top))
            })
            .collect();
        strip(o, "paint", &wall, t, |_| Vec3::Y);
        strip(o, "inside", &liner(&wall, 0.012), 0.003, |_| -Vec3::Y);
        // Top rail: a tube following the edge.
        let rail: Vec<Vec3> = xs
            .iter()
            .map(|&x| {
                let (_, _, top, w) = b.at(x);
                v3(fwd(x, top + 0.03), w + 0.01, top + 0.03)
            })
            .collect();
        rod(o, "paint", &rail, 0.046, 0.0);
        // Ribs: channels up the side, tapering, round the chine.
        for i in 0..b.ribs {
            let x = fr - 0.3 - (fr - 0.35) * i as f32 / (b.ribs - 1) as f32;
            let (z, c, top, w) = b.at(x);
            // (Two lengths, welded at the chine: one bent piece would close
            // off the load space where the game wraps it for collision.)
            let post = rounded(
                &[
                    v2(w - 0.028, c),
                    v2(w + 0.004, top - 0.008),
                    v2(w + 0.075, top - 0.012),
                    v2(w + 0.075, c + 0.05),
                    v2(w - 0.02, c - 0.09),
                ],
                0.01,
            );
            across(o, "paint", &post, &[], (x - 0.045, x + 0.045));
            let foot = rounded(
                &[
                    v2(w - 0.027, c - 0.014),
                    v2(w - 0.0185, c - 0.0885),
                    v2(fy + 0.03, z - 0.105),
                    v2(fy + 0.004, z - 0.01),
                ],
                0.01,
            );
            across(o, "paint", &foot, &[], (x - 0.042, x + 0.042));
        }
    });
    // Front wall, leaning forward, ribbed, with the guard over the cab.
    let (z, _, _, w) = b.at(fr);
    let c = b.at(fr).1;
    let ol = [
        v2(-w + 0.005, wt),
        v2(-w + 0.005 + 0.03, c),
        v2(-fy, z - 0.004),
        v2(fy, z - 0.004),
        v2(w - 0.035, c),
        v2(w - 0.005, wt),
    ];
    let ang = (lean / (wt - z)).atan();
    let q = Quat::from_rotation_y(ang);
    let put = |o: &mut Out, one: Out| set(o, one, q, v3(fr, 0.0, z));
    let sl = 1.0 / ang.cos();
    let ol2: Vec<Vec2> = ol.iter().map(|p| v2(p.x, (p.y - z) * sl)).collect();
    let mut one = Out::default();
    across(&mut one, "paint", &ol2, &[], (-0.004, t));
    across(
        &mut one,
        "inside",
        &rounded(
            &ol2.iter()
                .map(|p| v2(p.x * 0.985, p.y * 0.985 + 0.008))
                .collect::<Vec<_>>(),
            0.0,
        ),
        &[],
        (-0.007, -0.0035),
    );
    for y in [-0.62 * w, -0.2 * w, 0.2 * w, 0.62 * w] {
        o_block(
            &mut one,
            "paint",
            (t - 0.003, 0.08),
            (y - 0.04, y + 0.04),
            (0.02, (wt - z) * sl - 0.02),
        );
    }
    put(o, one);
    o_block(
        o,
        "paint",
        (fr + lean - 0.03, fr + lean + 0.24),
        (-0.86 * w, 0.86 * w),
        (wt - 0.02, wt + 0.02),
    );
    for y in [-0.62 * w, 0.0, 0.62 * w] {
        side(
            o,
            "paint",
            &[
                v2(fr + lean - 0.03, wt - 0.2),
                v2(fr + lean + 0.19, wt - 0.017),
                v2(fr + lean + 0.01, wt - 0.017),
            ],
            &[],
            (y - 0.012, y + 0.012),
        );
    }
    // Under the floor: two long bearers on the frame's pads, cross bearers.
    let (ry, zf) = (b.rail_y as f32, b.floor as f32);
    let zl = -0.004; // bearers' underside: on the pads
    both_sides(o, |o| {
        side(
            o,
            "paint",
            &rounded(
                &[
                    v2(-0.1, -0.02),
                    v2(0.1, -0.09),
                    v2(0.22, zl),
                    v2(fr - 0.5, zl),
                    v2(fr - 0.12, zf - t + 0.003),
                    v2(0.72, zf - t + 0.003),
                    v2(0.1, b.at(0.1).0 - t + 0.002),
                    v2(-0.1, b.at(-0.1).0 - t + 0.002),
                ],
                0.0,
            ),
            &[circle(v2(0.0, 0.0), 0.0405, 20)],
            (ry - 0.05, ry + 0.05),
        );
        boss(o, "metal", v3(0.0, ry - 0.125, 0.0), Vec3::Y, 0.04, 0.25);
        for s in [-1.0f32, 1.0] {
            boss(
                o,
                "metal",
                v3(0.0, ry + s * 0.122, 0.0),
                Vec3::Y * s,
                0.055,
                0.012,
            );
        }
        // Hoist rod's lug under a cross bearer.
        let h = b.hoist.map(|v| v as f32);
        let r = b.hoist_radius as f32;
        o_block(
            o,
            "paint",
            (h[0] - 0.17, h[0] + 0.17),
            (ry + 0.046, h[1] + 1.36 * r + 0.012),
            (zf - 0.1, zf - t + 0.003),
        );
        cyl_lug(
            o,
            "paint",
            v3(h[0], h[1], h[2]),
            r,
            &[v2(h[0] - 0.14, zf - 0.096), v2(h[0] + 0.14, zf - 0.096)],
        );
    });
    let m = b.ribs;
    for i in 0..m {
        let x = fr - 0.3 - (fr - 0.35) * i as f32 / (m - 1) as f32;
        if x < 0.8 || (x - b.hoist[0] as f32).abs() < 0.26 {
            continue;
        }
        for (a, c) in [
            (-fy - 0.03, -ry - 0.047),
            (-ry + 0.047, ry - 0.047),
            (ry + 0.047, fy + 0.03),
        ] {
            o_block(
                o,
                "paint",
                (x - 0.045, x + 0.045),
                sorted(a, c),
                (zf - 0.105, zf - t + 0.003),
            );
        }
    }
    // Tail lip: a wear bar under the chute's end.
    let slope = (b.at(-tl).0 - b.at(-tl + 0.08).0) / 0.08;
    let under = |x: f32| b.at(-tl).0 - slope * (x + tl) - t * (1.0 + slope * slope).sqrt() + 0.002;
    let (a, c) = (-tl - 0.004, -tl + 0.076);
    side(
        o,
        "paint",
        &[
            v2(a, under(a) - 0.05),
            v2(c, under(c) - 0.05),
            v2(c, under(c)),
            v2(a, under(a)),
        ],
        &[],
        (-fy, fy),
    );
}
