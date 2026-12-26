//! Stickers and plates every machine carries: safety signs, hazard bands,
//! lift and tie-down marks, the data plate. Symbols only: no maker, model
//! or words. Each is a thin film with its symbol on it, facing +Z, the
//! symbol's top toward +Y.

use std::f32::consts::{PI, TAU};

use glam::Vec2;
use serde::{Deserialize, Serialize};

use crate::generators::Out;
use crate::kit::{band, circle, flat, rect, rounded, turned, v2, v3};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Sign {
    Warning,
    Crush,
    Hot,
    NoStep,
    Lift,
    TieDown,
    Grease,
    Fuel,
    Hazard,
    DataPlate,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Decal {
    pub sign: Sign,
    /// [width, height].
    pub size: [f64; 2],
}

impl Default for Decal {
    fn default() -> Self {
        Self {
            sign: Sign::Warning,
            size: [0.08, 0.08],
        }
    }
}

const FILM: (f32, f32) = (-0.0006, 0.0006);
const INK: (f32, f32) = (0.0002, 0.001);

pub(crate) fn decal(d: &Decal, o: &mut Out) {
    let (w, h) = (d.size[0] as f32, d.size[1] as f32);
    // Symbols are drawn in a square of side 1 about the middle.
    let s = w.min(h) * 0.86;
    let at = |x: f32, y: f32| v2(x * s, y * s);
    let ink = |o: &mut Out, ol: &[Vec2], holes: &[Vec<Vec2>]| flat(o, "ink", ol, holes, INK);
    let line = |o: &mut Out, p: &[(f32, f32)], t: f32| {
        // `band` lays its width to the left of the path: centre it.
        let p: Vec<Vec2> = p.iter().map(|q| at(q.0, q.1)).collect();
        let n = |a: Vec2, b: Vec2| (b - a).perp().normalize_or_zero();
        let mid: Vec<Vec2> = (0..p.len())
            .map(|i| {
                let m = (n(p[i.max(1) - 1], p[i.max(1)])
                    + n(p[i.min(p.len() - 2)], p[i.min(p.len() - 2) + 1]))
                .normalize_or_zero();
                p[i] - m * 0.5 * t * s
            })
            .collect();
        flat(o, "ink", &band(&mid, t * s), &[], INK);
    };
    if d.sign != Sign::DataPlate {
        let r = 0.08 * w.min(h);
        flat(
            o,
            "base",
            &rect(-0.5 * w, 0.5 * w, -0.5 * h, 0.5 * h, r),
            &[],
            FILM,
        );
    }
    let triangle = |k: f32| -> Vec<Vec2> {
        let c = v2(0.0, -0.09);
        rounded(
            &[at(0.0, 0.47), at(-0.5, -0.40), at(0.5, -0.40)].map(|p| (p - c * s) * k + c * s),
            0.05 * s * k,
        )
    };
    match d.sign {
        Sign::Warning => {
            ink(
                o,
                &triangle(1.0),
                &[
                    rounded(
                        &[
                            at(-0.05, 0.2),
                            at(-0.028, -0.13),
                            at(0.028, -0.13),
                            at(0.05, 0.2),
                        ],
                        0.015 * s,
                    ),
                    circle(at(0.0, -0.25), 0.048 * s, 16),
                ],
            );
        }
        Sign::Hot => {
            ink(o, &triangle(1.0), &[triangle(0.76)]);
            for k in -1..=1 {
                let x = 0.12 * k as f32;
                let p: Vec<(f32, f32)> = (0..=10)
                    .map(|i| {
                        let t = i as f32 / 10.0;
                        (x + 0.03 * (t * TAU).sin(), -0.26 + 0.3 * t)
                    })
                    .collect();
                line(o, &p, 0.04);
            }
        }
        Sign::Crush => {
            // A hand between two closing jaws.
            for k in [-1.0f32, 1.0] {
                ink(
                    o,
                    &rounded(
                        &[
                            at(-0.48, k * 0.34),
                            at(0.48, k * 0.34),
                            at(0.48, k * 0.46),
                            at(-0.48, k * 0.46),
                        ],
                        0.01 * s,
                    ),
                    &[],
                );
            }
            let mut hand = vec![at(-0.42, -0.13), at(-0.12, -0.17), at(0.08, -0.15)];
            for i in 0..4 {
                let y = -0.13 + 0.075 * i as f32;
                let tip = [0.3, 0.36, 0.34, 0.27][i];
                hand.extend([
                    at(tip, y - 0.024),
                    at(tip + 0.02, y),
                    at(tip, y + 0.024),
                    at(0.06, y + 0.026),
                ]);
            }
            hand.extend([
                at(-0.02, 0.15),
                at(0.05, 0.27),
                at(0.0, 0.29),
                at(-0.12, 0.17),
                at(-0.42, 0.12),
            ]);
            ink(o, &hand, &[]);
        }
        Sign::NoStep => {
            ink(
                o,
                &circle(Vec2::ZERO, 0.48 * s, 40),
                &[
                    half_disc(0.40 * s, 0.035 * s, 1.0),
                    half_disc(0.40 * s, 0.035 * s, -1.0),
                ],
            );
            // The sole of a boot under the slash.
            let sole = |c: Vec2, a: f32, b: f32| -> Vec<Vec2> {
                circle(Vec2::ZERO, 1.0, 22)
                    .into_iter()
                    .map(|p| c + v2(p.x * a, p.y * b) * s)
                    .collect()
            };
            ink(o, &sole(at(0.0, 0.1), 0.1, 0.17), &[]);
            ink(o, &sole(at(0.0, -0.2), 0.075, 0.085), &[]);
        }
        Sign::Lift => {
            // A hook: shank with its eye, the bow and the point.
            let mut p: Vec<(f32, f32)> = vec![(0.0, 0.18), (0.0, 0.05)];
            for i in 0..=14 {
                let a = 0.5 * PI - (PI * 1.45) * i as f32 / 14.0;
                p.push((0.18 * a.cos(), -0.17 + 0.2 * a.sin()));
            }
            line(o, &p, 0.1);
            ink(
                o,
                &circle(at(0.0, 0.3), 0.13 * s, 24),
                &[circle(at(0.0, 0.3), 0.06 * s, 18)],
            );
        }
        Sign::TieDown => {
            // A shackle with its pin, chain pulling down either side.
            let mut p: Vec<(f32, f32)> = vec![(-0.13, -0.08)];
            for i in 0..=12 {
                let a = PI * (1.0 - i as f32 / 12.0);
                p.push((0.13 * a.cos(), 0.16 + 0.16 * a.sin()));
            }
            p.push((0.13, -0.08));
            line(o, &p, 0.075);
            ink(
                o,
                &rounded(
                    &[
                        at(-0.26, -0.2),
                        at(0.26, -0.2),
                        at(0.26, -0.11),
                        at(-0.26, -0.11),
                    ],
                    0.02 * s,
                ),
                &[],
            );
            for k in [-1.0f32, 1.0] {
                line(o, &[(0.12 * k, -0.24), (0.36 * k, -0.45)], 0.06);
            }
        }
        Sign::Grease => {
            ink(
                o,
                &circle(at(0.0, 0.0), 0.44 * s, 36),
                &[circle(at(0.0, 0.0), 0.36 * s, 32)],
            );
            drop(o, at(0.0, -0.05), 0.15 * s);
        }
        Sign::Fuel => {
            ink(
                o,
                &rounded(
                    &[at(-0.32, -0.4), at(0.1, -0.4), at(0.1, 0.4), at(-0.32, 0.4)],
                    0.04 * s,
                ),
                &[rounded(
                    &[
                        at(-0.24, 0.1),
                        at(0.02, 0.1),
                        at(0.02, 0.31),
                        at(-0.24, 0.31),
                    ],
                    0.015 * s,
                )],
            );
            line(
                o,
                &[
                    (0.13, -0.04),
                    (0.2, -0.05),
                    (0.21, -0.26),
                    (0.27, -0.31),
                    (0.33, -0.26),
                    (0.33, 0.14),
                    (0.2, 0.3),
                ],
                0.05,
            );
        }
        Sign::Hazard => {
            // Bars at 45 degrees, cut to the film's edge.
            let (x0, x1, y0, y1) = (-0.496 * w, 0.496 * w, -0.49 * h, 0.49 * h);
            let hh = y1 - y0;
            let pitch = (0.9 * hh).max(0.02);
            let n = ((x1 - x0 + hh) / pitch) as i32 + 1;
            for i in 0..n {
                let a = x0 - hh + (i as f32 + 0.25) * pitch;
                let b = a + 0.5 * pitch;
                // The bar between lines through (a, y0) and (b, y0), rising right.
                let mut ol = vec![v2(a, y0), v2(b, y0), v2(b + hh, y1), v2(a + hh, y1)];
                ol = clip(&ol, |p| p.x - x0);
                ol = clip(&ol, |p| x1 - p.x);
                if ol.len() >= 3 && area(&ol) > 4e-6 {
                    ink(o, &ol, &[]);
                }
            }
        }
        Sign::DataPlate => {
            // A riveted metal plate with rows of stamped fields.
            let t = 0.0012;
            flat(
                o,
                "base",
                &rect(-0.5 * w, 0.5 * w, -0.5 * h, 0.5 * h, 0.04 * h),
                &[],
                (-0.0006, t),
            );
            let e = 0.07 * h;
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                turned(
                    o,
                    "base",
                    v3(x * (0.5 * w - e), y * (0.5 * h - e), t - 0.0004),
                    glam::Vec3::Z,
                    &[
                        (0.0, 0.0),
                        (0.4 * e, 0.0),
                        (0.36 * e, 0.12 * e + 0.0004),
                        (0.2 * e, 0.24 * e + 0.0004),
                        (0.0, 0.28 * e + 0.0004),
                    ],
                );
            }
            let top = 0.5 * h - 2.2 * e;
            let rows = 4;
            let step = (h - 4.0 * e) / rows as f32;
            let left = -0.5 * w + 2.2 * e;
            let wide = w - 4.4 * e;
            let z = (t - 0.0004, t + 0.0004);
            for r in 0..rows {
                // A short label, then its box to stamp the figure in.
                let y = top - (r as f32 + 0.5) * step;
                let split = [0.3, 0.38, 0.26, 0.38][r] * wide;
                let label = rect(
                    left,
                    left + split - 0.25 * step,
                    y - 0.09 * step,
                    y + 0.09 * step,
                    0.0,
                );
                flat(o, "ink", &label, &[], z);
                let ln = 0.05 * step;
                let (x0, x1, y0, y1) = (
                    left + 0.4 * wide,
                    left + wide,
                    y - 0.36 * step,
                    y + 0.36 * step,
                );
                flat(
                    o,
                    "ink",
                    &rect(x0, x1, y0, y1, 0.0),
                    &[rect(x0 + ln, x1 - ln, y0 + ln, y1 - ln, 0.0)],
                    z,
                );
            }
        }
    }
}

/// The half of a disc on one side of a slash at 45 degrees.
fn half_disc(r: f32, gap: f32, side: f32) -> Vec<Vec2> {
    let a0 = (gap / r).asin();
    let q = Vec2::from_angle(-0.25 * PI);
    (0..=20)
        .map(|i| {
            let a = a0 + (PI - 2.0 * a0) * i as f32 / 20.0;
            q.rotate(v2(r * a.cos(), side * r * a.sin()))
        })
        .collect()
}

fn drop(o: &mut Out, c: Vec2, r: f32) {
    let mut ol = vec![c + v2(0.0, 2.1 * r)];
    for i in 0..=16 {
        let a = 0.85 * PI + (PI * 1.3) * i as f32 / 16.0;
        ol.push(c + Vec2::from_angle(a) * r);
    }
    flat(o, "ink", &ol, &[], INK);
}

fn area(p: &[Vec2]) -> f32 {
    0.5 * (0..p.len())
        .map(|i| p[i].perp_dot(p[(i + 1) % p.len()]))
        .sum::<f32>()
        .abs()
}

/// The part of a convex outline where `f` is positive.
fn clip(p: &[Vec2], f: impl Fn(Vec2) -> f32) -> Vec<Vec2> {
    let mut out = Vec::new();
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        let (fa, fb) = (f(a), f(b));
        if fa >= 0.0 {
            out.push(a);
        }
        if (fa > 0.0 && fb < 0.0) || (fa < 0.0 && fb > 0.0) {
            out.push(a + (b - a) * (fa / (fa - fb)));
        }
    }
    out
}
