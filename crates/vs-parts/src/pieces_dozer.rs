//! A crawler dozer as large ready-made pieces: the hull (rails, guards,
//! radiator guard, engine hood, platforms, tank), the push arms and the
//! semi-U blade.

use std::f32::consts::PI;

use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::generators::Out;
use crate::kit::*;
use crate::pieces_haul::o_block;

/// Reference of the pieces in this module, for Claude.
pub const DOC: &str = r#"CRAWLER DOZER (large ready-made details for a 15 to 30 t machine, defaults a 20 t one; origin of the hull on the ground in the middle between the tracks, x forward, y left, z up; ask for anchors by kind).
- dozer_hull: everything between and above the tracks but the cab: main rails, belly guard, transmission case with the final drive tubes, pivot shaft and equaliser bar to the track frames, radiator guard with its louvred door, engine hood with side doors, platforms over the tracks, fuel tank, hydraulic tank and battery box, handrails and grab hoops, four work lamps, drawbar, exhaust, push arm trunnions on the track frames, lift cylinder yokes. Put it in one part with two track_frame details (rollers, idlers and sprockets are your own spinning parts, as on an excavator). gauge (1.88, track centre to centre), length (2.9 = track_frame's length), shoe_width (0.56), beam_width (0.36) and frame_z [bottom, top] ([0.35, 0.6]) = the track frames' (ask track_frame's anchors), sprocket_z (0.55 its axle's height; the final drive housings fit sprockets up to 0.9 m), platform_z (1.3 top of the platforms: 0.15 or more above the track's top), hood_top (2.12), hood_drop (0.1 lower at the nose), hood_width (0.96), cab [front x, rear x] ([0.42,-1.12]: the hood starts at the front one, the tank ends at the rear one), tank_height (0.66), arm_x (-0.28 push arm trunnions), arm_y (1.36 the arms' centre from the middle: clear of the shoes by 20 mm + half the arm), arm_width (0.16), lift_radius (0.06 the lift cylinders' radius), exhaust (true). Roles paint, dark (guards, frames, louvres: black), cast, tread (platform plates and steps), metal, lens, exhaust, rubber. Anchors: cab_mount (platform, middle of the cab's floor: cab_shell goes here), push_pin_l/r, lift_base_l/r (barrel ends of the two lift cylinders), track_frame_l/r, drawbar, exhaust_tip.
- push_arms: the two box arms with their sockets, front eyes and tilt cylinder lugs, one part on a hinge about Y. Origin = middle between the trunnions. spacing (2.72 = 2 x arm_y), length (2.32 trunnion to blade pin), drop (0.14 the blade pins lie below the trunnions), width (0.16), depth (0.26), tilt_radius (0.055), tilt_at (0.6 of the length). Roles paint, metal, tread (climbing strips on the arms' tops), dark (hose block). Anchors: trunnion_l/r, blade_pin_l/r, tilt_base_l/r, tilt_port_l/r (hose block: run machine `hoses` from it to the tilt cylinder's ports).
- push_blade: semi-U dozer blade, its own part on a hinge about X (tilt, -6 to 6 deg) with the arms as parent. Origin = middle between the arm pins behind it. width (3.26), height (1.38 cutting edge to top), pin_height (0.32 cutting edge to the pins), reach (0.34 pins to the moldboard's hollow), wing (0.62 width of each angled wing), wing_deg (24), arm_spacing (2.72), arm_width (0.16), spill_guard (0.2 above the top, slotted; 0 = none), lift [y, z] ([0.62, 0.62] lift cylinder pins above the arm pins), lift_radius (0.06), tilt_z (0.74), tilt_radius (0.055). Roles paint, edge (bare steel: bolted cutting edges and end bits), bolt, metal, pin, keeper (black). Anchors: arm_pin_l/r, lift_l/r (rod ends of the lift cylinders), tilt_l/r (rod ends of the two tilt braces), cutting_edge.
Joining them: push_arms at the middle of push_pin_l/r, hinge y about -17 (raised) to 7 (dug in), contacts pin to the hull at both trunnions; push_blade at the middle of the arms' blade_pin_l/r, contacts pin to the arms at both; cylinders lift_l/r hull -> blade, tilt_l/r arms -> blade."#;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct DozerHull {
    pub gauge: f64,
    pub length: f64,
    pub shoe_width: f64,
    pub beam_width: f64,
    pub frame_z: [f64; 2],
    pub sprocket_z: f64,
    pub platform_z: f64,
    pub hood_top: f64,
    pub hood_drop: f64,
    pub hood_width: f64,
    pub cab: [f64; 2],
    pub tank_height: f64,
    pub arm_x: f64,
    pub arm_y: f64,
    pub arm_width: f64,
    pub lift_radius: f64,
    pub exhaust: bool,
}

impl Default for DozerHull {
    fn default() -> Self {
        Self {
            gauge: 1.88,
            length: 2.9,
            shoe_width: 0.56,
            beam_width: 0.36,
            frame_z: [0.35, 0.6],
            sprocket_z: 0.55,
            platform_z: 1.3,
            hood_top: 2.12,
            hood_drop: 0.1,
            hood_width: 0.96,
            cab: [0.42, -1.12],
            tank_height: 0.66,
            arm_x: -0.28,
            arm_y: 1.36,
            arm_width: 0.16,
            lift_radius: 0.06,
            exhaust: true,
        }
    }
}

pub const DOZER_HULL_ROLES: &[&str] = &[
    "paint", "dark", "cast", "tread", "metal", "lens", "exhaust", "rubber",
];

impl DozerHull {
    /// The radiator guard's front face.
    fn nose(&self) -> f32 {
        0.5 * self.length as f32 + 0.34
    }

    fn lift(&self) -> Vec3 {
        let r = self.lift_radius as f32;
        v3(
            self.nose() - 0.2,
            0.5 * self.hood_width as f32 + 0.05 + 2.1 * r,
            self.hood_top as f32 - self.hood_drop as f32 - 0.34,
        )
    }

    /// Where a lift cylinder's front hose screws on; the other is 0.07
    /// behind it. Both leave outward.
    fn port(&self) -> Vec3 {
        let l = self.lift();
        v3(
            self.nose() - 0.25,
            0.5 * self.hood_width as f32 + 0.053,
            l.z - 0.36,
        )
    }

    fn arm_z(&self) -> f32 {
        0.5 * (self.frame_z[0] + self.frame_z[1]) as f32
    }

    pub fn check(&self) -> Result<(), String> {
        within("gauge", self.gauge, 1.4, 2.6)?;
        within("length", self.length, 2.0, 4.0)?;
        within("shoe_width", self.shoe_width, 0.35, 1.0)?;
        within("beam_width", self.beam_width, 0.2, self.shoe_width - 0.04)?;
        within(
            "frame_z height",
            self.frame_z[1] - self.frame_z[0],
            0.12,
            0.6,
        )?;
        within("sprocket_z", self.sprocket_z, 0.35, 1.0)?;
        within(
            "platform_z",
            self.platform_z,
            self.sprocket_z + 0.45,
            self.hood_top - 0.35,
        )?;
        within("hood_top", self.hood_top, 1.5, 3.0)?;
        within("hood_drop", self.hood_drop, 0.0, 0.35)?;
        within(
            "hood_width",
            self.hood_width,
            0.7,
            self.gauge - self.shoe_width - 0.1,
        )?;
        within("cab front", self.cab[0], 0.0, self.length * 0.5 - 0.6)?;
        within(
            "cab rear",
            self.cab[1],
            -self.length * 0.5,
            self.cab[0] - 1.2,
        )?;
        within("tank_height", self.tank_height, 0.3, 1.1)?;
        within("arm_x", self.arm_x, -0.8, 0.5)?;
        within("arm_width", self.arm_width, 0.1, 0.3)?;
        within(
            "arm_y",
            self.arm_y,
            0.5 * (self.gauge + self.shoe_width + self.arm_width) + 0.015,
            2.4,
        )?;
        within("lift_radius", self.lift_radius, 0.04, 0.1)
    }

    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        let l = self.lift();
        let (ax, ay, az) = (self.arm_x as f32, self.arm_y as f32, self.arm_z());
        let g = 0.5 * self.gauge as f32;
        let xc = 0.5 * (self.cab[0] + self.cab[1]) as f32;
        let mut a = vec![
            ("cab_mount", v3(xc, 0.0, self.platform_z as f32)),
            ("push_pin_l", v3(ax, ay, az)),
            ("push_pin_r", v3(ax, -ay, az)),
            ("lift_base_l", l),
            ("lift_base_r", v3(l.x, -l.y, l.z)),
            ("lift_port_l", self.port()),
            (
                "lift_port_r",
                v3(self.port().x, -self.port().y, self.port().z),
            ),
            ("track_frame_l", v3(0.0, g, 0.0)),
            ("track_frame_r", v3(0.0, -g, 0.0)),
            (
                "drawbar",
                v3(
                    -0.5 * self.length as f32 - 0.62,
                    0.0,
                    self.sprocket_z as f32,
                ),
            ),
        ];
        if self.exhaust {
            a.push((
                "exhaust_tip",
                v3(self.cab[0] as f32 + 0.62, 0.22, self.hood_top as f32 + 0.88),
            ));
        }
        named(a)
    }
}

pub(crate) fn dozer_hull(d: &DozerHull, o: &mut Out) {
    let g = 0.5 * d.gauge as f32;
    let half = 0.5 * d.length as f32;
    let hw = 0.5 * d.hood_width as f32;
    let (x_cab, x_tank) = (d.cab[0] as f32, d.cab[1] as f32);
    let xn = d.nose();
    let zp = d.platform_z as f32;
    let top = d.hood_top as f32;
    let front_top = top - d.hood_drop as f32;
    let zs = d.sprocket_z as f32;
    let (f0, f1) = (d.frame_z[0] as f32, d.frame_z[1] as f32);
    let bi = g - 0.5 * d.beam_width as f32; // the track frames' inner side
    let ye = g + 0.5 * d.shoe_width as f32; // the platforms' outer edge
    let zb = f0 + 0.1; // underside of the hull
    let top_at = |x: f32| top + (front_top - top) * ((x - x_cab) / (xn - x_cab)).clamp(0.0, 1.0);

    // ---- under the hood: rails, case, guards
    let rail_y = hw - 0.16;
    both_sides(o, |o| {
        // (Arched over the equaliser bar.)
        let (r0, r1, xe) = (zb + 0.03, zb + 0.44, 0.78);
        side(
            o,
            "dark",
            &rounded(
                &[
                    v2(-half + 0.1, r0),
                    v2(xe - 0.12, r0),
                    v2(xe - 0.1, zb + 0.32),
                    v2(xe + 0.1, zb + 0.32),
                    v2(xe + 0.12, r0),
                    v2(xn - 0.6, r0),
                    v2(xn - 0.12, zb + 0.28),
                    v2(xn - 0.12, r1),
                    v2(-half + 0.1, r1),
                ],
                0.02,
            ),
            &[],
            (rail_y - 0.06, rail_y + 0.06),
        );
        // Track top is hidden from here: engine side sheets down to the rails.
        side(
            o,
            "dark",
            &rect(x_cab - 0.3, xn - 0.1, zb + 0.34, zp + 0.05, 0.01),
            &[],
            (hw - 0.05, hw - 0.03),
        );
        // A bolted cover on the sheet, seamed above and below.
        let (c0, c1) = (x_cab + 0.5, xn - 0.36);
        let (z0, z1) = (zb + 0.42, zp - 0.13);
        side(
            o,
            "dark",
            &rect(c0, c1, z0, z1, 0.03),
            &[],
            (hw - 0.031, hw - 0.021),
        );
        for i in 0..4 {
            let x = c0 + 0.035 + (c1 - c0 - 0.07) * i as f32 / 3.0;
            for z in [z0 + 0.03, z1 - 0.03] {
                bolt(o, "metal", v3(x, hw - 0.021, z), Vec3::Y, 0.017);
            }
        }
        // Push arm trunnion: a cast bracket on the track frame, its ball
        // standing out between the upper and lower track.
        let (ax, az) = (d.arm_x as f32, d.arm_z());
        let y0 = g + 0.5 * d.beam_width as f32;
        let ya = d.arm_y as f32;
        let r = 0.085;
        // (Its pad stands on two feet, clear of the beam's weld.)
        let (p0, p1) = (f0 + 0.012, f1 - 0.036);
        across(
            o,
            "cast",
            &[
                v2(y0 - 0.003, p0),
                v2(y0 + 0.028, p0),
                v2(y0 + 0.028, p1),
                v2(y0 - 0.003, p1),
                v2(y0 - 0.003, az + 0.03),
                v2(y0 + 0.012, az + 0.03),
                v2(y0 + 0.012, az - 0.03),
                v2(y0 - 0.003, az - 0.03),
            ],
            &[],
            (ax - 0.2, ax + 0.2),
        );
        for x in [-0.155f32, 0.155] {
            for z in [-0.3f32, 0.3] {
                bolt(
                    o,
                    "metal",
                    v3(ax + x, y0 + 0.028, az + z * (f1 - f0)),
                    Vec3::Y,
                    0.024,
                );
            }
        }
        turned(
            o,
            "cast",
            v3(ax, y0 + 0.02, az),
            Vec3::Y,
            &[
                (0.0, 0.0),
                (0.5 * (f1 - f0) - 0.014, 0.0),
                (1.05 * r, 0.05),
                (0.72 * r, ya - y0 - 0.02 - 1.0 * r),
                (0.72 * r, ya - y0 - 0.02 - 0.62 * r),
                (0.9 * r, ya - y0 - 0.02 - 0.42 * r),
                (r, ya - y0 - 0.02),
                (0.9 * r, ya - y0 - 0.02 + 0.42 * r),
                (0.55 * r, ya - y0 - 0.02 + 0.8 * r),
                (0.0, ya - y0 - 0.02 + 0.85 * r),
            ],
        );
        // Final drive tube from the case to the track frame's housing.
        let xs = -half;
        turned(
            o,
            "cast",
            v3(xs, 0.38, zs),
            Vec3::Y,
            &[
                (0.0, 0.0),
                (0.25, 0.0),
                (0.25, 0.05),
                (0.2, 0.1),
                (0.19, bi - 0.38 - 0.02),
                (0.23, bi - 0.38 - 0.012),
                (0.23, bi - 0.38 + 0.02),
                (0.0, bi - 0.38 + 0.02),
            ],
        );
        bolt_circle(o, "metal", v3(xs, 0.43, zs), Vec3::Y, 0.225, 12, 0.018);
    });
    // Belly guard, bent up at both ends; access cover with its bolts.
    let t = 0.016;
    let belly = [
        v2(-half - 0.2, zb + 0.16),
        v2(-half + 0.12, zb),
        v2(xn - 0.62, zb),
        v2(xn - 0.1, zb + 0.26),
    ];
    side(
        o,
        "dark",
        &band(&belly, t),
        &[],
        (-rail_y - 0.07, rail_y + 0.07),
    );
    // Transmission and bevel gear case.
    moulded(
        o,
        "cast",
        &[
            st(-half - 0.34, 0.0, zs + 0.06, 0.72, 0.62, 0.06),
            st(-half - 0.2, 0.0, zs + 0.09, 0.8, 0.74, 0.07),
            st(-half + 0.42, 0.0, zs + 0.12, 0.8, 0.8, 0.07),
            st(-half + 0.52, 0.0, zs + 0.12, 0.7, 0.7, 0.07),
        ],
        0.03,
    );
    bolt_circle(
        o,
        "metal",
        v3(-half - 0.34, 0.0, zs + 0.2),
        -Vec3::X,
        0.165,
        10,
        0.018,
    );
    turned(
        o,
        "cast",
        v3(-half - 0.338, 0.0, zs + 0.2),
        -Vec3::X,
        &[
            (0.0, 0.0),
            (0.135, 0.0),
            (0.127, 0.02),
            (0.07, 0.04),
            (0.0, 0.045),
        ],
    );
    // Drawbar jaw with its pin.
    let xd = -half - 0.62;
    for z in [zs - 0.21, zs - 0.05] {
        o_block(
            o,
            "cast",
            (xd - 0.09, -half - 0.33),
            (-0.12, 0.12),
            (z, z + 0.05),
        );
    }
    boss(o, "metal", v3(xd, 0.0, zs - 0.24), Vec3::Z, 0.03, 0.29);
    rod(
        o,
        "metal",
        &[
            v3(xd - 0.028, 0.0, zs + 0.044),
            v3(xd - 0.028, 0.0, zs + 0.09),
            v3(xd + 0.028, 0.0, zs + 0.09),
            v3(xd + 0.028, 0.0, zs + 0.044),
        ],
        0.007,
        0.02,
    );
    // Pivot shaft through the rails; equaliser bar on the frames' tops.
    let fm = 0.5 * (f0 + f1);
    both_sides(o, |o| {
        turned(
            o,
            "cast",
            v3(-0.62, rail_y - 0.02, fm + 0.06),
            Vec3::Y,
            &[
                (0.0, 0.0),
                (0.13, 0.0),
                (0.13, 0.12),
                (0.085, 0.14),
                (0.085, bi - rail_y - 0.03),
                (0.12, bi - rail_y - 0.02),
                (0.12, bi - rail_y + 0.022),
                (0.0, bi - rail_y + 0.022),
            ],
        );
    });
    let xe = 0.78;
    let bar = [
        v2(-bi - 0.12, f1 + 0.02),
        v2(-0.3, zb + 0.06),
        v2(0.3, zb + 0.06),
        v2(bi + 0.12, f1 + 0.02),
        v2(bi + 0.12, f1 + 0.1),
        v2(0.16, zb + 0.29),
        v2(-0.16, zb + 0.29),
        v2(-bi - 0.12, f1 + 0.1),
    ];
    across(o, "cast", &rounded(&bar, 0.03), &[], (xe - 0.07, xe + 0.07));
    boss(
        o,
        "metal",
        v3(xe - 0.13, 0.0, zb + 0.175),
        Vec3::X,
        0.05,
        0.26,
    );
    o_block(
        o,
        "dark",
        (xe + 0.072, xe + 0.11),
        (-rail_y, rail_y),
        (zb + 0.05, zb + 0.32),
    );
    both_sides(o, |o| {
        o_block(
            o,
            "rubber",
            (xe - 0.09, xe + 0.09),
            (bi + 0.01, bi + 0.13),
            (f1 - 0.002, f1 + 0.04),
        );
    });

    // ---- engine hood and radiator guard
    let xh1 = xn - 0.42;
    let zh0 = zp - 0.06;
    let hood_st = |x: f32| {
        let z = top_at(x);
        st(x, 0.0, 0.5 * (z + zh0), 2.0 * hw, z - zh0, 0.085)
    };
    moulded(o, "paint", &[hood_st(x_cab), hood_st(xh1 + 0.02)], 0.004);
    // A rubber seal between hood and cab.
    let seal = |x: f32| {
        let s = hood_st(x);
        st(x, 0.0, s.z + 0.003, s.w + 0.014, s.h + 0.008, s.r + 0.006)
    };
    moulded(
        o,
        "rubber",
        &[seal(x_cab - 0.012), seal(x_cab + 0.018)],
        0.006,
    );
    // Raised spine over the engine with the pre-cleaner and filler doors.
    both_sides(o, |o| {
        // Two doors a side, the rear one louvred at the top.
        let l = xh1 - x_cab;
        let w = 0.5 * (l - 0.13);
        for (k, xc) in [x_cab + 0.045 + 0.5 * w, xh1 - 0.045 - 0.5 * w]
            .iter()
            .enumerate()
        {
            let z1 = top_at(xc + 0.5 * w) - 0.115;
            let z0 = zh0 + 0.035;
            let c = v3(*xc, hw, 0.5 * (z0 + z1));
            door(
                o,
                ("paint", "dark", "metal"),
                c,
                Vec3::Y,
                (w, z1 - z0),
                if k == 0 { 1.0 } else { -1.0 },
            );
            vent(
                o,
                ("dark", "dark"),
                v3(*xc, hw + 0.0115, z1 - 0.2 * (z1 - z0) - 0.07),
                Vec3::Y,
                (0.58 * w, 0.4 * (z1 - z0)),
                7,
            );
        }
        // Handrail along the hood's shoulder.
        let (a, b) = (x_cab + 0.1, xh1 - 0.08);
        let y = hw - 0.13;
        let off = 0.075;
        rail(
            o,
            "dark",
            &[v3(a, y, top_at(a) + off), v3(b, y, top_at(b) + off)],
            -Vec3::Z,
            off,
            0.014,
        );
        boss(
            o,
            "dark",
            v3(0.5 * (a + b), y, top_at(0.5 * (a + b)) - 0.002),
            Vec3::Z,
            0.011,
            off - 0.004,
        );
    });
    // Radiator guard: two cast cheeks, cap and sill round a recessed door.
    let zn0 = zb + 0.2;
    let zn1 = front_top + 0.025;
    let gw = hw + 0.035;
    both_sides(o, |o| {
        let ol = rounded(
            &[
                v2(xh1 - 0.03, zn0),
                v2(xn - 0.06, zn0),
                v2(xn, zn0 + 0.1),
                v2(xn - 0.035, zn1 - 0.06),
                v2(xn - 0.09, zn1),
                v2(xh1 - 0.03, zn1),
            ],
            0.03,
        );
        side(o, "paint", &ol, &[], (gw - 0.085, gw));
        // Lifting eye and door hinges.
        for z in [zn0 + 0.3, 0.5 * (zn0 + zn1), zn1 - 0.3] {
            boss(
                o,
                "metal",
                v3(xn - 0.038, gw - 0.096, z - 0.07),
                Vec3::Z,
                0.02,
                0.14,
            );
        }
    });
    o_block(
        o,
        "paint",
        (xh1 - 0.028, xn - 0.045),
        (-gw + 0.08, gw - 0.08),
        (zn1 - 0.17, zn1 - 0.004),
    );
    o_block(
        o,
        "paint",
        (xh1 - 0.028, xn - 0.02),
        (-gw + 0.08, gw - 0.08),
        (zn0 + 0.004, zn0 + 0.2),
    );
    let (z0, z1) = (zn0 + 0.19, zn1 - 0.16);
    o_block(
        o,
        "dark",
        (xh1 - 0.02, xn - 0.085),
        (-gw + 0.08, gw - 0.08),
        (z0, z1),
    );
    vent(
        o,
        ("dark", "dark"),
        v3(xn - 0.085, 0.0, 0.5 * (z0 + z1)),
        Vec3::X,
        (2.0 * gw - 0.3, z1 - z0 - 0.09),
        15,
    );
    // The door: a heavy frame on those hinges, latched in the middle.
    across(
        o,
        "paint",
        &rect(-gw + 0.09, gw - 0.09, z0 + 0.004, z1 - 0.004, 0.02),
        &[rect(-gw + 0.15, gw - 0.15, z0 + 0.06, z1 - 0.06, 0.03)],
        (xn - 0.078, xn - 0.05),
    );
    // Three upright bars keep rock off the slats.
    for y in [-0.24f32, 0.0, 0.24] {
        o_block(
            o,
            "paint",
            (xn - 0.076, xn - 0.044),
            (y - 0.016, y + 0.016),
            (z0 + 0.03, z1 - 0.03),
        );
    }
    // Front pull hook under the guard.
    let hook = lug(&[
        (v2(xn - 0.02, zn0 + 0.08), 0.055),
        (v2(xn - 0.14, zn0 + 0.03), 0.0),
        (v2(xn - 0.14, zn0 + 0.14), 0.0),
    ]);
    for s in [-0.06f32, 0.06] {
        side(o, "cast", &hook, &[], (s - 0.014, s + 0.014));
    }
    boss(
        o,
        "metal",
        v3(xn - 0.02, -0.095, zn0 + 0.08),
        Vec3::Y,
        0.021,
        0.19,
    );
    // Head lamps on brackets at the cap's corners.
    both_sides(o, |o| {
        let p = v3(xn - 0.13, gw - 0.17, zn1 + 0.085);
        crate::pieces_loader::box_lamp(o, v3(p.x, p.y, zn1 - 0.003), 1.0);
    });
    // Lift cylinder yokes: an arm off the radiator guard, two cheeks with
    // capped bearings round the barrel's side pins. The barrel's upper end
    // swings back over the arm.
    let lift = d.lift();
    let lr = d.lift_radius as f32;
    both_sides(o, |o| {
        let (y0, y1) = (lift.y - 1.86 * lr, lift.y + 1.86 * lr);
        side(
            o,
            "paint",
            &rounded(
                &[
                    v2(lift.x - 0.2, lift.z - 0.24),
                    v2(lift.x - 0.09, lift.z - 0.24),
                    v2(lift.x - 0.09, lift.z - 0.12),
                    v2(lift.x - 0.2, lift.z - 0.08),
                ],
                0.012,
            ),
            &[],
            (gw - 0.004, y1),
        );
        for (a, b, s) in [(y0, y0 + 0.46 * lr, -1.0f32), (y1 - 0.46 * lr, y1, 1.0)] {
            side(
                o,
                "paint",
                &lug(&[
                    (v2(lift.x, lift.z), 0.95 * lr),
                    (v2(lift.x - 0.185, lift.z - 0.225), 0.0),
                    (v2(lift.x - 0.1, lift.z - 0.225), 0.0),
                    (v2(lift.x - 0.185, lift.z - 0.09), 0.0),
                ]),
                &[],
                (a, b),
            );
            if s > 0.0 {
                turned(
                    o,
                    "paint",
                    v3(lift.x, b - 0.003, lift.z),
                    Vec3::Y,
                    &[
                        (0.0, 0.0),
                        (0.8 * lr, 0.0),
                        (0.72 * lr, 0.24 * lr),
                        (0.0, 0.26 * lr),
                    ],
                );
            }
        }
        // Its pad on the guard's cheek, four bolts; the hose block below.
        side(
            o,
            "paint",
            &rect(xn - 0.43, xn - 0.2, lift.z - 0.29, lift.z - 0.02, 0.02),
            &[],
            (gw - 0.003, gw + 0.016),
        );
        for x in [xn - 0.258, xn - 0.225] {
            for z in [lift.z - 0.265, lift.z - 0.215] {
                bolt(o, "metal", v3(x, gw + 0.016, z), Vec3::Y, 0.02);
            }
        }
        weld(
            o,
            "paint",
            &[
                v3(xn - 0.41, gw + 0.016, lift.z - 0.243),
                v3(xn - 0.285, gw + 0.016, lift.z - 0.243),
            ],
            0.012,
        );
        let p = d.port();
        o_block(
            o,
            "metal",
            (p.x - 0.1, p.x + 0.03),
            (gw - 0.003, p.y),
            (p.z - 0.025, p.z + 0.025),
        );
        for z in [lift.z - 0.2, lift.z - 0.13] {
            bolt(o, "metal", v3(lift.x - 0.2, y1 - 0.05, z), -Vec3::X, 0.018);
        }
    });
    // Exhaust with its bore open, pre-cleaner bowl beside it.
    if d.exhaust {
        let (x, y) = (x_cab + 0.62, 0.22);
        let z = top_at(x);
        collar(
            o,
            "dark",
            v3(x, y, z - 0.004),
            Vec3::Z,
            (0.045, 0.11),
            0.022,
        );
        turned(
            o,
            "exhaust",
            v3(x, y, z + 0.016),
            Vec3::Z,
            &[
                (0.04, 0.0),
                (0.062, 0.0),
                (0.062, 0.05),
                (0.092, 0.075),
                (0.092, 0.4),
                (0.062, 0.43),
                (0.052, 0.44),
                (0.052, 0.45),
                (0.04, 0.45),
            ],
        );
        pipe(
            o,
            "exhaust",
            &[
                v3(x, y, z + 0.45),
                v3(x, y, z + 0.72),
                v3(x - 0.13, y, z + 0.88),
            ],
            0.05,
            0.0455,
            0.12,
        );
        let (x, y) = (x_cab + 0.45, -0.2);
        let z = top_at(x);
        turned(
            o,
            "dark",
            v3(x, y, z - 0.004),
            Vec3::Z,
            &[
                (0.0, 0.0),
                (0.075, 0.0),
                (0.075, 0.13),
                (0.12, 0.15),
                (0.135, 0.18),
                (0.135, 0.29),
                (0.12, 0.325),
                (0.05, 0.345),
                (0.0, 0.348),
            ],
        );
        collar(
            o,
            "metal",
            v3(x, y, z + 0.09),
            Vec3::Z,
            (0.0745, 0.0795),
            0.018,
        );
    }

    // ---- platform, tank, side boxes
    let xr = -half - 0.36;
    // Floor plate over the case, side platforms over the tracks.
    flat(
        o,
        "dark",
        &rect(xr + 0.02, x_cab + 0.03, -hw - 0.02, hw + 0.02, 0.01),
        &[],
        (zp - 0.16, zp - 0.003),
    );
    both_sides(o, |o| {
        o_block(
            o,
            "dark",
            (-half + 0.12, x_cab - 0.02),
            (hw - 0.17, hw - 0.02),
            (zs + 0.4, zp - 0.15),
        );
        let ol = rounded(
            &[
                v2(xr, hw - 0.02),
                v2(x_cab + 0.52, hw - 0.02),
                v2(x_cab + 0.52, ye - 0.1),
                v2(x_cab + 0.42, ye),
                v2(xr, ye),
            ],
            0.03,
        );
        flat(o, "tread", &ol, &[], (zp - 0.006, zp));
        // Its folded edge and the ribs that carry it.
        side(
            o,
            "paint",
            &rect(xr + 0.01, x_cab + 0.4, zp - 0.075, zp - 0.005, 0.01),
            &[],
            (ye - 0.012, ye + 0.002),
        );
        for x in [xr + 0.04, -0.62, x_cab + 0.36] {
            let ol = [
                v2(hw - 0.03, zp - 0.15),
                v2(ye - 0.011, zp - 0.055),
                v2(ye - 0.011, zp - 0.005),
                v2(hw - 0.03, zp - 0.005),
            ];
            across(o, "dark", &ol, &[], (x - 0.006, x + 0.006));
        }
        // Rail across the platform's rear corner, clear of the box's door.
        let zr = 0.56;
        let x = xr + 0.055;
        rail(
            o,
            "dark",
            &[v3(x, hw + 0.17, zp + zr), v3(x, ye - 0.05, zp + zr)],
            -Vec3::Z,
            zr,
            0.017,
        );
    });
    // Fuel tank across the back with straps, cap, sight glass and lamps.
    let zt = zp + d.tank_height as f32;
    let xt = x_tank - 0.03;
    let tw = 2.0 * (hw + 0.1);
    let tank = |x: f32, h: f32| st(x, 0.0, zp + 0.5 * h, tw, h, 0.045);
    let ht = d.tank_height as f32;
    moulded(
        o,
        "paint",
        &[tank(xr + 0.02, 0.86 * ht), tank(xr + 0.2, ht), tank(xt, ht)],
        0.03,
    );
    turned(
        o,
        "metal",
        v3(xr + 0.3, 0.28, zt - 0.003),
        Vec3::Z,
        &[
            (0.0, 0.0),
            (0.06, 0.0),
            (0.06, 0.03),
            (0.075, 0.032),
            (0.075, 0.06),
            (0.066, 0.068),
            (0.0, 0.07),
        ],
    );
    // The tank's own outline over the back; a bolted sump cover, a sight tube.
    let mut path = vec![v2(xr + 0.0205, zp + 0.01)];
    let bend = v2(xr + 0.05, zp + 0.86 * ht - 0.03);
    for a in [180.0f32, 158.0, 136.0, 118.0] {
        path.push(bend + Vec2::from_angle(a.to_radians()) * 0.0295);
    }
    path.push(v2(xr + 0.2, zp + ht + 0.0005));
    path.push(v2(xt - 0.005, zp + ht + 0.0005));
    // Welded seams where the end caps meet the wrapper, and bolted feet.
    for y in [-(0.5 * tw - 0.085), 0.5 * tw - 0.085] {
        side(o, "paint", &band(&path, 0.005), &[], (y - 0.006, y + 0.006));
        side(
            o,
            "paint",
            &rect(xr - 0.03, xr + 0.026, zp - 0.002, zp + 0.085, 0.008),
            &[],
            (y - 0.05, y + 0.05),
        );
        for s in [-0.03f32, 0.03] {
            bolt(o, "metal", v3(xr - 0.03, y + s, zp + 0.045), -Vec3::X, 0.02);
        }
    }
    boss(
        o,
        "paint",
        v3(xr + 0.024, 0.0, zp + 0.4 * ht),
        -Vec3::X,
        0.12,
        0.018,
    );
    bolt_circle(
        o,
        "metal",
        v3(xr + 0.006, 0.0, zp + 0.4 * ht),
        -Vec3::X,
        0.097,
        10,
        0.014,
    );
    boss(
        o,
        "lens",
        v3(xr + 0.008, 0.21, zp + 0.2 * ht),
        Vec3::Z,
        0.011,
        0.46 * ht,
    );
    for z in [0.2f32, 0.64] {
        o_block(
            o,
            "metal",
            (xr - 0.008, xr + 0.026),
            (0.192, 0.228),
            (zp + z * ht - 0.008, zp + (z + 0.05) * ht - 0.012),
        );
    }
    both_sides(o, |o| {
        crate::pieces_loader::box_lamp(o, v3(xr + 0.3, 0.47, zt - 0.004), -1.0);
        // Hydraulic tank / battery box on the platform beside the tank.
        let (y0, y1) = (0.5 * tw + 0.035, ye - 0.12);
        let c = v3(0.5 * (xr + 0.12 + xt - 0.02), 0.5 * (y0 + y1), zp + 0.215);
        let size = v3(xt - 0.14 - xr, y1 - y0, 0.434);
        o.add(
            "paint",
            crate::generators::at(
                crate::smooth::rounded(size.to_array(), crate::smooth::Soft::round(0.014)),
                c,
            ),
        );
        door(
            o,
            ("paint", "dark", "metal"),
            v3(c.x, y1, c.z),
            Vec3::Y,
            (size.x - 0.1, 0.32),
            1.0,
        );
    });
    // Filler and breather on the hydraulic side only.
    let (x, y) = (xr + 0.42, 0.5 * (0.5 * tw + 0.035 + ye - 0.12));
    turned(
        o,
        "dark",
        v3(x, y, zp + 0.429),
        Vec3::Z,
        &[
            (0.0, 0.0),
            (0.045, 0.0),
            (0.045, 0.02),
            (0.055, 0.024),
            (0.055, 0.05),
            (0.0, 0.056),
        ],
    );
    // A grab hoop at the platform's front corner: the push arm's tread is the
    // step below it.
    both_sides(o, |o| {
        let x = x_cab + 0.13;
        rail(
            o,
            "dark",
            &[
                v3(x, ye - 0.04, zp),
                v3(x, ye - 0.04, zp + 0.42),
                v3(x + 0.17, ye - 0.04, zp + 0.42),
                v3(x + 0.17, ye - 0.04, zp),
            ],
            -Vec3::Z,
            0.0,
            0.015,
        );
    });
    // Hydraulic lines along the hull's side to each lift cylinder's block.
    both_sides(o, |o| {
        let p = d.port();
        for k in 0..2 {
            let y = gw + 0.012;
            let x = p.x - 0.07 * k as f32;
            let z = zp - 0.09 - 0.036 * (1 - k) as f32;
            rod(
                o,
                "metal",
                &[v3(x, y, p.z - 0.02), v3(x, y, z), v3(x_cab + 0.3655, y, z)],
                0.0095,
                0.04,
            );
            // Through the platform's rib in a bulkhead union, then in under
            // the cab.
            for s in [-1.0f32, 1.0] {
                boss(
                    o,
                    "metal",
                    v3(x_cab + 0.36 + 0.0055 * s, y, z),
                    Vec3::X * s,
                    0.0165,
                    0.016,
                );
            }
            rod(
                o,
                "metal",
                &[
                    v3(x_cab + 0.3545, y, z),
                    v3(x_cab - 0.05, y, z),
                    v3(x_cab - 0.05, hw + 0.01, z),
                ],
                0.0095,
                0.03,
            );
        }
        for x in [x_cab + 0.56, xn - 0.52] {
            o_block(
                o,
                "dark",
                (x - 0.018, x + 0.018),
                (hw - 0.033, gw + 0.026),
                (zp - 0.145, zp - 0.072),
            );
        }
    });
}

// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct PushArms {
    pub spacing: f64,
    pub length: f64,
    pub drop: f64,
    pub width: f64,
    pub depth: f64,
    pub tilt_radius: f64,
    pub tilt_at: f64,
}

impl Default for PushArms {
    fn default() -> Self {
        Self {
            spacing: 2.72,
            length: 2.32,
            drop: 0.14,
            width: 0.16,
            depth: 0.26,
            tilt_radius: 0.055,
            tilt_at: 0.6,
        }
    }
}

pub const PUSH_ARMS_ROLES: &[&str] = &["paint", "metal", "tread", "dark"];

impl PushArms {
    pub fn check(&self) -> Result<(), String> {
        within("spacing", self.spacing, 1.8, 4.5)?;
        within("length", self.length, 1.2, 3.5)?;
        within("drop", self.drop, -0.2, 0.6)?;
        within("width", self.width, 0.1, 0.3)?;
        within("depth", self.depth, 0.14, 0.5)?;
        within("tilt_radius", self.tilt_radius, 0.03, 0.09)?;
        within("tilt_at", self.tilt_at, 0.3, 0.7)
    }

    fn tilt(&self) -> Vec3 {
        let x = (self.tilt_at * self.length) as f32;
        let z = -(self.drop * self.tilt_at) as f32;
        v3(
            x,
            0.5 * self.spacing as f32,
            z + 0.5 * self.depth as f32 + 1.5 * self.tilt_radius as f32,
        )
    }

    /// The left arm's front hose port for its tilt cylinder, on the arm's
    /// top behind it (the other is 0.07 behind). Both leave upward.
    fn port(&self) -> Vec3 {
        let x = self.tilt().x - 0.28;
        let u = x / self.length as f32;
        v3(
            x,
            0.5 * self.spacing as f32,
            -self.drop as f32 * u + 0.5 * self.depth as f32 + 0.05,
        )
    }

    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        let y = 0.5 * self.spacing as f32;
        let (l, z) = (self.length as f32, -self.drop as f32);
        let t = self.tilt();
        named(vec![
            ("trunnion_l", v3(0.0, y, 0.0)),
            ("trunnion_r", v3(0.0, -y, 0.0)),
            ("blade_pin_l", v3(l, y, z)),
            ("blade_pin_r", v3(l, -y, z)),
            ("tilt_base_l", t),
            ("tilt_base_r", v3(t.x, -t.y, t.z)),
            ("tilt_port_l", self.port()),
            (
                "tilt_port_r",
                v3(self.port().x, -self.port().y, self.port().z),
            ),
        ])
    }
}

pub(crate) fn push_arms(a: &PushArms, o: &mut Out) {
    let y = 0.5 * a.spacing as f32;
    let (w, h) = (0.5 * a.width as f32, 0.5 * a.depth as f32);
    let (l, zb) = (a.length as f32, -a.drop as f32);
    let tl = a.tilt();
    let tr = a.tilt_radius as f32;
    both_sides(o, |o| {
        // Box arm: deepest a third along, tapering to the front eye.
        let mid = |t: f32| zb * t;
        let ol = rounded(
            &[
                v2(0.1, -0.62 * h),
                v2(0.34 * l, mid(0.34) - h),
                v2(0.78 * l, mid(0.78) - 0.9 * h),
                v2(l - 0.1, zb - 0.5 * h),
                v2(l - 0.1, zb + 0.5 * h),
                v2(0.78 * l, mid(0.78) + 0.9 * h),
                v2(0.34 * l, mid(0.34) + h),
                v2(0.1, 0.62 * h),
            ],
            0.03,
        );
        side(o, "paint", &ol, &[], (y - w, y + w));
        // Flange plates top and bottom, a little wider than the box.
        for s in [-1.0f32, 1.0] {
            let p = [
                v2(0.2 * l, mid(0.2) + s * 0.84 * h),
                v2(0.34 * l, mid(0.34) + s * 0.995 * h),
                v2(0.78 * l, mid(0.78) + s * 0.895 * h),
                v2(0.9 * l, mid(0.9) + s * 0.68 * h),
            ];
            let mut q = p.to_vec();
            if s < 0.0 {
                q.reverse();
            }
            side(
                o,
                "paint",
                &band(&q, 0.016),
                &[],
                (y - w - 0.012, y + w + 0.012),
            );
        }
        // Tread strips on the arm's top: the way up to the cab.
        let top = |u: f32| mid(u) + (0.995 - 0.1 * (u - 0.34) / 0.44) * h + 0.0085;
        let (u0, u1) = (0.345f32, a.port().x / l - 0.055);
        let (z0, z1) = (top(u0) - 0.002, top(u1) - 0.002);
        side(
            o,
            "tread",
            &[
                v2(u0 * l, z0),
                v2(u1 * l, z1),
                v2(u1 * l, z1 + 0.008),
                v2(u0 * l, z0 + 0.008),
            ],
            &[],
            (y - w + 0.004, y + w - 0.004),
        );
        for u in [u0 + 0.012, u1 - 0.012] {
            for s in [-1.0f32, 1.0] {
                bolt(
                    o,
                    "metal",
                    v3(u * l, y + s * (w - 0.025), top(u) + 0.0055),
                    Vec3::Z,
                    0.014,
                );
            }
        }
        // Block for the tilt cylinder's hoses, fed by lines on the arm.
        let p = a.port();
        let yi = y - w;
        o_block(
            o,
            "metal",
            (p.x - 0.1, p.x + 0.03),
            (p.y - 0.025, p.y + 0.025),
            (p.z - 0.05, p.z),
        );
        for k in 0..2 {
            let u = |x: f32| mid(x / l) + 0.02 - 0.034 * k as f32;
            let (xa, xb) = (0.3, p.x - 0.09);
            rod(
                o,
                "metal",
                &[
                    v3(xa, yi + 0.004, u(xa)),
                    v3(xa, yi - 0.016, u(xa)),
                    v3(xb, yi - 0.016, u(xb)),
                    v3(xb, yi + 0.004, u(xb)),
                ],
                0.0085,
                0.02,
            );
        }
        for x in [0.45, 0.5 * (0.45 + p.x), p.x - 0.2] {
            let z = mid(x / l) + 0.003;
            o_block(
                o,
                "dark",
                (x - 0.018, x + 0.018),
                (yi - 0.028, yi + 0.003),
                (z - 0.036, z + 0.036),
            );
        }
        // Trunnion socket: a split cap, four bolts.
        let r = 0.118;
        o_block(
            o,
            "paint",
            (0.075, 0.15),
            (y - w - 0.004, y + w + 0.004),
            (-r, r),
        );
        collar(
            o,
            "paint",
            v3(0.0, y - 0.075, 0.0),
            Vec3::Y,
            (0.0858, r),
            0.15,
        );
        // Its outer cover keeps soil off the ball.
        boss(o, "paint", v3(0.0, y + 0.0738, 0.0), Vec3::Y, 0.104, 0.014);
        bolt_circle(
            o,
            "metal",
            v3(0.0, y + 0.0878, 0.0),
            Vec3::Y,
            0.082,
            6,
            0.016,
        );
        for z in [-r - 0.02, r + 0.02] {
            for yy in [-0.045f32, 0.045] {
                rod(
                    o,
                    "metal",
                    &[v3(-0.06, y + yy, z), v3(0.12, y + yy, z)],
                    0.011,
                    0.0,
                );
                bolt(o, "metal", v3(-0.052, y + yy, z), -Vec3::X, 0.021);
            }
            let (a, b) = (0.7 * z, 1.36 * z);
            o_block(o, "paint", (-0.055, -0.01), (y - 0.072, y + 0.072), (a, b));
            o_block(o, "paint", (0.01, 0.1), (y - 0.072, y + 0.072), (a, b));
        }
        // Front eye between the blade's ears.
        side(
            o,
            "paint",
            &lug(&[
                (v2(l, zb), 0.1),
                (v2(l - 0.13, zb - 0.48 * h), 0.0),
                (v2(l - 0.13, zb + 0.48 * h), 0.0),
            ]),
            &[],
            (y - 0.052, y + 0.052),
        );
        // Tilt brace ears on the top flange.
        let zt = |x: f32| mid(x / l) + 0.9 * h;
        cyl_lug(
            o,
            "paint",
            tl,
            tr,
            &[
                v2(tl.x - 0.13, zt(tl.x - 0.13)),
                v2(tl.x + 0.07, zt(tl.x + 0.07)),
            ],
        );
        weld(
            o,
            "paint",
            &[
                v3(0.16, y + w + 0.001, 0.62 * h),
                v3(0.16, y + w + 0.001, -0.62 * h),
            ],
            0.012,
        );
    });
}

// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct PushBlade {
    pub width: f64,
    pub height: f64,
    pub pin_height: f64,
    pub reach: f64,
    pub wing: f64,
    pub wing_deg: f64,
    pub arm_spacing: f64,
    pub arm_width: f64,
    pub spill_guard: f64,
    pub lift: [f64; 2],
    pub lift_radius: f64,
    pub tilt_z: f64,
    pub tilt_radius: f64,
}

impl Default for PushBlade {
    fn default() -> Self {
        Self {
            width: 3.26,
            height: 1.38,
            pin_height: 0.32,
            reach: 0.34,
            wing: 0.62,
            wing_deg: 24.0,
            arm_spacing: 2.72,
            arm_width: 0.16,
            spill_guard: 0.2,
            lift: [0.62, 0.62],
            lift_radius: 0.06,
            tilt_z: 0.74,
            tilt_radius: 0.055,
        }
    }
}

pub const PUSH_BLADE_ROLES: &[&str] = &["paint", "edge", "bolt", "metal", "pin", "keeper"];

impl PushBlade {
    pub fn check(&self) -> Result<(), String> {
        within("width", self.width, 1.8, 5.5)?;
        within("height", self.height, 0.7, 2.2)?;
        within("pin_height", self.pin_height, 0.18, 0.5 * self.height)?;
        within("reach", self.reach, 0.22, 0.8)?;
        within("wing", self.wing, 0.0, 0.35 * self.width)?;
        within("wing_deg", self.wing_deg, 0.0, 40.0)?;
        within(
            "arm_spacing",
            self.arm_spacing,
            1.2,
            self.width - self.arm_width - 0.14,
        )?;
        within("arm_width", self.arm_width, 0.1, 0.3)?;
        within("spill_guard", self.spill_guard, 0.0, 0.5)?;
        within("lift y", self.lift[0], 0.2, 0.5 * self.arm_spacing - 0.3)?;
        let top = self.height - self.pin_height;
        within("lift z", self.lift[1], 0.25, top - 0.1)?;
        within("lift_radius", self.lift_radius, 0.04, 0.1)?;
        within("tilt_z", self.tilt_z, 0.3, top - 0.1)?;
        within("tilt_radius", self.tilt_radius, 0.03, 0.09)
    }

    /// The moldboard's front face at height `z` over the cutting edge, and
    /// how far the wing brings it forward at `y`.
    fn face(&self, z: f32) -> f32 {
        let h = self.height as f32;
        let u = z / h;
        let c = if u < 0.5 { 0.155 } else { 0.1 } * h;
        self.reach as f32 + c * (1.0 - 2.0 * u).powi(2)
    }

    fn sweep(&self, y: f32) -> f32 {
        let y0 = (0.5 * self.width - self.wing) as f32;
        (y.abs() - y0).max(0.0) * (self.wing_deg as f32).to_radians().tan()
    }

    fn rear(&self, y: f32, z: f32) -> f32 {
        self.face(z + self.pin_height as f32) + self.sweep(y) - 0.02
    }

    fn pins(&self) -> (Vec3, Vec3) {
        let (y, z) = (self.lift[0] as f32, self.lift[1] as f32);
        let r = self.lift_radius as f32;
        let ty = 0.5 * self.arm_spacing as f32;
        let tz = self.tilt_z as f32;
        let tr = self.tilt_radius as f32;
        (
            v3(self.rear(y, z) - 1.75 * r - 0.05, y, z),
            v3(self.rear(ty - 0.12, tz) - 1.75 * tr - 0.05, ty, tz),
        )
    }

    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        let y = 0.5 * self.arm_spacing as f32;
        let (l, t) = self.pins();
        named(vec![
            ("arm_pin_l", v3(0.0, y, 0.0)),
            ("arm_pin_r", v3(0.0, -y, 0.0)),
            ("lift_l", l),
            ("lift_r", v3(l.x, -l.y, l.z)),
            ("tilt_l", t),
            ("tilt_r", v3(t.x, -t.y, t.z)),
            (
                "cutting_edge",
                v3(self.face(0.0) + 0.02, 0.0, -self.pin_height as f32),
            ),
        ])
    }

    pub(crate) fn rub(&self) -> vs_scene::Rub {
        vs_scene::Rub {
            node: 0,
            origin: [self.face(0.0), 0.0, -self.pin_height as f32],
            along: [0.0, 0.0, -1.0],
            up: [-1.0, 0.0, 0.0],
            reach: 1.2 * self.height as f32,
            height: 0.8 * self.height as f32,
            bed: None,
            hollow: None,
        }
    }
}

pub(crate) fn push_blade(b: &PushBlade, o: &mut Out) {
    let hw = 0.5 * b.width as f32;
    let h = b.height as f32;
    let zp = -b.pin_height as f32;
    let y0 = hw - b.wing as f32;
    let t = 0.02;
    // The moldboard: a rolled plate, swept forward in the wings.
    let n = 14;
    let z_lo = 0.1 * h;
    let front: Vec<Vec2> = (0..=n)
        .map(|k| {
            let z = z_lo + (h - z_lo) * k as f32 / n as f32;
            v2(b.face(z), z + zp)
        })
        .collect();
    // (Left of an upward path is behind it.)
    let strip = band(&front, t);
    let ring = |y: f32, strip: &[Vec2]| -> Vec<Vec3> {
        strip.iter().map(|p| v3(p.x + b.sweep(y), y, p.y)).collect()
    };
    let ys: Vec<f32> = if b.wing > 0.05 && b.wing_deg > 1.0 {
        vec![-hw, -y0, y0, hw]
    } else {
        vec![-hw, hw]
    };
    for w in ys.windows(2) {
        // Each flat run its own plate, welded at the bends.
        o.add("paint", skin(&[ring(w[0], &strip), ring(w[1], &strip)]));
    }
    // A run across the back at a height, following the wings.
    let run = |o: &mut Out, role: &str, ol: &dyn Fn(f32) -> Vec<Vec3>, inset: f32| {
        let mut e = ys.clone();
        let l = e.len() - 1;
        e[0] += inset;
        e[l] -= inset;
        o.add(role, skin(&e.iter().map(|y| ol(*y)).collect::<Vec<_>>()));
    };
    // Box beams: the lower one takes the arms, the upper one the cylinders.
    let boxed = |z0: f32, z1: f32, deep: f32| {
        move |y: f32| -> Vec<Vec3> {
            let (a, c) = (b.rear(y, z0), b.rear(y, z1));
            let x = a.min(c) - deep;
            let r = 0.02;
            vec![
                v3(a, y, z0),
                v3(c, y, z1),
                v3(x + r, y, z1),
                v3(x, y, z1 - r),
                v3(x, y, z0 + r),
                v3(x + r, y, z0),
            ]
        }
    };
    let low = boxed(-0.11, 0.13, 0.11);
    run(o, "paint", &low, 0.03);
    let zu = (b.lift[1] as f32).max(0.45);
    let up = boxed(zu - 0.13, zu + 0.13, 0.05);
    run(o, "paint", &up, 0.03);
    let ztop = h + zp;
    // Rolled lip along the top.
    let lip = |y: f32| -> Vec<Vec3> {
        let x = b.face(h) + b.sweep(y);
        (0..10)
            .map(|k| {
                let a = 2.0 * PI * k as f32 / 10.0;
                v3(
                    x - 0.012 + 0.024 * a.cos(),
                    y,
                    ztop - 0.004 + 0.024 * a.sin(),
                )
            })
            .collect()
    };
    run(o, "paint", &lip, 0.004);
    both_sides(o, |o| {
        // Upright ribs between the beams, and end plates.
        for y in [0.24 * y0, 0.92 * y0] {
            let xb = b.rear(y, zu) - 0.06;
            for (z0, z1) in [(0.128, zu - 0.128), (zu + 0.128, ztop - 0.05)] {
                if z1 - z0 < 0.06 {
                    continue;
                }
                let mut ol: Vec<Vec2> = (0..=4)
                    .map(|k| z0 + (z1 - z0) * k as f32 / 4.0)
                    .map(|z| v2(b.rear(y, z) + 0.002, z))
                    .collect();
                let top = if z0 > zu { xb + 0.05 } else { xb };
                ol.extend([v2(top, z1), v2(xb, z0)]);
                side(o, "paint", &ol, &[], (y - 0.009, y + 0.009));
            }
        }
        let mut ol: Vec<Vec2> = front
            .iter()
            .map(|p| *p + Vec2::X * (b.sweep(hw) + 0.012))
            .collect();
        ol.extend(
            front
                .iter()
                .rev()
                .map(|p| *p + Vec2::X * (b.sweep(hw) - 0.1)),
        );
        side(o, "paint", &ol, &[], (hw - 0.002, hw + 0.022));
        // Lower ears round each arm's eye, with the pin.
        let y = 0.5 * b.arm_spacing as f32;
        let xw = |_: f32| b.rear(y, -0.11).min(b.rear(y, 0.13)) - 0.106;
        let ear = lug(&[
            (Vec2::ZERO, 0.1),
            (v2(xw(-0.1), -0.105), 0.0),
            (v2(xw(0.12), 0.125), 0.0),
        ]);
        for s in [-1.0f32, 1.0] {
            side(o, "paint", &ear, &[], (y + s * 0.056, y + s * 0.092));
        }
        pin(o, Vec3::Y * y, (y - 0.092, y + 0.092), 0.075);
        // Cylinder ears: lift at the upper beam, tilt higher at the ends.
        let (l, tl) = b.pins();
        let lr = b.lift_radius as f32;
        let back = |y: f32, _: f32| b.rear(y, zu - 0.13).min(b.rear(y, zu + 0.13)) - 0.046;
        cyl_lug(
            o,
            "paint",
            l,
            lr,
            &[
                v2(back(l.y, l.z - 0.1), l.z - 0.115),
                v2(back(l.y, l.z + 0.1), l.z + 0.115),
            ],
        );
        let tr = b.tilt_radius as f32;
        let ty = tl.y - 1.4 * tr;
        cyl_lug(
            o,
            "paint",
            tl,
            tr,
            &[
                v2(b.rear(ty, tl.z - 0.1) + 0.004, tl.z - 0.13),
                v2(b.rear(ty, tl.z + 0.1) + 0.004, tl.z + 0.13),
            ],
        );
        weld(
            o,
            "paint",
            &front
                .iter()
                .step_by(2)
                .map(|p| v3(p.x + b.sweep(hw) - 0.004, hw - 0.003, p.y))
                .collect::<Vec<_>>(),
            0.014,
        );
    });
    // Cutting edge: bolted reversible sections and forged end bits.
    let (e0, e1) = (0.0, 0.19 * h);
    let ft = 0.028;
    let edge = |y: f32| -> Vec<Vec3> {
        let p = |z: f32, d: f32| v3(b.face(z) + b.sweep(y) + d, y, z + zp);
        vec![
            p(e0, 0.004),
            p(e0, ft),
            p(0.5 * (e0 + e1), ft),
            p(e1 - 0.016, ft),
            p(e1, 0.012),
            p(e1, -0.001),
            p(0.5 * (e0 + e1), -0.001),
        ]
    };
    let mut cuts: Vec<(f32, f32)> = Vec::new();
    for w in ys.windows(2) {
        let m = ((w[1] - w[0]) / 1.1).ceil().max(1.0) as usize;
        for k in 0..m {
            let f = |k: usize| w[0] + (w[1] - w[0]) * k as f32 / m as f32;
            cuts.push((f(k) + 0.0015, f(k + 1) - 0.0015));
        }
    }
    let bit = 0.24;
    let l = cuts.len() - 1;
    cuts[0].0 += bit;
    cuts[l].1 -= bit;
    for (a, c) in &cuts {
        o.add("edge", skin(&[edge(*a), edge(*c)]));
        let m = ((c - a) / 0.15).round().max(1.0) as usize;
        for k in 0..m {
            let y = a + (c - a) * (k as f32 + 0.5) / m as f32;
            let (z, dz) = (0.115 * h, 0.02);
            let slope = (b.face(z + dz) - b.face(z - dz)) / (2.0 * dz);
            let nrm = v3(1.0, -b.sweep(1e3f32.copysign(y)).min(0.0), -slope).normalize();
            // Plough bolts: flush domes on the face.
            let p = v3(b.face(z) + b.sweep(y) + ft - 0.001, y, z + zp);
            turned(
                o,
                "bolt",
                p,
                nrm,
                &[(0.0, -0.004), (0.021, -0.004), (0.02, 0.003), (0.0, 0.007)],
            );
        }
    }
    both_sides(o, |o| {
        // End bit: thicker, wrapping past the end plate, its corner worn round.
        let bitr = |y: f32, d: f32| -> Vec<Vec3> {
            let p = |z: f32, d: f32| v3(b.face(z.max(0.0)) + b.sweep(y) + d, y, z + zp);
            vec![
                p(e0 - 0.012, 0.0),
                p(e0 - 0.012, d),
                p(0.6 * e1, d),
                p(1.5 * e1, d),
                p(1.58 * e1, 0.016),
                p(1.58 * e1, -0.001),
                p(0.6 * e1, -0.001),
            ]
        };
        o.add(
            "edge",
            skin(&[
                bitr(hw - bit, 0.034),
                bitr(hw - 0.01, 0.036),
                bitr(hw + 0.034, 0.026),
            ]),
        );
        for (dy, z) in [(0.06, 0.09), (0.17, 0.09), (0.06, 0.22), (0.17, 0.22)] {
            let y = hw - dy;
            let z = z * h;
            let p = v3(b.face(z) + b.sweep(y) + 0.0335, y, z + zp);
            turned(
                o,
                "bolt",
                p,
                Vec3::X,
                &[(0.0, -0.006), (0.021, -0.006), (0.02, 0.003), (0.0, 0.007)],
            );
        }
    });
    if b.spill_guard > 0.03 {
        // A slotted guard the driver sees the load through.
        let g = b.spill_guard as f32;
        let (w0, w1) = (0.94 * y0, 0.74 * y0);
        let x = b.face(h) - 0.012;
        let m = 7;
        let slot = |k: usize| {
            let y = -w1 + 2.0 * w1 * (k as f32 + 0.5) / m as f32;
            let s = 0.36 * 2.0 * w1 / m as f32;
            rect(y - s, y + s, ztop + 0.3 * g, ztop + 0.72 * g, 0.018)
        };
        let ol = rounded(
            &[
                v2(-w0, ztop - 0.006),
                v2(w0, ztop - 0.006),
                v2(w1, ztop + g),
                v2(-w1, ztop + g),
            ],
            0.03,
        );
        across(
            o,
            "paint",
            &ol,
            &(0..m).map(slot).collect::<Vec<_>>(),
            (x - 0.009, x + 0.009),
        );
    }
}
