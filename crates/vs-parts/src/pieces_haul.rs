//! Running gear for trucks and trailers as large ready-made pieces: axles
//! on leaf springs with their hangers and shackles, and the front end of a
//! trailer (coupler, safety chains, breakaway switch, plug, jack).

use std::f32::consts::PI;

use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::generators::Out;
use crate::kit::*;

/// Reference of the pieces in this module, for Claude.
pub const DOC: &str = r#"RUNNING GEAR (large ready-made details; metres, defaults in (); x forward, y left, z up; ask for their anchors by kind).
- leaf_axle: a whole axle on leaf springs: beam, brakes, spring packs with rebound clips, U-bolts, front hangers with eye bolts, rear hangers on shackles. Origin = middle of the axle line; the wheels are your own parts at hub_l/hub_r (tyre details turn about Y). style trailer (round tube beam) | steer (forged I beam dropped in the middle, with a tie rod) | drive (banjo housing with a differential and a pinion flange to the front). track (1.86, hub face to hub face), spring_spacing (1.5, spring centre to spring centre = the frame rails' centres), spring_length (0.66 eye to eye), leaves (5), leaf_width (0.05), leaf_thickness (0.008), arch (0.07, eyes above the pack), underslung (false; true: the pack hangs under the beam, on low trailers and trucks: frame_z can be about 0.2 less), frame_z (0.31: underside of the frame rail above the axle line; hangers end there, press the rail 2 mm into them), beam (0.076 tube diameter or beam height), drum (0.3 brake drum diameter; 0 = none), shocks (false). Tandem: two of them, spacing = tyre diameter + 0.05 or more. Trucks: spring_length 1.3, leaves 9, leaf_width 0.09, leaf_thickness 0.013, arch 0.11, beam 0.13, drum 0.42, frame_z 0.46. Roles beam (cast iron or black), spring (dark steel), hanger, bolt, drum. Anchors: hub_l/r (wheel mounting faces), hanger_front_l/r, hanger_rear_l/r (their tops), pinion (drive).
- trailer_coupler: the front of a trailer. Origin = the front end of the tongue, in the middle of its height, +X forward. ball (0.0508), length (0.34 tongue end to ball centre), tongue [w,h] (0.09,0.1: outside of the tongue's tip, the coupler's channel goes over it), chains (true: two safety chains with hooks from under the tongue, hung back to the coupler), chain_length (0.75), breakaway (true: switch with its cable and pull pin), plug (true: 7-pin plug on a slack cable), jack (true), jack_x (-0.32, behind the origin), jack_drop (0.45: the foot below the origin; the ground when it stands on it), jack_height (0.48 top above the origin), jack_plate [length,width] (0.2,0.32: the A-frame plate the jack is bolted to; it must bridge the A-frame's beams, whose top is at tongue h/2). Roles body, latch (bright steel), chain, bolt, jack (galvanised), grip (black), cable. Anchors: ball_centre, jack_foot, tongue."#;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum AxleStyle {
    #[default]
    Trailer,
    Steer,
    Drive,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct LeafAxle {
    pub style: AxleStyle,
    pub track: f64,
    pub spring_spacing: f64,
    pub spring_length: f64,
    pub leaves: usize,
    pub leaf_width: f64,
    pub leaf_thickness: f64,
    pub arch: f64,
    pub frame_z: f64,
    pub beam: f64,
    pub drum: f64,
    pub shocks: bool,
    pub underslung: bool,
}

impl Default for LeafAxle {
    fn default() -> Self {
        Self {
            style: AxleStyle::Trailer,
            track: 1.86,
            spring_spacing: 1.5,
            spring_length: 0.66,
            leaves: 5,
            leaf_width: 0.05,
            leaf_thickness: 0.008,
            arch: 0.07,
            frame_z: 0.31,
            beam: 0.076,
            drum: 0.3,
            shocks: false,
            underslung: false,
        }
    }
}

pub const LEAF_AXLE_ROLES: &[&str] = &["beam", "spring", "hanger", "bolt", "drum"];

struct AxleLay {
    ys: f32,
    h: f32,
    w: f32,
    t: f32,
    n: usize,
    /// Middle of the main leaf over the axle; the eyes' height and radius.
    z0: f32,
    eye: f32,
    re: f32,
    /// The rear shackle's upper pin.
    top: Vec2,
}

impl LeafAxle {
    fn lay(&self) -> AxleLay {
        let t = self.leaf_thickness as f32;
        let b = 0.5 * self.beam as f32;
        let n = self.leaves;
        let seat = b + 1.4 * t;
        let z0 = if self.underslung {
            -seat - 0.5 * t
        } else {
            seat + (n as f32 - 0.5) * t
        };
        let re = 1.7 * t + 0.004;
        let h = 0.5 * self.spring_length as f32;
        let eye = z0 + self.arch as f32 + re - 0.5 * t;
        let s = (3.6 * re).max(0.055);
        AxleLay {
            ys: 0.5 * self.spring_spacing as f32,
            h,
            w: self.leaf_width as f32,
            t,
            n,
            z0,
            eye,
            re,
            top: v2(-h - 0.35 * s, eye + 0.93 * s),
        }
    }

    pub fn check(&self) -> Result<(), String> {
        within("track", self.track, 0.8, 3.5)?;
        within("beam", self.beam, 0.04, 0.3)?;
        within("spring_length", self.spring_length, 0.4, 2.2)?;
        count("leaves", self.leaves, 1, 14)?;
        within("leaf_width", self.leaf_width, 0.03, 0.16)?;
        within("leaf_thickness", self.leaf_thickness, 0.005, 0.03)?;
        within("arch", self.arch, 0.0, 0.3 * self.spring_length)?;
        within(
            "drum",
            self.drum,
            if self.drum == 0.0 { 0.0 } else { 0.15 },
            0.6,
        )?;
        let room = if self.drum > 0.0 { 0.2 } else { 0.06 };
        within(
            "spring_spacing",
            self.spring_spacing,
            0.4,
            self.track - self.leaf_width - room,
        )?;
        let l = self.lay();
        within(
            "frame_z (above the shackles)",
            self.frame_z,
            (l.top.y + l.re + 0.012) as f64,
            1.2,
        )
    }

    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        let l = self.lay();
        let (y, z) = (0.5 * self.track as f32, self.frame_z as f32);
        let mut a = vec![
            ("hub_l", v3(0.0, y, 0.0)),
            ("hub_r", v3(0.0, -y, 0.0)),
            ("hanger_front_l", v3(l.h, l.ys, z)),
            ("hanger_front_r", v3(l.h, -l.ys, z)),
            ("hanger_rear_l", v3(l.top.x, l.ys, z)),
            ("hanger_rear_r", v3(l.top.x, -l.ys, z)),
        ];
        if self.style == AxleStyle::Drive {
            a.push(("pinion", v3(2.9 * self.beam as f32, 0.0, 0.0)));
        }
        named(a)
    }
}

pub(crate) fn leaf_axle(a: &LeafAxle, o: &mut Out) {
    let l = a.lay();
    let hub = 0.5 * a.track as f32;
    let b = 0.5 * a.beam as f32;
    let rd = 0.5 * a.drum as f32;
    // Width of the drum, inboard of the wheel's face.
    let wd = if rd > 0.0 { (0.24 * rd).max(0.05) } else { 0.0 };
    let bpd = 0.011 + 0.1 * b;
    both_sides(o, |o| {
        // Hub with its flange, drum with cooling ribs, backing plate.
        let rh = 1.15 * b;
        collar(
            o,
            "drum",
            v3(0.0, hub - wd - 0.012, 0.0),
            Vec3::Y,
            (0.004, rh),
            wd + 0.002,
        );
        if rd > 0.0 {
            turned(
                o,
                "drum",
                v3(0.0, hub - wd, 0.0),
                Vec3::Y,
                &[
                    (0.9 * rh, wd - 0.012),
                    (0.9 * rh, wd),
                    (0.82 * rd, wd),
                    (0.95 * rd, 0.84 * wd),
                    (0.95 * rd, 0.66 * wd),
                    (rd, 0.64 * wd),
                    (rd, 0.5 * wd),
                    (0.955 * rd, 0.48 * wd),
                    (0.955 * rd, 0.32 * wd),
                    (rd, 0.3 * wd),
                    (rd, 0.05 * wd),
                    (0.98 * rd, 0.0),
                    (0.9 * rd, 0.0),
                ],
            );
            turned(
                o,
                "beam",
                v3(0.0, hub - wd - 0.016, 0.0),
                Vec3::Y,
                &[
                    (0.7 * b, 0.0),
                    (0.55 * rd, 0.0),
                    (0.62 * rd, 0.006),
                    (0.955 * rd, 0.006),
                    (0.955 * rd, 0.012),
                    (0.7 * b, 0.012),
                ],
            );
            bolt_circle(
                o,
                "bolt",
                v3(0.0, hub - wd - 0.016, 0.0),
                -Vec3::Y,
                0.5 * rd,
                4,
                0.2 * bpd + 0.006,
            );
        }
        // Spring: main leaf with rolled eyes, the shorter leaves under it.
        let arc = |x: f32| a.arch as f32 * (x / l.h).powi(2);
        let y = (l.ys - 0.5 * l.w, l.ys + 0.5 * l.w);
        for k in 0..l.n {
            let half = if k == 0 {
                l.h
            } else {
                l.h * (0.94 - 0.72 * k as f32 / l.n as f32)
            };
            let zc = l.z0 - k as f32 * l.t;
            let m = 12;
            // (Pressed together a hair, as a bolted pack is.)
            let e = 0.5 * l.t + 0.0002;
            let mut up = Vec::new();
            let mut lo = Vec::new();
            for i in 0..=m {
                let x = half * (2.0 * i as f32 / m as f32 - 1.0);
                // Tips of the lower leaves taper off.
                let thin = if k > 0 && (i == 0 || i == m) {
                    0.45
                } else {
                    1.0
                };
                up.push(v2(x, zc + arc(x) + e));
                lo.push(v2(x, zc + arc(x) + e - 2.0 * e * thin));
            }
            up.reverse();
            lo.extend(up);
            side(o, "spring", &lo, &[], y);
        }
        for x in [l.h, -l.h] {
            collar(
                o,
                "spring",
                v3(x, y.0, l.eye),
                Vec3::Y,
                (l.re - l.t, l.re),
                l.w,
            );
            boss(
                o,
                "bolt",
                v3(x, y.0 - 0.001, l.eye),
                Vec3::Y,
                l.re - l.t + 0.0006,
                l.w + 0.002,
            );
        }
        // Rebound clips holding the pack together, either side.
        if l.n >= 4 {
            for x in [0.5 * l.h, -0.5 * l.h] {
                // Every leaf that reaches it, tilted to the pack's slope.
                let below = (0..l.n)
                    .filter(|k| {
                        *k == 0 || l.h * (0.94 - 0.72 * *k as f32 / l.n as f32) > x.abs() - 0.016
                    })
                    .count() as f32;
                let (hy, hz) = (0.5 * l.w, 0.5 * below * l.t + 0.0024);
                let ol = rect(-hy - 0.004, hy + 0.004, -hz - 0.0035, hz + 0.0035, 0.003);
                let hole = rect(-hy + 0.0004, hy - 0.0004, -hz, hz, 0.0);
                let mut one = Out::default();
                across(&mut one, "hanger", &ol, &[hole], (-0.011, 0.011));
                let tilt = -(2.0 * a.arch as f32 * x / (l.h * l.h)).atan();
                let at = v3(x, l.ys, l.z0 + arc(x) + 0.5 * l.t - 0.5 * below * l.t);
                for (role, m) in one.0 {
                    o.add(
                        &role,
                        crate::smooth::place(m, glam::Quat::from_rotation_y(tilt), at),
                    );
                }
            }
        }
        // Axle seat, spring plate over the pack, U-bolts and their nuts.
        // The beam's own half length and top where the U-bolts go over it.
        let (bx, bt) = match a.style {
            AxleStyle::Steer => (0.55 * b, 0.64 * b),
            _ => (b, b),
        };
        let xu = bx + 0.48 * bpd;
        let mut pl = (0.55 * l.w + 0.03).max(0.05);
        if a.underslung {
            pl = pl.max(xu + 1.3 * bpd);
        }
        let pw = 0.5 * l.w + 3.2 * bpd;
        let bottom = l.z0 - (l.n as f32 - 0.5) * l.t;
        if a.underslung {
            // Pack under the beam: seat between them, plate below, the
            // U-bolts over the beam.
            let z1 = l.z0 + 0.5 * l.t;
            o_block(
                o,
                "beam",
                (-0.8 * bx, 0.8 * bx),
                (l.ys - 0.5 * l.w - 0.002, l.ys + 0.5 * l.w + 0.002),
                (z1 - 0.0004, -0.5 * b),
            );
            o_block(
                o,
                "hanger",
                (-pl, pl),
                (l.ys - pw, l.ys + pw),
                (bottom - 1.1 * bpd, bottom + 0.0004),
            );
            for s in [-1.0f32, 1.0] {
                let y = l.ys + s * (0.5 * l.w + 0.62 * bpd);
                rod(
                    o,
                    "bolt",
                    &[
                        v3(-xu, y, bottom - 0.6 * bpd),
                        v3(-xu, y, bt + 0.48 * bpd),
                        v3(xu, y, bt + 0.48 * bpd),
                        v3(xu, y, bottom - 0.6 * bpd),
                    ],
                    0.5 * bpd,
                    0.95 * xu,
                );
                for x in [-xu, xu] {
                    bolt(o, "bolt", v3(x, y, bottom - 1.1 * bpd), -Vec3::Z, bpd);
                }
            }
        } else {
            o_block(
                o,
                "beam",
                (-pl, pl),
                (l.ys - pw, l.ys + pw),
                (0.62 * b, bottom + 0.0006),
            );
            let z1 = l.z0 + 0.5 * l.t;
            o_block(
                o,
                "hanger",
                (-pl, pl),
                (y.0 + 0.002, y.1 - 0.002),
                (z1 - 0.0004, z1 + 1.1 * bpd),
            );
            for x in [-pl + 1.2 * bpd, pl - 1.2 * bpd] {
                let yo = 0.5 * l.w + 0.62 * bpd;
                let zt = z1 + 1.1 * bpd + 0.5 * bpd - 0.001;
                let ends = 0.62 * b + 0.3 * (bottom - 0.62 * b);
                rod(
                    o,
                    "bolt",
                    &[
                        v3(x, l.ys - yo, ends),
                        v3(x, l.ys - yo, zt),
                        v3(x, l.ys + yo, zt),
                        v3(x, l.ys + yo, ends),
                    ],
                    0.5 * bpd,
                    1.3 * bpd,
                );
                for s in [-1.0f32, 1.0] {
                    bolt(o, "bolt", v3(x, l.ys + s * yo, 0.62 * b), -Vec3::Z, bpd);
                }
            }
        }
        // Front hanger: two cheeks from the frame down past the eye, a
        // web across them, the eye bolt through.
        let fz = a.frame_z as f32;
        let gap = 0.5 * l.w + 0.0015;
        let tc = (0.12 * l.w).max(0.005);
        let r = 1.45 * l.re;
        let cheek = |x: f32, z: f32| {
            lug(&[
                (v2(x, z), r),
                (v2(x - 1.7 * r, fz - 0.001), 0.0),
                (v2(x + 1.7 * r, fz - 0.001), 0.0),
                (v2(x - 1.7 * r, fz - 0.3 * r), 0.0),
                (v2(x + 1.7 * r, fz - 0.3 * r), 0.0),
            ])
        };
        let rear = l.top;
        let sh = 0.0055 + 0.02 * l.w;
        for (x, z, gap) in [(l.h, l.eye, gap), (rear.x, rear.y, gap + sh + 0.001)] {
            let ol = cheek(x, z);
            for s in [-1.0f32, 1.0] {
                let q = (l.ys + s * gap, l.ys + s * (gap + tc));
                side(o, "hanger", &ol, &[], q);
                let f = v3(x, l.ys + s * (gap + tc), z);
                bolt(o, "bolt", f, Vec3::Y * s, 0.85 * l.re);
            }
            let zw = z + 1.25 * r;
            if fz - zw > 0.012 {
                o_block(
                    o,
                    "hanger",
                    (x - 1.2 * r, x - 1.2 * r + tc),
                    (l.ys - gap - 0.001, l.ys + gap + 0.001),
                    (zw, fz - 0.002),
                );
            }
            // Foot plate under the rail.
            o_block(
                o,
                "hanger",
                (x - 2.0 * r, x + 2.0 * r),
                (l.ys - gap - tc - 0.006, l.ys + gap + tc + 0.006),
                (fz - 0.006, fz),
            );
        }
        // Rear shackles: a link each side of the eye, up to the hanger's pin.
        let ol = lug(&[(v2(-l.h, l.eye), 1.05 * l.re), (rear, 1.05 * l.re)]);
        for s in [-1.0f32, 1.0] {
            let q = (l.ys + s * gap, l.ys + s * (gap + sh));
            side(o, "hanger", &ol, &[], q);
            let f = v3(-l.h, l.ys + s * (gap + sh), l.eye);
            bolt(o, "bolt", f, Vec3::Y * s, 0.7 * l.re);
        }
        boss(
            o,
            "bolt",
            v3(rear.x, l.ys - gap - 0.001, rear.y),
            Vec3::Y,
            0.6 * l.re,
            2.0 * gap + 0.002,
        );
        if a.shocks {
            // Leaning in from the axle's seat to the frame.
            let zf = if a.underslung {
                bottom - 0.4 * bpd
            } else {
                0.62 * b
            };
            let foot = v3(-pl - 0.35 * b, l.ys - pw + 0.01, zf - 0.17 * b);
            let head = v3(-pl - 0.35 * b - 0.05, l.ys - pw - 0.02, fz - 0.03);
            let d = head - foot;
            let len = d.length();
            let rs = 0.028;
            turned(
                o,
                "drum",
                foot,
                d,
                &[
                    (0.0, 0.0),
                    (0.5 * rs, 0.0),
                    (0.5 * rs, 0.03),
                    (0.86 * rs, 0.04),
                    (0.86 * rs, 0.52 * len),
                    (rs, 0.52 * len + 0.004),
                    (rs, 0.93 * len),
                    (0.5 * rs, 0.95 * len),
                    (0.5 * rs, len),
                    (0.0, len),
                ],
            );
            o_block(
                o,
                "hanger",
                (foot.x - 0.03, -pl + 0.002),
                (foot.y - 0.02, foot.y + 0.02),
                (zf - 0.02, zf + 0.012),
            );
            o_block(
                o,
                "hanger",
                (head.x - 0.03, head.x + 0.03),
                (head.y - 0.03, head.y + 0.03),
                (fz - 0.035, fz),
            );
        }
    });
    // The beam between the wheels.
    let inner = hub - wd - 0.014;
    match a.style {
        AxleStyle::Trailer => boss(o, "beam", -Vec3::Y * inner, Vec3::Y, b, 2.0 * inner),
        AxleStyle::Steer => {
            // Forged: an I section dropped between the springs, kingpin
            // bosses at the ends, the tie rod behind.
            let drop = 0.9 * b;
            let yk = inner - 0.9 * b;
            let half = 0.55 * b;
            let path: Vec<Vec2> = [
                (-yk, 0.0),
                (-l.ys + 0.12, 0.0),
                (-l.ys + 0.12 + 2.2 * drop, -drop),
                (l.ys - 0.12 - 2.2 * drop, -drop),
                (l.ys - 0.12, 0.0),
                (yk, 0.0),
            ]
            .iter()
            .map(|p| v2(p.0, p.1))
            .collect();
            let shift = |d: f32| -> Vec<Vec2> { path.iter().map(|p| *p + Vec2::Y * d).collect() };
            let fl = 0.36 * b;
            across(
                o,
                "beam",
                &band(&shift(0.64 * b - fl), fl),
                &[],
                (-half, half),
            );
            across(
                o,
                "beam",
                &band(&shift(-0.62 * b - fl * 0.5), fl),
                &[],
                (-half, half),
            );
            across(
                o,
                "beam",
                &band(&shift(-0.6 * b), 0.9 * b),
                &[],
                (-0.3 * half, 0.3 * half),
            );
            both_sides(o, |o| {
                boss(
                    o,
                    "beam",
                    v3(0.0, yk, -0.95 * b),
                    Vec3::Z,
                    0.62 * b,
                    1.9 * b,
                );
                boss(
                    o,
                    "beam",
                    v3(0.0, yk, 0.0),
                    Vec3::Y,
                    0.5 * b,
                    inner - yk + 0.004,
                );
                // Steering arm back to the tie rod.
                beam(
                    o,
                    "beam",
                    v3(-0.3 * b, yk, -0.2 * b),
                    v3(-3.0 * b, yk - 0.8 * b, -0.2 * b),
                    0.36 * b,
                    0.5 * b,
                );
                boss(
                    o,
                    "bolt",
                    v3(-3.0 * b, yk - 0.8 * b, -0.75 * b),
                    Vec3::Z,
                    0.3 * b,
                    0.85 * b,
                );
            });
            let yt = yk - 0.8 * b;
            boss(
                o,
                "bolt",
                v3(-3.0 * b, -yt, -0.62 * b),
                Vec3::Y,
                0.2 * b,
                2.0 * yt,
            );
        }
        AxleStyle::Drive => {
            // Banjo housing: tubes flaring into a round bowl, its cover
            // behind and the carrier with the pinion in front.
            let rb = 2.05 * b;
            turned(
                o,
                "beam",
                -Vec3::Y * inner,
                Vec3::Y,
                &[
                    (0.0, 0.0),
                    (b, 0.0),
                    (b, inner - 3.6 * b),
                    (1.12 * b, inner - 3.0 * b),
                    (1.5 * b, inner - 2.0 * b),
                    (1.72 * b, inner - 1.2 * b),
                    (1.78 * b, inner),
                    (1.72 * b, inner + 1.2 * b),
                    (1.5 * b, inner + 2.0 * b),
                    (1.12 * b, inner + 3.0 * b),
                    (b, inner + 3.6 * b),
                    (b, 2.0 * inner),
                    (0.0, 2.0 * inner),
                ],
            );
            turned(
                o,
                "beam",
                -Vec3::X * 1.35 * b,
                -Vec3::X,
                &[
                    (0.0, -0.9 * b),
                    (rb, -0.9 * b),
                    (rb, -0.6 * b),
                    (0.86 * rb, -0.55 * b),
                    (0.8 * rb, 0.1 * b),
                    (0.55 * rb, 0.45 * b),
                    (0.0, 0.6 * b),
                ],
            );
            turned(
                o,
                "beam",
                Vec3::X * 0.7 * b,
                Vec3::X,
                &[
                    (0.0, 0.0),
                    (rb, 0.0),
                    (rb, 0.3 * b),
                    (0.84 * rb, 0.4 * b),
                    (0.62 * rb, 1.2 * b),
                    (0.4 * rb, 2.0 * b),
                    (0.4 * rb, 3.6 * b),
                    (0.46 * rb, 3.65 * b),
                    (0.46 * rb, 4.2 * b),
                    (0.3 * rb, 4.25 * b),
                    (0.3 * rb, 5.1 * b),
                    (0.0, 5.1 * b),
                ],
            );
            bolt_circle(
                o,
                "bolt",
                Vec3::X * b,
                Vec3::X,
                0.92 * rb,
                14,
                0.13 * b + 0.003,
            );
            bolt_circle(
                o,
                "bolt",
                -Vec3::X * 0.75 * b,
                -Vec3::X,
                0.92 * rb,
                14,
                0.13 * b + 0.003,
            );
        }
    }
}

/// A plain block between two corners, edges broken.
pub(crate) fn o_block(o: &mut Out, role: &str, x: (f32, f32), y: (f32, f32), z: (f32, f32)) {
    let (x, y, z) = (sorted(x.0, x.1), sorted(y.0, y.1), sorted(z.0, z.1));
    let r = (0.12 * (x.1 - x.0).min(y.1 - y.0)).min(0.006);
    flat(o, role, &rect(x.0, x.1, y.0, y.1, r), &[], z);
}

// ---------------------------------------------------------------------------
// The front of a trailer

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct TrailerCoupler {
    pub ball: f64,
    pub length: f64,
    pub tongue: [f64; 2],
    pub chains: bool,
    pub chain_length: f64,
    pub breakaway: bool,
    pub plug: bool,
    pub jack: bool,
    pub jack_x: f64,
    pub jack_drop: f64,
    pub jack_height: f64,
    pub jack_plate: [f64; 2],
}

impl Default for TrailerCoupler {
    fn default() -> Self {
        Self {
            ball: 0.0508,
            length: 0.34,
            tongue: [0.09, 0.1],
            chains: true,
            chain_length: 0.75,
            breakaway: true,
            plug: true,
            jack: true,
            jack_x: -0.32,
            jack_drop: 0.45,
            jack_height: 0.48,
            jack_plate: [0.2, 0.32],
        }
    }
}

pub const TRAILER_COUPLER_ROLES: &[&str] =
    &["body", "latch", "chain", "bolt", "jack", "grip", "cable"];

impl TrailerCoupler {
    pub fn check(&self) -> Result<(), String> {
        within("ball", self.ball, 0.045, 0.08)?;
        within("length", self.length, 0.24, 0.8)?;
        within("tongue width", self.tongue[0], 0.05, 0.2)?;
        within("tongue height", self.tongue[1], 0.05, 0.25)?;
        within("chain_length", self.chain_length, 0.45, 1.6)?;
        within("jack_x", self.jack_x, -1.6, -0.12)?;
        within("jack_drop", self.jack_drop, 0.2, 1.0)?;
        within("jack_height", self.jack_height, 0.25, 1.0)?;
        within("jack_plate length", self.jack_plate[0], 0.12, 0.6)?;
        within("jack_plate width", self.jack_plate[1], 0.1, 1.2)
    }

    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        let mut a = vec![
            ("tongue", Vec3::ZERO),
            ("ball_centre", v3(self.length as f32, 0.0, 0.0)),
        ];
        if self.jack {
            a.push((
                "jack_foot",
                v3(self.jack_x as f32, 0.0, -self.jack_drop as f32),
            ));
        }
        named(a)
    }
}

pub(crate) fn trailer_coupler(c: &TrailerCoupler, o: &mut Out) {
    let (w, h) = (c.tongue[0] as f32, c.tongue[1] as f32);
    let l = c.length as f32;
    let rb = 0.5 * c.ball as f32;
    let ro = rb + 0.016;
    let t = 0.006;
    // The channel over the tongue: a pressed top with cheeks down its
    // sides, narrowing to the socket's neck.
    let (hw, ht) = (0.5 * w + t, 0.5 * h + t);
    let neck = 0.62 * ro;
    let xe = l - 0.55 * ro;
    both_sides(o, |o| {
        let ol = rounded(
            &[
                v2(-0.17, 0.5 * h - 0.001),
                v2(-0.17, -0.1 * h),
                v2(-0.1, -0.42 * h),
                v2(0.45 * l, -0.42 * h),
                v2(0.62 * l, -0.2 * h),
                v2(0.62 * l, 0.5 * h - 0.001),
            ],
            0.02,
        );
        side(o, "body", &ol, &[], (0.5 * w - 0.0005, hw));
        // Bolted through the tongue twice.
        for x in [-0.12, -0.03] {
            bolt(o, "bolt", v3(x, hw, 0.06 * h), Vec3::Y, 0.013);
        }
        weld(
            o,
            "body",
            &[
                v3(-0.16, hw - 0.001, 0.5 * h),
                v3(0.58 * l, hw - 0.001, 0.5 * h),
            ],
            0.006,
        );
    });
    let top = rounded(
        &[
            v2(-0.17, -hw + 0.001),
            v2(0.55 * l, -hw + 0.001),
            v2(0.72 * l, -hw + 0.012),
            v2(0.72 * l, hw - 0.012),
            v2(0.55 * l, hw - 0.001),
            v2(-0.17, hw - 0.001),
        ],
        0.012,
    );
    flat(o, "body", &top, &[], (0.5 * h - 0.0005, ht));
    // The cast nose: from the channel's mouth down to the ball socket.
    moulded(
        o,
        "body",
        &[
            st(0.5 * l, 0.0, 0.06 * h, w - 0.002, 0.86 * h, 0.012),
            st(0.62 * l, 0.0, 0.08 * h, w - 0.004, 0.8 * h, 0.02),
            st(0.8 * l, 0.0, 0.012, 1.85 * neck, 1.5 * ro, 0.02),
            st(xe, 0.0, 0.006, 2.1 * neck, 1.5 * ro, 0.022),
            st(l + 0.1 * ro, 0.0, 0.004, 1.7 * neck, 1.3 * ro, 0.02),
        ],
        0.006,
    );
    // The socket: a domed cup with a rolled lip, open below for the ball.
    let mut prof = vec![(0.0, ro)];
    for k in 1..=8 {
        let a = PI * 0.5 * k as f32 / 8.0;
        prof.push((ro * a.sin(), ro * a.cos()));
    }
    prof.extend([
        (ro, -0.72 * rb),
        (ro + 0.004, -0.8 * rb),
        (ro + 0.004, -0.98 * rb),
        (ro, -1.04 * rb),
        (rb + 0.002, -1.04 * rb),
        (rb + 0.002, 0.0),
        (0.7 * rb, 0.72 * rb),
        (0.0, rb + 0.002),
    ]);
    turned(o, "body", v3(l, 0.0, 0.0), Vec3::Z, &prof);
    // Latch: a post through the nose, the lever lying back over it with a
    // turned-up handle, its trigger and pin.
    let xl = 0.79 * l;
    let zt = 0.012 + 0.75 * ro;
    both_sides(o, |o| {
        let ol = rounded(
            &[
                v2(xl - 0.022, zt - 0.006),
                v2(xl + 0.022, zt - 0.006),
                v2(xl + 0.016, zt + 0.036),
                v2(xl - 0.016, zt + 0.036),
            ],
            0.007,
        );
        side(o, "body", &ol, &[], (0.011, 0.016));
        bolt(o, "bolt", v3(xl, 0.016, zt + 0.022), Vec3::Y, 0.008);
    });
    let lever = [
        v2(xl + 0.018, zt + 0.02),
        v2(xl - 0.02, zt + 0.03),
        v2(0.42 * l, ht + 0.045),
        v2(0.2 * l, ht + 0.052),
        v2(0.1 * l, ht + 0.075),
    ];
    side(
        o,
        "latch",
        &rounded(&band(&lever, 0.007), 0.002),
        &[],
        (-0.0105, 0.0105),
    );
    boss(
        o,
        "latch",
        v3(0.46 * l, 0.0, ht - 0.001),
        Vec3::Z,
        0.006,
        0.046,
    );
    // Chains: from a plate under the tongue, down in a bight and up to a
    // hook in the coupler's cheek.
    let zu = -0.5 * h;
    if c.chains {
        o_block(
            o,
            "body",
            (-0.34, -0.2),
            (-0.5 * w - 0.03, 0.5 * w + 0.03),
            (zu - 0.008, zu + 0.001),
        );
        both_sides(o, |o| {
            let ya = 0.5 * w + 0.016;
            let a = v3(-0.27, ya, zu - 0.02);
            let b = v3(0.36 * l, hw + 0.016, -0.3 * h);
            // Eye bolt and shackle the chain hangs in, the hook at its end.
            rod(
                o,
                "bolt",
                &[
                    v3(a.x, ya, zu - 0.004),
                    v3(a.x - 0.014, ya, zu - 0.016),
                    v3(a.x, ya, zu - 0.03),
                    v3(a.x + 0.014, ya, zu - 0.016),
                    v3(a.x + 0.002, ya, zu - 0.004),
                ],
                0.004,
                0.007,
            );
            let span = a.distance(b);
            let slack = (c.chain_length as f32 - span).max(0.02);
            let sag = (0.375 * span * slack)
                .sqrt()
                .min(c.jack_drop as f32 - 0.5 * h - 0.05);
            chain(o, "chain", a - Vec3::Z * 0.012, b, sag, 0.0042);
            rod(
                o,
                "latch",
                &[
                    b + v3(-0.004, 0.0, 0.0),
                    b + v3(0.012, 0.002, -0.014),
                    b + v3(0.03, 0.0, 0.0),
                    b + v3(0.022, -0.006, 0.024),
                    b + v3(0.012, -0.0175, 0.026),
                ],
                0.0052,
                0.009,
            );
        });
    }
    if c.breakaway {
        // A sealed switch on the tongue's top, its pull pin and cable.
        let x = -0.235;
        let zt = 0.5 * h;
        o.add(
            "grip",
            crate::generators::at(
                crate::smooth::rounded([0.06, 0.042, 0.036], crate::smooth::Soft::round(0.007)),
                v3(x, 0.0, zt + 0.0165),
            ),
        );
        let p = v3(x + 0.028, 0.0, zt + 0.018);
        boss(o, "latch", p, Vec3::X, 0.004, 0.02);
        rod(
            o,
            "latch",
            &[
                p + Vec3::X * 0.018,
                v3(-0.13, 0.05 + 0.2 * hw, ht + 0.03),
                v3(0.1 * l, hw + 0.014, 0.3 * h),
                v3(0.33 * l, hw + 0.012, 0.0),
                v3(0.36 * l, hw + 0.005, -0.02 * h),
            ],
            0.0016,
            0.05,
        );
        bolt(o, "bolt", v3(0.36 * l, hw, -0.02 * h), Vec3::Y, 0.007);
    }
    if c.plug {
        // The cable comes out of the tongue's side, hangs and its plug is
        // parked in a holder on the coupler.
        let y0 = -0.5 * w;
        let g = v3(-0.42, y0 - 0.004, 0.0);
        boss(o, "grip", v3(g.x, y0 + 0.002, g.z), -Vec3::Y, 0.011, 0.01);
        let hold = v3(0.02, -hw - 0.03, -0.62 * h);
        o_block(
            o,
            "body",
            (hold.x - 0.018, hold.x + 0.018),
            (-hw + 0.003, -hw - 0.012),
            (-0.4 * h - 0.05, -0.3 * h),
        );
        let n = 24;
        let (p0, p3) = (g, hold - Vec3::X * 0.05);
        let (p1, p2) = (p0 + v3(0.01, -0.1, -0.04), p3 + v3(-0.16, -0.01, -0.15));
        let path: Vec<Vec3> = (0..=n)
            .map(|i| {
                let t = i as f32 / n as f32;
                let s = 1.0 - t;
                p0 * s * s * s + p1 * 3.0 * s * s * t + p2 * 3.0 * s * t * t + p3 * t * t * t
            })
            .collect();
        o.add("cable", crate::pieces_body::tube(&path, 0.0065, 10));
        turned(
            o,
            "grip",
            hold - Vec3::X * 0.056,
            Vec3::X,
            &[
                (0.0, 0.0),
                (0.009, 0.0),
                (0.012, 0.012),
                (0.018, 0.02),
                (0.0205, 0.026),
                (0.0205, 0.05),
                (0.022, 0.052),
                (0.022, 0.062),
                (0.0195, 0.064),
                (0.0195, 0.095),
                (0.0, 0.095),
            ],
        );
    }
    if c.jack {
        jack(c, o);
    }
}

/// A sidewind A-frame jack on its plate.
fn jack(c: &TrailerCoupler, o: &mut Out) {
    let x = c.jack_x as f32;
    let h = 0.5 * c.tongue[1] as f32;
    let (pl, pw) = (0.5 * c.jack_plate[0] as f32, 0.5 * c.jack_plate[1] as f32);
    let (r, ri) = (0.0286, 0.0238);
    let top = c.jack_height as f32;
    let foot = -c.jack_drop as f32;
    let hole = circle(v2(x, 0.0), r - 0.0008, 32);
    flat(
        o,
        "body",
        &rounded(
            &[
                v2(x + pl, 0.62 * pw),
                v2(x - pl, pw),
                v2(x - pl, -pw),
                v2(x + pl, -0.62 * pw),
            ],
            0.02,
        ),
        std::slice::from_ref(&hole),
        (h - 0.001, h + 0.009),
    );
    // Outer tube with its mounting flange, three bolts.
    turned(
        o,
        "jack",
        v3(x, 0.0, 0.0),
        Vec3::Z,
        &[
            (ri + 0.0004, h - 0.09),
            (r, h - 0.09),
            (r, h + 0.009),
            (r + 0.036, h + 0.0085),
            (r + 0.036, h + 0.0165),
            (r + 0.004, h + 0.017),
            (r, h + 0.021),
            (r, top - 0.05),
            (ri + 0.0004, top - 0.05),
        ],
    );
    bolt_circle(
        o,
        "bolt",
        v3(x, 0.0, h + 0.0165),
        Vec3::Z,
        r + 0.02,
        3,
        0.011,
    );
    // Inner ram down to a dished foot.
    turned(
        o,
        "jack",
        v3(x, 0.0, 0.0),
        Vec3::Z,
        &[
            (0.0, foot + 0.006),
            (ri + 0.0008, foot + 0.006),
            (ri + 0.0008, h - 0.05),
            (0.0, h - 0.05),
        ],
    );
    let fr = 0.085;
    flat(
        o,
        "jack",
        &rect(x - fr, x + fr, -fr, fr, 0.022),
        &[],
        (foot, foot + 0.007),
    );
    both_sides(o, |o| {
        let ol = [
            v2(ri - 0.001, foot + 0.0065),
            v2(ri + 0.042, foot + 0.0065),
            v2(ri + 0.038, foot + 0.014),
            v2(ri - 0.001, foot + 0.05),
        ];
        across(o, "jack", &ol, &[], (x - 0.003, x + 0.003));
    });
    // Gear head and its cap; the crank out of the side with a grip.
    turned(
        o,
        "grip",
        v3(x, 0.0, top - 0.054),
        Vec3::Z,
        &[
            (0.0, 0.0),
            (r + 0.004, 0.0),
            (r + 0.007, 0.004),
            (r + 0.007, 0.04),
            (r, 0.052),
            (0.6 * r, 0.057),
            (0.0, 0.058),
        ],
    );
    let zc = top - 0.032;
    boss(o, "jack", v3(x, r, zc), Vec3::Y, 0.013, 0.03);
    let y = r + 0.036;
    rod(
        o,
        "jack",
        &[
            v3(x, r + 0.024, zc),
            v3(x, y + 0.012, zc),
            v3(x - 0.03, y + 0.02, zc - 0.17),
            v3(x - 0.03, y + 0.075, zc - 0.17),
        ],
        0.0062,
        0.016,
    );
    turned(
        o,
        "grip",
        v3(x - 0.03, y + 0.05, zc - 0.17),
        Vec3::Y,
        &[
            (0.0, 0.0),
            (0.01, 0.0),
            (0.0135, 0.008),
            (0.0125, 0.045),
            (0.0145, 0.082),
            (0.011, 0.092),
            (0.0, 0.094),
        ],
    );
}
