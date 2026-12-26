//! Ready-made pieces for a small gold wash plant: skid frame, feed hopper
//! with grizzly, trommel drum, sluice box and water pump.

use std::collections::HashMap;
use std::f32::consts::TAU;

use glam::{Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};
use vs_scene::MeshData;

use crate::generators::Out;
use crate::kit::*;
use crate::pieces_haul::o_block;

pub const DOC: &str = r#"- wash_frame: skid frame of a small trommel wash plant, origin on the ground, water and stones run toward +X: runners with towing tubes, legs, two tilted rails with four support rollers and a thrust roller for the drum, friction drive (gear motor), catch pan under the drum with a spout to the sluice, chute that throws the washed stones out to the right, spray pipe through the drum on two arches, walkway with ladder on the left, control box. drum [diameter, length] ([0.9, 2.4]), axis [x, z] ([0, 2.2] the drum's middle), tilt_deg (5 down to +X), rings (1.05 = support rings' distance from the drum's middle), width (1.9 over the runners' middles), rear (-3.2), front (2.4), walkway (true), chute (true), axle [x, tyre diameter] ([0, 0] none; e.g. [-0.53, 0.72] makes it towable: the frame then stands about 0.42 higher, on a road axle under the runners between the first two legs and four pinned corner legs, hubs for your own tyre details, each moved in from its hub anchor by 0.1 x width - 0.008 x diameter; A-frame drawbar at the hopper's end, tied together by a trailer_coupler's jack plate: without the coupler its tongue floats). Roles paint, dark, metal, cast, rubber, tread, red, lens, worn (insides of pan and chute: bare steel), rail (handrails; follows paint when left out: yellow or galvanised on most real plants). Anchors: hub_l/r, tongue (faces -X), trommel (its middle), hopper (chute lip inside the drum), sluice (under the spout), pump (deck under the hopper), spray_in, box, runner_top.
- wash_hopper: origin = its chute's lip (put it at the frame's hopper anchor): plate funnel with stiffeners, grizzly bars on top, spray pipes, four legs down to the frame. mouth [long x, wide y] ([1.45, 1.9]), rise (1.2 lip to rim), lip [width, height] ([0.4, 0.22]), leg (1.88 = lip above the runners' top: the lip's z less the frame's runner_top anchor z), leg_y (0.95), bars (9), grizzly_tilt_deg (12). For a smaller mouth keep rise at least 0.45 x its length + 0.45 and leg_y at half its width. Roles paint, inside, metal. Anchors: spray_in, rim.
- trommel: the drum, origin = its middle, axis +X; its own part that spins: rolled shell with lifters, punched screen (real holes), two support rings. diameter (0.9), length (2.4), rings (1.05), screen [x, x] ([-0.4, 0.82]; keep it over the frame's catch pan, which ends 0.2 before the rings), hole (0.045), pitch (0.078), mouth (0.68 opening at the feed end), lifters (4). Roles paint, metal (rings), screen.
- sluice: origin = the floor's middle at its head, runs toward +X falling by slope_deg (7): trough with folded flanges, punched plate at the head, matting, angle riffles, cross ties, two pairs of screw legs. length (3), width (0.9), depth (0.25), riffles (18), head_z (0.75 above the ground). Roles paint, metal, mat, dark. Anchors: tail.
- water_pump: origin = middle of its base on the deck, shaft along X: finned electric motor, coupling guard, spiral casing with flanges, base frame. size (1 = 0.95 m long). Roles paint, cast, metal, dark, red. Anchors: suction (faces -X), out_l and out_r (the valved header on its outlet, hoses leave upward).
Joining them: root = wash_frame with wash_hopper, sluice, water_pump as further details at its anchors and `hose` details for the water lines; trommel on hinge axis [0.99619, 0, -0.08716] (tilt 5), 0..360, detail rotation_deg [0, 5, 0], contact `meshes` with the frame (it rolls on the rollers)."#;

/// A folded sheet: `tris` over `v`, `t` thick on the side the triangles face,
/// edges closed.
fn sheet(o: &mut Out, role: &str, v: &[Vec3], tris: &[[usize; 3]], t: f32) {
    let mut nv = vec![Vec3::ZERO; v.len()];
    let normal = |q: &[usize; 3]| {
        (v[q[1]] - v[q[0]])
            .cross(v[q[2]] - v[q[0]])
            .normalize_or_zero()
    };
    // (Each fold once per plane, however many triangles meet there.)
    let mut seen: Vec<Vec<Vec3>> = vec![Vec::new(); v.len()];
    for q in tris {
        let n = normal(q);
        for &i in q {
            if seen[i].iter().all(|m| m.dot(n) < 0.9995) {
                seen[i].push(n);
                nv[i] += n;
            }
        }
    }
    let up: Vec<Vec3> = v
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let n = nv[i].normalize_or(Vec3::Z);
            let k = seen[i]
                .iter()
                .map(|m| m.dot(n))
                .fold(1.0f32, f32::min)
                .max(0.35);
            *p + n * (t / k)
        })
        .collect();
    let m = v.len() as u32;
    let mut mesh = MeshData::default();
    mesh.positions
        .extend(v.iter().chain(&up).map(|p| p.to_array()));
    let mut edges: HashMap<(usize, usize), i32> = HashMap::new();
    for q in tris {
        let [a, b, c] = q.map(|i| i as u32);
        mesh.indices.extend([a, c, b, a + m, b + m, c + m]);
        for k in 0..3 {
            *edges.entry((q[k], q[(k + 1) % 3])).or_default() += 1;
        }
    }
    let mut rim: Vec<(usize, usize)> = edges
        .keys()
        .filter(|(a, b)| !edges.contains_key(&(*b, *a)))
        .copied()
        .collect();
    rim.sort_unstable();
    for (a, b) in rim {
        let (a, b) = (a as u32, b as u32);
        mesh.indices.extend([a, b, b + m, a, b + m, a + m]);
    }
    mesh.normals = vec![[0.0; 3]; mesh.positions.len()];
    o.add(role, crate::pieces_under::auto_smooth(mesh, 12.0));
}

/// Quads as triangle pairs.
fn quads(q: &[[usize; 4]]) -> Vec<[usize; 3]> {
    q.iter()
        .flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]])
        .collect()
}

/// A folded trough through sections (each the same number of points, from
/// one edge down, across and up the other), seen from inside.
fn trough(o: &mut Out, role: &str, sections: &[Vec<Vec3>], t: f32) {
    let m = sections[0].len();
    let v: Vec<Vec3> = sections.iter().flatten().copied().collect();
    let mut q = Vec::new();
    for i in 0..sections.len() - 1 {
        for k in 0..m - 1 {
            q.push([
                i * m + k,
                i * m + k + 1,
                (i + 1) * m + k + 1,
                (i + 1) * m + k,
            ]);
        }
    }
    let mut tris = quads(&q);
    // Face the inside: toward the middle of the open side.
    let mid = 0.5 * (sections[0][0] + sections[0][m - 1]);
    let k = tris[2 * (m / 2 - 1).min(m - 2)];
    let n = (v[k[1]] - v[k[0]]).cross(v[k[2]] - v[k[0]]);
    if n.dot(mid - v[k[0]]) < 0.0 {
        for t in &mut tris {
            t.swap(1, 2);
        }
    }
    sheet(o, role, &v, &tris, t);
}

// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct WashFrame {
    pub drum: [f64; 2],
    pub axis: [f64; 2],
    pub tilt_deg: f64,
    pub rings: f64,
    pub width: f64,
    pub rear: f64,
    pub front: f64,
    pub walkway: bool,
    pub chute: bool,
    pub axle: [f64; 2],
}

impl Default for WashFrame {
    fn default() -> Self {
        Self {
            drum: [0.9, 2.4],
            axis: [0.0, 2.2],
            tilt_deg: 5.0,
            rings: 1.05,
            width: 1.9,
            rear: -3.2,
            front: 2.4,
            walkway: true,
            chute: true,
            axle: [0.0, 0.0],
        }
    }
}

pub const WASH_FRAME_ROLES: &[&str] = &[
    "paint", "dark", "metal", "cast", "rubber", "tread", "red", "lens", "worn", "rail",
];

/// The drum's own frame: along it, across, square off it.
struct Tilt {
    c: Vec3,
    d: Vec3,
    u: Vec3,
    q: Quat,
}

impl Tilt {
    fn at(&self, s: f32, y: f32, h: f32) -> Vec3 {
        self.c + self.d * s + Vec3::Y * y + self.u * h
    }
}

impl WashFrame {
    pub fn check(&self) -> Result<(), String> {
        within("drum diameter", self.drum[0], 0.5, 1.6)?;
        within("drum length", self.drum[1], 1.4, 6.0)?;
        within("tilt_deg", self.tilt_deg, 2.0, 9.0)?;
        within(
            "rings",
            self.rings,
            0.35 * self.drum[1],
            0.5 * self.drum[1] - 0.12,
        )?;
        let r = 0.5 * self.drum[0];
        within("width", self.width, self.drum[0] + 0.7, 3.4)?;
        if self.axle[1] > 0.0 {
            within("axle tyre diameter", self.axle[1], 0.55, 1.1)?;
            within("axle x", self.axle[0], self.rear + 1.6, self.front - 0.6)?;
        }
        within("axis z", self.axis[1], 2.6 * r + 0.95, 5.0)?;
        within(
            "rear",
            self.rear,
            -9.0,
            self.axis[0] - 0.5 * self.drum[1] - 1.0,
        )?;
        within(
            "front",
            self.front,
            self.axis[0] + 0.5 * self.drum[1] + 0.6,
            9.0,
        )
    }

    fn tilt(&self) -> Tilt {
        let q = Quat::from_rotation_y((self.tilt_deg as f32).to_radians());
        Tilt {
            c: v3(self.axis[0] as f32, 0.0, self.axis[1] as f32),
            d: q * Vec3::X,
            u: q * Vec3::Z,
            q,
        }
    }

    /// Depth of the pan's floor under the axis at its front end.
    fn sump(&self) -> f32 {
        0.5 * self.drum[0] as f32 + 0.75
    }

    /// How high the runners stand: on the axle hung under them and four
    /// corner legs, or flat on the ground without one.
    fn lift(&self) -> f32 {
        if self.axle[1] > 0.0 {
            0.5 * self.axle[1] as f32 + 0.06
        } else {
            0.0
        }
    }

    /// Hub faces' distance from the middle.
    fn hub(&self) -> f32 {
        0.5 * self.width as f32 + 0.25
    }

    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        let (ax, ar) = (self.axle[0] as f32, 0.5 * self.axle[1] as f32);
        let up = self.lift();
        let t = self.tilt();
        let l = 0.5 * self.drum[1] as f32;
        let r = 0.5 * self.drum[0] as f32;
        let spout = t.at(l + 0.16, 0.0, -self.sump());
        named(
            vec![
                ("hub_l", v3(ax, self.hub(), ar - up)),
                ("hub_r", v3(ax, -self.hub(), ar - up)),
                ("tongue", v3(self.rear as f32 - 1.05, 0.0, TOW - up)),
                ("trommel", t.c),
                ("runner_top", v3(self.rear as f32 + 0.85, 0.0, RUN)),
                ("hopper", t.at(-l + 0.09, 0.0, -0.49 * r)),
                ("sluice", v3(spout.x - 0.12, 0.0, spout.z - 0.14)),
                ("pump", v3(self.rear as f32 + 0.85, 0.0, DECK)),
                (
                    "spray_in",
                    t.at(-l - 0.12, 0.5 * self.width as f32 - 0.2, r - 0.05),
                ),
                (
                    "box",
                    v3(
                        self.axis[0] as f32 - 0.35 * l,
                        -0.5 * self.width as f32,
                        1.16,
                    ),
                ),
            ]
            .into_iter()
            .map(|(n, p)| (n, p + Vec3::Z * up))
            .collect(),
        )
    }
}

/// Runners' top and the deck on them.
const RUN: f32 = 0.2;
const DECK: f32 = 0.206;
/// Coupler's height over the ground.
const TOW: f32 = 0.43;

pub(crate) fn wash_frame(f: &WashFrame, out: &mut Out) {
    let up = f.lift();
    let mut all = Out::default();
    // (Drawn with the runners' underside at 0, the ground at -up.)
    frame_parts(f, up, &mut all);
    set(out, all, Quat::IDENTITY, Vec3::Z * up);
}

fn frame_parts(f: &WashFrame, up: f32, o: &mut Out) {
    let t = f.tilt();
    let (r, l) = (0.5 * f.drum[0] as f32, 0.5 * f.drum[1] as f32);
    let rr = r + 0.05; // support rings' outside
    let rs = f.rings as f32;
    let w = 0.5 * f.width as f32;
    let (x0, x1) = (f.rear as f32, f.front as f32);
    // ---- runners: I-beams with a bent nose and a towing tube at each end
    both_sides(o, |o| {
        o_block(
            o,
            "paint",
            (x0, x1),
            (w - 0.075, w + 0.075),
            (RUN - 0.014, RUN),
        );
        o_block(
            o,
            "paint",
            (x0 + 0.12, x1 - 0.12),
            (w - 0.075, w + 0.075),
            (0.0, 0.014),
        );
        o_block(
            o,
            "paint",
            (x0 + 0.01, x1 - 0.01),
            (w - 0.006, w + 0.006),
            (0.0135, RUN - 0.0135),
        );
        for (x, d) in [(x0, -1.0f32), (x1, 1.0)] {
            // Nose plate: bent up from the bottom flange to the top one.
            let p = [
                v2(x - d * 0.135, 0.0),
                v2(x - d * 0.12, 0.0),
                v2(x + d * 0.004, RUN - 0.04),
                v2(x + d * 0.004, RUN - 0.001),
            ];
            let b = band(&p, if d > 0.0 { 0.014 } else { -0.014 });
            side(o, "paint", &b, &[], (w - 0.0745, w + 0.0745));
        }
        // Stiffeners in the web at the legs.
        let mut x = x0 + 0.45;
        while x < x1 - 0.3 {
            for s in [-1.0f32, 1.0] {
                o_block(
                    o,
                    "paint",
                    (x - 0.005, x + 0.005),
                    sorted(w + s * 0.0055, w + s * 0.066),
                    (0.0135, RUN - 0.0135),
                );
            }
            x += 0.62;
        }
    });
    for (x, d) in [(x0, 1.0f32), (x1, -1.0)] {
        boss(
            o,
            "paint",
            v3(x + d * 0.24, -w + 0.0055, 0.1),
            Vec3::Y,
            0.057,
            2.0 * w - 0.011,
        );
    }
    // Deck between the runners under the hopper: cross channels, plate.
    let (dx0, dx1) = (x0 + 0.34, x0 + 1.36);
    for x in [dx0 + 0.1, 0.5 * (dx0 + dx1), dx1 - 0.1] {
        beam(
            o,
            "paint",
            v3(x, -w + 0.0055, 0.145),
            v3(x, w - 0.0055, 0.145),
            0.06,
            0.1,
        );
    }
    o_block(o, "tread", (dx0, dx1), (-w + 0.08, w - 0.08), (0.194, DECK));
    // ---- road axle on pedestals over the runners, A-frame to the coupler
    if f.axle[1] > 0.0 {
        let (ax, ar) = (f.axle[0] as f32, 0.5 * f.axle[1] as f32 - up);
        let hub = f.hub();
        beam(
            o,
            "dark",
            v3(ax, -hub + 0.085, ar),
            v3(ax, hub - 0.085, ar),
            0.09,
            0.09,
        );
        both_sides(o, |o| {
            // Axle seat welded under the runner, U-bolts round the beam.
            o_block(
                o,
                "paint",
                (ax - 0.12, ax + 0.12),
                (w - 0.07, w + 0.07),
                (ar + 0.044, 0.001),
            );
            for x in [ax - 0.056, ax + 0.056] {
                for y in [w - 0.045, w + 0.045] {
                    boss(o, "metal", v3(x, y, ar - 0.075), Vec3::Z, 0.008, 0.12);
                    bolt(o, "metal", v3(x, y, ar - 0.056), -Vec3::Z, 0.013);
                }
            }
            o_block(
                o,
                "dark",
                (ax - 0.075, ax + 0.075),
                (w - 0.062, w + 0.062),
                (ar - 0.056, ar - 0.0445),
            );
            // Corner legs: a sleeve on the runner's outside, the inner tube
            // pinned at height on a foot plate.
            for x in [x0 + 0.42, x1 - 0.3] {
                let y = w + 0.075 + 0.044;
                beam(o, "paint", v3(x, y, -0.02), v3(x, y, RUN + 0.3), 0.09, 0.09);
                beam(
                    o,
                    "metal",
                    v3(x, y, -up + 0.01),
                    v3(x, y, RUN + 0.36),
                    0.07,
                    0.07,
                );
                o_block(
                    o,
                    "metal",
                    (x - 0.1, x + 0.1),
                    (y - 0.1, y + 0.1),
                    (-up, -up + 0.012),
                );
                boss(
                    o,
                    "metal",
                    v3(x, y - 0.075, RUN + 0.2),
                    Vec3::Y,
                    0.011,
                    0.15,
                );
            }
            turned(
                o,
                "cast",
                v3(ax, hub - 0.09, ar),
                Vec3::Y,
                &[
                    (0.0, 0.0),
                    (0.05, 0.0),
                    (0.05, 0.02),
                    (0.115, 0.024),
                    (0.115, 0.082),
                    (0.08, 0.09),
                    (0.0, 0.09),
                ],
            );
            // Drawbar's side beam from the runner's nose to the tongue.
            let (a, b) = (v3(x0 + 0.3, w - 0.1, 0.17), v3(x0 - 0.78, 0.085, TOW - up));
            beam(o, "paint", a, b, 0.07, 0.1);
            o_block(
                o,
                "paint",
                (x0 + 0.16, x0 + 0.34),
                (w - 0.13, w - 0.004),
                (0.1, 0.19),
            );
        });
        beam(
            o,
            "paint",
            v3(x0 - 0.62, 0.0, TOW - up),
            v3(x0 - 1.05, 0.0, TOW - up),
            0.09,
            0.1,
        );
    }
    // ---- legs and the two tilted rails
    let hr = -(rr + 0.17); // rails' middle under the axis
    let (s0, s1) = (-rs - 0.24, rs + 0.4);
    both_sides(o, |o| {
        beam(o, "paint", t.at(s0, w, hr), t.at(s1, w, hr), 0.09, 0.12);
        for s in [-rs, 0.0, rs] {
            let top = t.at(s, w, hr - 0.058);
            beam(o, "paint", v3(top.x, w, RUN - 0.001), top, 0.09, 0.09);
            o_block(
                o,
                "paint",
                (top.x - 0.08, top.x + 0.08),
                (w - 0.07, w + 0.07),
                (RUN - 0.001, RUN + 0.012),
            );
            for (bx, by) in [(-1.0f32, -1.0f32), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
                bolt(
                    o,
                    "metal",
                    v3(top.x + bx * 0.062, w + by * 0.057, RUN + 0.012),
                    Vec3::Z,
                    0.012,
                );
            }
        }
        // Diagonal braces.
        for (a, b) in [(-rs, 0.0), (rs, 0.0)] {
            let foot = t.at(a, w, hr);
            let top = t.at(b, w, hr);
            let k = if a < 0.0 { 1.0 } else { -1.0 };
            beam(
                o,
                "paint",
                v3(foot.x + k * 0.04, w, RUN + 0.16),
                v3(top.x - k * 0.04, w, top.z - 0.2),
                0.045,
                0.045,
            );
        }
        // Arch posts.
        for s in [s0 + 0.05, s1 - 0.05] {
            beam(
                o,
                "paint",
                t.at(s, w, hr + 0.058),
                t.at(s, w, r + 0.16),
                0.06,
                0.06,
            );
        }
    });
    for s in [s0 + 0.05, s1 - 0.05] {
        beam(
            o,
            "paint",
            t.at(s, -w - 0.03, r + 0.188),
            t.at(s, w + 0.03, r + 0.188),
            0.06,
            0.06,
        );
    }
    // ---- support rollers
    let (rw, a) = (0.09, 36f32.to_radians());
    let (ry, rh) = ((rr + rw) * a.sin(), -(rr + rw) * a.cos());
    let bed = rh - 0.075; // top of the cross beams
    for s in [-rs, rs] {
        for k in [-0.11f32, 0.11] {
            beam(
                o,
                "paint",
                t.at(s + k, -w + 0.04, 0.5 * (bed - 0.1) + 0.5 * bed),
                t.at(s + k, w - 0.04, 0.5 * (bed - 0.1) + 0.5 * bed),
                0.07,
                0.1,
            );
        }
        for y in [-ry, ry] {
            turned(
                o,
                if s < 0.0 { "rubber" } else { "metal" },
                t.at(s - 0.055, y, rh),
                t.d,
                &[
                    (0.0, 0.0),
                    (rw - 0.012, 0.0),
                    (rw, 0.008),
                    (rw, 0.102),
                    (rw - 0.012, 0.11),
                    (0.0, 0.11),
                ],
            );
            boss(o, "metal", t.at(s - 0.17, y, rh), t.d, 0.02, 0.34);
            for k in [-0.11f32, 0.11] {
                // Pillow block: foot, housing round the shaft, two bolts.
                let mut one = Out::default();
                across(
                    &mut one,
                    "cast",
                    &lug(&[
                        (v2(0.0, 0.0), 0.042),
                        (v2(-0.05, -0.066), 0.009),
                        (v2(0.05, -0.066), 0.009),
                    ]),
                    &[],
                    (-0.018, 0.018),
                );
                o_block(
                    &mut one,
                    "cast",
                    (-0.026, 0.026),
                    (-0.088, 0.088),
                    (-0.0755, -0.058),
                );
                for y in [-0.074f32, 0.074] {
                    bolt(&mut one, "metal", v3(0.0, y, -0.058), Vec3::Z, 0.012);
                }
                boss(&mut one, "metal", v3(0.0, 0.0, 0.04), Vec3::Z, 0.005, 0.014);
                set(o, one, t.q, t.at(s + k, y, rh));
            }
        }
    }
    // Thrust roller against the lower ring's face: it carries the drum's
    // slide down the tilt.
    let (ts, th) = (rs + 0.041 + 0.05, -rr - 0.012);
    boss(o, "metal", t.at(ts, 0.0, th), t.u, 0.05, 0.05);
    boss(
        o,
        "metal",
        t.at(ts, 0.0, bed - 0.002),
        t.u,
        0.018,
        th - bed + 0.004,
    );
    {
        let mut one = Out::default();
        o_block(
            &mut one,
            "cast",
            (-0.05, 0.05),
            (-0.05, 0.05),
            (-0.002, 0.03),
        );
        set(o, one, t.q, t.at(ts, 0.0, bed));
    }
    // ---- drive: gear motor on the right upper roller's shaft
    {
        let mut one = Out::default();
        // Stand: plate off the cross beam.
        o_block(
            &mut one,
            "paint",
            (-0.3, -0.1),
            (-0.13, 0.13),
            (-0.083, -0.071),
        );
        o_block(
            &mut one,
            "paint",
            (-0.3, -0.144),
            (-0.12, 0.12),
            (-0.1, -0.082),
        );
        moulded(
            &mut one,
            "cast",
            &[
                st(-0.28, 0.0, 0.0, 0.15, 0.15, 0.03),
                st(-0.265, 0.0, 0.0, 0.17, 0.17, 0.035),
                st(-0.185, 0.0, 0.0, 0.17, 0.17, 0.035),
                st(-0.17, 0.0, 0.0, 0.15, 0.15, 0.03),
            ],
            0.008,
        );
        for (x, y) in [
            (-0.26f32, -0.1f32),
            (-0.26, 0.1),
            (-0.19, -0.1),
            (-0.19, 0.1),
        ] {
            o_block(
                &mut one,
                "cast",
                (x - 0.02, x + 0.02),
                (y - 0.024, y + 0.024),
                (-0.0715, -0.056),
            );
            bolt(&mut one, "metal", v3(x, y, -0.056), Vec3::Z, 0.01);
        }
        motor(&mut one, v3(-0.225, -0.083, 0.0), -Vec3::Y, 0.074, 0.27);
        set(o, one, t.q, t.at(-rs, -ry, rh));
    }
    // ---- catch pan under the drum, spout at its front
    let (pa, pb) = (-rs + 0.2, rs - 0.2);
    let yp = (r + 0.13).min(w - 0.12);
    let (ht, hk): (f32, f32) = (0.02, -0.62 * r - 0.05);
    let yf = 0.62 * yp;
    let sump = f.sump();
    let floor = |s: f32| -(sump - 0.36 * (pb - s) / (pb - pa));
    let sect = |s: f32, top: f32| -> Vec<Vec3> {
        let fl = floor(s);
        let k = hk.max(top - 2.0);
        vec![
            t.at(s, yp, ht.min(top)),
            t.at(s, yp, k),
            t.at(s, yf, fl),
            t.at(s, -yf, fl),
            t.at(s, -yp, k),
            t.at(s, -yp, ht.min(top)),
        ]
    };
    trough(
        o,
        "paint",
        &[sect(pa, 1.0), sect(0.5 * (pa + pb), 1.0), sect(pb, 1.0)],
        0.006,
    );
    // (Wet gravel keeps the inside bare: a liner on each face.)
    let inside = sect(pa, 1.0);
    let far = sect(pb, 1.0);
    for k in 0..5 {
        for q in [
            [inside[k], inside[k + 1], far[k + 1]],
            [inside[k], far[k + 1], far[k]],
        ] {
            let m = (q[0] + q[1] + q[2]) / 3.0;
            let n = (q[1] - q[0]).cross(q[2] - q[0]).normalize();
            let axis = t.at(0.5 * (pa + pb), 0.0, 0.0);
            let turn = n.dot(axis - m) < 0.0;
            let n = if turn { -n } else { n };
            let p: Vec<Vec3> = q.iter().map(|p| m + (*p - m) * 0.98 + n * 0.0057).collect();
            let tri = if turn { [0, 2, 1] } else { [0, 1, 2] };
            sheet(o, "worn", &p, &[tri], 0.0025);
        }
    }
    // Rolled splash hoods from the pan's rim up round the drum; the slot on
    // top is where the spray arches hang.
    for y in [-1.0f32, 1.0] {
        let mut one = Out::default();
        let k = 14;
        let end = 66f32.to_radians();
        let mut p = vec![
            v2(y * (yp + 0.004), ht - 0.03),
            v2(y * (yp + 0.004), ht + 0.02),
        ];
        let (cy, ry) = (0.0, yp + 0.004);
        for i in 1..=k {
            let a = end * i as f32 / k as f32;
            p.push(v2(y * (cy + ry * a.cos()), ht + 0.02 + ry * a.sin()));
        }
        // A rolled edge along the top.
        let (e, d) = (p[p.len() - 1], v2(y * end.cos(), end.sin()));
        p.push(e + d * 0.02);
        let b = band(&p, if y > 0.0 { -0.004 } else { 0.004 });
        across(&mut one, "paint", &b, &[], (pa + 0.02, pb - 0.02));
        let _ = b;
        for x in [pa + 0.05, 0.5 * (pa + pb), pb - 0.05] {
            let q: Vec<Vec2> = p[1..p.len() - 1]
                .iter()
                .map(|c| {
                    let n = (*c - v2(0.0, ht + 0.02)).normalize();
                    *c + n * 0.0035
                })
                .collect();
            let b = band(&q, if y > 0.0 { -0.02 } else { 0.02 });
            across(&mut one, "paint", &b, &[], (x - 0.004, x + 0.004));
        }
        for i in 0..6 {
            let x = pa + 0.14 + (pb - pa - 0.28) * i as f32 / 5.0;
            bolt(
                &mut one,
                "metal",
                v3(x, y * (yp + 0.0075), ht + 0.012),
                Vec3::Y * y,
                0.011,
            );
        }
        set(o, one, t.q, t.c);
    }
    // Ends: notched round the drum, the front one open over the spout.
    let cut = r + 0.035;
    let arc = |up: bool| -> Vec<Vec2> {
        let a0 = (ht / cut).asin();
        let n = 28;
        let mut p: Vec<Vec2> = (0..=n)
            .map(|i| {
                let a = a0 - (std::f32::consts::PI + 2.0 * a0) * i as f32 / n as f32;
                Vec2::from_angle(a) * cut
            })
            .collect();
        if !up {
            p.reverse();
        }
        p
    };
    let lip = 0.2; // spout's opening
    for (s, open) in [(pa, false), (pb, true)] {
        let fl = floor(s) + if open { lip } else { 0.004 };
        // Half width of the pan at that depth.
        let half = yf + (yp - yf) * ((fl - floor(s)) / (hk - floor(s))).clamp(0.0, 1.0);
        let mut p = arc(false);
        p.push(v2(yp - 0.007, ht));
        p.push(v2(yp - 0.007, hk));
        p.push(v2(half - 0.008, fl));
        p.push(v2(-half + 0.008, fl));
        p.push(v2(-yp + 0.007, hk));
        p.push(v2(-yp + 0.007, ht));
        let mut one = Out::default();
        across(&mut one, "paint", &p, &[], (-0.003, 0.003));
        set(
            o,
            one,
            t.q,
            t.at(s + if open { -0.004 } else { 0.004 }, 0.0, 0.0),
        );
    }
    let hl = yf + (yp - yf) * (lip / (hk - floor(pb)));
    let sp = |s: f32, k: f32| -> Vec<Vec3> {
        let fl = floor(pb) - (s - pb) * 0.05;
        let (a, b) = (hl * k, yf * k);
        vec![
            t.at(s, a, floor(pb) + lip),
            t.at(s, b, fl),
            t.at(s, -b, fl),
            t.at(s, -a, floor(pb) + lip),
        ]
    };
    trough(
        o,
        "paint",
        &[sp(pb - 0.002, 0.985), sp(l + 0.16, 0.9)],
        0.006,
    );
    both_sides(o, |o| {
        // Rim angle on the pan and its hangers to the rails.
        beam(
            o,
            "paint",
            t.at(pa - 0.01, yp + 0.012, ht - 0.01),
            t.at(pb + 0.01, yp + 0.012, ht - 0.01),
            0.03,
            0.04,
        );
        for s in [pa + 0.12, pb - 0.12] {
            beam(
                o,
                "paint",
                t.at(s, yp + 0.02, hr + 0.02),
                t.at(s, w - 0.043, hr + 0.02),
                0.06,
                0.05,
            );
            let mut one = Out::default();
            o_block(
                &mut one,
                "paint",
                (-0.05, 0.05),
                (yp - 0.002, yp + 0.026),
                (hr - 0.05, hk + 0.09),
            );
            set(o, one, t.q, t.at(s, 0.0, 0.0));
        }
        // Ribs on the pan's side.
        for i in 0..4 {
            let s = pa + (pb - pa) * (i as f32 + 0.5) / 4.0;
            if (s - pa - 0.12).abs() > 0.1 && (s - pb + 0.12).abs() > 0.1 {
                let mut one = Out::default();
                o_block(
                    &mut one,
                    "paint",
                    (-0.004, 0.004),
                    (yp - 0.001, yp + 0.034),
                    (hk, ht - 0.03),
                );
                set(o, one, t.q, t.at(s, 0.0, 0.0));
            }
        }
    });
    // ---- spray pipe through the drum, hung from both arches
    let hp = 0.44 * r;
    let (si, yi, hi) = (-l - 0.12, w - 0.2, r + 0.188);
    rod(
        o,
        "metal",
        &[
            t.at(si, yi, r - 0.05),
            t.at(si, yi, hi),
            t.at(si, 0.0, hi),
            t.at(si, 0.0, hp),
            t.at(s1 + 0.02, 0.0, hp),
        ],
        0.03,
        0.1,
    );
    for y in [0.2, yi - 0.14] {
        // Clamps on the rear arch.
        let mut one = Out::default();
        o_block(
            &mut one,
            "metal",
            (si + 0.027, s0 + 0.021),
            (y - 0.02, y + 0.02),
            (hi - 0.02, hi + 0.02),
        );
        collar(
            &mut one,
            "metal",
            v3(si, y - 0.02, hi),
            Vec3::Y,
            (0.038, 0.0295),
            0.04,
        );
        set(o, one, t.q, t.c);
    }
    boss(o, "metal", t.at(s1 + 0.018, 0.0, hp), t.d, 0.036, 0.024);
    collar(
        o,
        "metal",
        t.at(si, yi, r - 0.05),
        t.u,
        (0.036, 0.0295),
        0.05,
    );
    for s in [s0 + 0.05, s1 - 0.05] {
        beam(
            o,
            "paint",
            t.at(s, 0.0, hp + 0.032),
            t.at(s, 0.0, r + 0.16),
            0.05,
            0.012,
        );
        collar(
            o,
            "metal",
            t.at(s - 0.02, 0.0, hp),
            t.d,
            (0.037, 0.0295),
            0.04,
        );
    }
    let n = ((2.0 * l - 0.5) / 0.2) as usize;
    for i in 0..n {
        let p = t.at(-l + 0.3 + 0.2 * i as f32, 0.0, hp - 0.028);
        turned(
            o,
            "metal",
            p,
            -t.u,
            &[
                (0.0, 0.0),
                (0.015, 0.0),
                (0.015, 0.022),
                (0.026, 0.026),
                (0.026, 0.046),
                (0.02, 0.05),
                (0.012, 0.068),
                (0.0, 0.068),
            ],
        );
    }
    // ---- stone chute to the right
    if f.chute {
        let xa = t.at(l, 0.0, 0.0).x + 0.05;
        let xb = (xa + 0.5).min(x1 - 0.05);
        let top = t.at(l, 0.0, -r).z - 0.045;
        let (ya, yb) = (r + 0.05, -w - 0.5);
        let k = 0.4;
        let cs = |y: f32, wall: f32| -> Vec<Vec3> {
            let z = top - (ya - y) * k;
            vec![
                v3(xa, y, z + wall),
                v3(xa, y, z),
                v3(xb, y, z),
                v3(xb, y, z + wall),
            ]
        };
        trough(
            o,
            "paint",
            &[
                cs(ya, 0.13),
                cs(0.1, 0.13),
                cs(-0.3, 0.13),
                cs(-w + 0.2, 0.13),
                cs(yb, 0.12),
            ],
            0.008,
        );
        let bare = |y: f32| -> Vec<Vec3> {
            let z = top - (ya - y) * k + 0.0085;
            vec![
                v3(xa + 0.0085, y, z + 0.09),
                v3(xa + 0.0085, y, z),
                v3(xb - 0.0085, y, z),
                v3(xb - 0.0085, y, z + 0.09),
            ]
        };
        trough(o, "worn", &[bare(ya - 0.02), bare(yb + 0.012)], 0.0025);
        // Closing plate at the high end, splash wall opposite the drum.
        o_block(
            o,
            "paint",
            (xa, xb),
            (ya - 0.004, ya + 0.004),
            (top - 0.001, top + 0.3),
        );
        across(
            o,
            "paint",
            &[
                v2(ya - 0.003, top + 0.12),
                v2(ya - 0.003, top + 0.42),
                v2(-r - 0.05, top + 0.42),
                v2(-r - 0.05, top - (ya + r + 0.05) * k + 0.12),
            ],
            &[],
            (xb - 0.0005, xb + 0.0055),
        );
        beam(
            o,
            "paint",
            v3(xb + 0.02, ya - 0.003, top + 0.405),
            v3(xb + 0.02, -r - 0.05, top + 0.405),
            0.03,
            0.03,
        );
        for y in [0.3 * r, -0.55 * r] {
            o_block(
                o,
                "paint",
                (xb + 0.005, xb + 0.035),
                (y - 0.004, y + 0.004),
                (top - (ya - y) * k + 0.14, top + 0.391),
            );
        }
        // Bracket off the left rail's end, legs on the right runner.
        let e = t.at(s1 - 0.14, w, hr + 0.05);
        beam(o, "paint", e, v3(e.x, w, top + 0.2), 0.05, 0.05);
        beam(
            o,
            "paint",
            v3(e.x, w, top + 0.18),
            v3(e.x, ya + 0.003, top + 0.18),
            0.05,
            0.05,
        );
        for x in [xa + 0.05, xb - 0.05] {
            let z = top - (ya + w) * k;
            beam(
                o,
                "paint",
                v3(x, -w, RUN - 0.001),
                v3(x, -w, z + 0.004),
                0.05,
                0.05,
            );
        }
    }
    // ---- walkway on the left
    if f.walkway {
        let z = 1.15;
        let (wa, wb) = (t.at(-rs, 0.0, 0.0).x - 0.1, t.at(rs, 0.0, 0.0).x + 0.05);
        let (ya, yb) = (w + 0.06, w + 0.66);
        o_block(o, "tread", (wa, wb), (ya, yb), (z, z + 0.006));
        for y in [ya + 0.03, yb - 0.03] {
            beam(
                o,
                "paint",
                v3(wa, y, z - 0.04),
                v3(wb, y, z - 0.04),
                0.05,
                0.081,
            );
        }
        for s in [-rs, 0.0, rs] {
            let x = t.at(s, 0.0, 0.0).x + t.at(0.0, 0.0, hr).x - t.c.x;
            beam(
                o,
                "paint",
                v3(x, w + 0.043, z - 0.11),
                v3(x, yb - 0.01, z - 0.11),
                0.05,
                0.062,
            );
            beam(
                o,
                "paint",
                v3(x, w + 0.043, z - 0.52),
                v3(x, yb - 0.12, z - 0.135),
                0.04,
                0.04,
            );
        }
        // Kick plate and rail: posts, top and knee rail, open at the ladder.
        o_block(
            o,
            "paint",
            (wa, wb),
            (yb - 0.006, yb + 0.002),
            (z + 0.001, z + 0.1),
        );
        let n = 3;
        for i in 0..=n {
            let x = wa + 0.05 + (wb - wa - 0.1) * i as f32 / n as f32;
            rod(
                o,
                "rail",
                &[v3(x, yb - 0.026, z + 0.002), v3(x, yb - 0.026, z + 1.03)],
                0.02,
                0.0,
            );
            collar(
                o,
                "rail",
                v3(x, yb - 0.026, z + 0.005),
                Vec3::Z,
                (0.034, 0.0195),
                0.01,
            );
        }
        rod(
            o,
            "rail",
            &[
                v3(wa + 0.05, ya + 0.05, z + 1.03),
                v3(wa + 0.05, yb - 0.026, z + 1.03),
                v3(wb - 0.04, yb - 0.026, z + 1.03),
            ],
            0.02,
            0.07,
        );
        // Knee rail, welded in between the posts.
        let px = |i: usize| wa + 0.05 + (wb - wa - 0.1) * i as f32 / n as f32;
        for i in 0..n {
            let y = yb - 0.026;
            boss(
                o,
                "rail",
                v3(px(i) + 0.018, y, z + 0.52),
                Vec3::X,
                0.017,
                px(i + 1) - px(i) - 0.036,
            );
        }
        boss(
            o,
            "rail",
            v3(wa + 0.05, ya + 0.068, z + 0.52),
            Vec3::Y,
            0.017,
            yb - ya - 0.112,
        );
        rod(
            o,
            "rail",
            &[
                v3(wa + 0.05, ya + 0.05, z + 0.002),
                v3(wa + 0.05, ya + 0.05, z + 1.05),
            ],
            0.02,
            0.0,
        );
        // The drum's side: guard rail with mesh on the lower half.
        let yi = ya + 0.03;
        for i in 1..=n {
            rod(
                o,
                "rail",
                &[v3(px(i), yi, z + 0.002), v3(px(i), yi, z + 1.03)],
                0.018,
                0.0,
            );
        }
        for h in [0.52f32, 1.03] {
            rod(
                o,
                "rail",
                &[v3(wa + 0.05, yi, z + h), v3(px(n), yi, z + h)],
                0.017,
                0.0,
            );
        }
        let m = ((px(n) - wa - 0.05) / 0.06) as usize;
        for i in 1..m {
            let x = wa + 0.05 + (px(n) - wa - 0.05) * i as f32 / m as f32;
            if (0..=n).any(|k| (px(k) - x).abs() < 0.025) {
                continue;
            }
            rod(
                o,
                "metal",
                &[v3(x, yi, z + 0.004), v3(x, yi, z + 0.52)],
                0.0035,
                0.0,
            );
        }
        // Ladder at the front end.
        for y in [ya + 0.09, yb - 0.09] {
            beam(
                o,
                "paint",
                v3(wb + 0.34, y, 0.02 - up),
                v3(wb + 0.025, y, z - 0.03),
                0.02,
                0.06,
            );
            rod(
                o,
                "rail",
                &[
                    v3(wb + 0.21, y, 0.5 * z + 0.06),
                    v3(wb + 0.14, y, z + 0.55),
                    v3(wb - 0.04, y, z + 0.9),
                    v3(wb - 0.04, y, z + 0.002),
                ],
                0.016,
                0.09,
            );
        }
        for i in 0..4 {
            let k = (i as f32 + 0.75) / 4.4;
            let x = wb + 0.34 - 0.315 * k;
            let zz = 0.02 + (z - 0.05) * k;
            o_block(
                o,
                "tread",
                (x - 0.05, x + 0.05),
                (ya + 0.098, yb - 0.098),
                (zz - 0.012, zz + 0.012),
            );
        }
    }
    // ---- control box on the right side's middle leg
    let b = f
        .anchors()
        .iter()
        .find(|a| a.0 == "box")
        .map(|a| a.1)
        .unwrap_or_default();
    let (bx, by, bz) = (b[0] as f32, b[1] as f32 - 0.18, b[2] as f32);
    let lx = t.at(0.0, 0.0, hr).x;
    for z in [bz - 0.16, bz + 0.16] {
        beam(
            o,
            "paint",
            v3(bx - 0.1, -w - 0.057, z),
            v3(lx + 0.04, -w - 0.057, z),
            0.026,
            0.04,
        );
    }
    let mut one = Out::default();
    moulded(
        &mut one,
        "paint",
        &[
            st(-0.17, 0.0, 0.0, 0.2, 0.52, 0.02),
            st(-0.164, 0.0, 0.0, 0.212, 0.532, 0.024),
            st(0.164, 0.0, 0.0, 0.212, 0.532, 0.024),
            st(0.17, 0.0, 0.0, 0.2, 0.52, 0.02),
        ],
        0.004,
    );
    door(
        &mut one,
        ("paint", "dark", "metal"),
        v3(0.0, -0.105, 0.0),
        -Vec3::Y,
        (0.29, 0.46),
        1.0,
    );
    boss(
        &mut one,
        "metal",
        v3(0.075, -0.115, 0.15),
        -Vec3::Y,
        0.022,
        0.012,
    );
    boss(
        &mut one,
        "red",
        v3(0.075, -0.126, 0.15),
        -Vec3::Y,
        0.019,
        0.02,
    );
    for (i, m) in ["lens", "dark"].into_iter().enumerate() {
        boss(
            &mut one,
            m,
            v3(0.01 - 0.055 * i as f32, -0.115, 0.15),
            -Vec3::Y,
            0.013,
            0.012,
        );
    }
    set(o, one, Quat::IDENTITY, v3(bx, by + 0.004, bz));
    // Cable to the drum's gear motor: out of the box's end, back along the
    // legs, in over the beam to the terminal box.
    let p0 = t.at(-rs - 0.245, -ry - 0.193, rh + 0.08);
    let xc = p0.x - 0.12;
    let zc = bz + 0.1;
    rod(
        o,
        "dark",
        &[
            v3(bx - 0.165, by, zc),
            v3(xc, by, zc),
            v3(xc, p0.y, zc),
            v3(xc, p0.y, p0.z),
            p0,
        ],
        0.011,
        0.09,
    );
    boss(o, "metal", v3(bx - 0.168, by, zc), -Vec3::X, 0.019, 0.03);
    let leg = t.at(-rs, 0.0, hr - 0.058).x;
    o_block(
        o,
        "dark",
        (leg - 0.012, leg + 0.012),
        (by - 0.016, -w - 0.043),
        (zc - 0.017, zc + 0.004),
    );
    // Cable to the pump's motor: down to the runner, along its flange, over
    // it and across the deck.
    let xp = x0 + 0.85 + 0.19;
    let yr = -w - 0.087;
    rod(
        o,
        "dark",
        &[
            v3(bx - 0.08, by, bz - 0.262),
            v3(bx - 0.08, by, bz - 0.5),
            v3(bx - 0.08, yr, bz - 0.7),
            v3(bx - 0.08, yr, 0.11),
            v3(xp, yr, 0.11),
            v3(xp, yr, RUN + 0.075),
            v3(xp, -w + 0.16, RUN + 0.075),
            v3(xp, -w + 0.26, DECK + 0.0125),
            v3(xp, -0.24, DECK + 0.0125),
            v3(xp, -0.24, DECK + 0.345),
            v3(xp, -0.038, DECK + 0.345),
        ],
        0.0125,
        0.07,
    );
    boss(
        o,
        "metal",
        v3(bx - 0.08, by, bz - 0.258),
        -Vec3::Z,
        0.021,
        0.03,
    );
}

/// Finned electric motor from its flange at `p` along `n`, body radius `r`,
/// `l` long, with terminal box and fan cowl.
fn motor(o: &mut Out, p: Vec3, n: Vec3, r: f32, l: f32) {
    let mut one = Out::default();
    turned(
        &mut one,
        "cast",
        Vec3::ZERO,
        Vec3::X,
        &[
            (0.0, 0.0),
            (1.12 * r, 0.0),
            (1.12 * r, 0.05 * l),
            (0.86 * r, 0.1 * l),
            (0.86 * r, 0.74 * l),
            (0.0, 0.74 * l),
        ],
    );
    turned(
        &mut one,
        "dark",
        v3(0.735 * l, 0.0, 0.0),
        Vec3::X,
        &[
            (0.0, 0.0),
            (1.0 * r, 0.0),
            (1.0 * r, 0.19 * l),
            (0.88 * r, 0.255 * l),
            (0.4 * r, 0.262 * l),
            (0.0, 0.262 * l),
        ],
    );
    let k = 26;
    for i in 0..k {
        let a = TAU * (i as f32 + 0.5) / k as f32;
        if a.cos() > 0.88 {
            continue; // the terminal box stands here
        }
        let mut fin = Out::default();
        o_block(
            &mut fin,
            "cast",
            (0.12 * l, 0.71 * l),
            (-0.02 * r, 0.02 * r),
            (0.84 * r, 1.03 * r),
        );
        set(&mut one, fin, Quat::from_rotation_x(a), Vec3::ZERO);
    }
    bolt_circle(
        &mut one,
        "metal",
        v3(0.05 * l, 0.0, 0.0),
        Vec3::X,
        0.98 * r,
        4,
        0.11 * r,
    );
    // Terminal box on top.
    o_block(
        &mut one,
        "cast",
        (0.26 * l, 0.56 * l),
        (-0.4 * r, 0.4 * r),
        (0.8 * r, 1.42 * r),
    );
    o_block(
        &mut one,
        "cast",
        (0.245 * l, 0.575 * l),
        (-0.44 * r, 0.44 * r),
        (1.415 * r, 1.5 * r),
    );
    set(o, one, Quat::from_rotation_arc(Vec3::X, n), p);
}

// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct WashHopper {
    pub mouth: [f64; 2],
    pub rise: f64,
    pub lip: [f64; 2],
    pub leg: f64,
    pub leg_y: f64,
    pub bars: usize,
    pub grizzly_tilt_deg: f64,
}

impl Default for WashHopper {
    fn default() -> Self {
        Self {
            mouth: [1.45, 1.9],
            rise: 1.2,
            lip: [0.4, 0.22],
            leg: 1.88,
            leg_y: 0.95,
            bars: 9,
            grizzly_tilt_deg: 12.0,
        }
    }
}

pub const WASH_HOPPER_ROLES: &[&str] = &["paint", "inside", "metal"];

impl WashHopper {
    pub fn check(&self) -> Result<(), String> {
        within("mouth long", self.mouth[0], 0.8, 4.0)?;
        within("mouth wide", self.mouth[1], 0.8, 4.0)?;
        within("rise", self.rise, 0.45 * self.mouth[0] + 0.3, 3.0)?;
        within("lip width", self.lip[0], 0.2, 0.6 * self.mouth[1])?;
        within("lip height", self.lip[1], 0.1, 0.6)?;
        within("leg", self.leg, 0.3, 5.0)?;
        within(
            "leg_y",
            self.leg_y,
            0.5 * self.mouth[1] - 0.02,
            0.5 * self.mouth[1] + 0.1,
        )?;
        count("bars", self.bars, 3, 24)?;
        within("grizzly_tilt_deg", self.grizzly_tilt_deg, 0.0, 30.0)
    }

    /// Rock dropped on the grizzly beats the paint off it and the rim, less
    /// and less down the walls.
    pub(crate) fn rub(&self) -> vs_scene::Rub {
        let (a, _) = self.xs();
        vs_scene::Rub {
            node: 0,
            // (Far off along X, so that the wear is even across it.)
            origin: [a - 14.0, 0.0, self.rise as f32 + 0.02],
            along: [0.0, 0.0, 1.0],
            up: [1.0, 0.0, 0.0],
            reach: 0.4,
            height: 22.0,
            bed: None,
            hollow: None,
        }
    }

    /// Mouth's rear and front x (lip at 0).
    fn xs(&self) -> (f32, f32) {
        let f = -0.62;
        (f - self.mouth[0] as f32, f)
    }

    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        let (a, b) = self.xs();
        let z = self.rise as f32;
        named(vec![
            ("spray_in", v3(a - 0.1, 0.0, z - 0.16)),
            ("rim", v3(0.5 * (a + b), 0.0, z)),
        ])
    }
}

pub(crate) fn wash_hopper(h: &WashHopper, o: &mut Out) {
    let (xa, xb) = h.xs();
    let (w, z) = (0.5 * h.mouth[1] as f32, h.rise as f32);
    let (lw, lh) = (0.5 * h.lip[0] as f32, h.lip[1] as f32);
    // Floor falls from the back's foot to the lip.
    let k = 24f32.to_radians().tan();
    let xt = -0.4; // throat
    let xf = xa + 0.24 * h.mouth[0] as f32;
    let fl = |x: f32| -x * k;
    let v = [
        v3(xa, w, z),             // 0
        v3(xb, w, z),             // 1
        v3(xb, -w, z),            // 2
        v3(xa, -w, z),            // 3
        v3(xf, lw, fl(xf)),       // 4
        v3(xf, -lw, fl(xf)),      // 5
        v3(xt, lw, fl(xt)),       // 6
        v3(xt, -lw, fl(xt)),      // 7
        v3(xt, lw, fl(xt) + lh),  // 8
        v3(xt, -lw, fl(xt) + lh), // 9
    ];
    let tris = [
        [0, 3, 5],
        [0, 5, 4], // back
        [4, 5, 7],
        [4, 7, 6], // floor
        [0, 4, 6],
        [0, 6, 1],
        [1, 6, 8], // left
        [3, 7, 5],
        [3, 2, 7],
        [2, 9, 7], // right
        [1, 8, 9],
        [1, 9, 2], // front
    ];
    // (Faces look into the hopper.)
    let c = v3(0.5 * (xa + xb), 0.0, z);
    let tris: Vec<[usize; 3]> = tris
        .iter()
        .map(|q| {
            let n = (v[q[1]] - v[q[0]]).cross(v[q[2]] - v[q[0]]);
            if n.dot(c - v[q[0]]) < 0.0 {
                [q[0], q[2], q[1]]
            } else {
                *q
            }
        })
        .collect();
    sheet(o, "paint", &v, &tris, 0.008);
    // Bare inside: worn plates on every face, a finger in from the folds.
    for q in &tris {
        let p = q.map(|i| v[i]);
        let m = (p[0] + p[1] + p[2]) / 3.0;
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize();
        // (Slivers by the throat stay as they are.)
        let r = p.iter().map(|x| m.distance(*x)).fold(0.0f32, f32::max);
        let area = 0.5 * (p[1] - p[0]).cross(p[2] - p[0]).length();
        if area < 0.1 * r * r {
            continue;
        }
        let p: Vec<Vec3> = p
            .iter()
            .map(|x| m + (*x - m) * 0.985 + n * 0.0077)
            .collect();
        sheet(o, "inside", &p, &[[0, 1, 2]], 0.003);
    }
    // Chute from the throat to the lip.
    let cs = |x: f32, k2: f32| -> Vec<Vec3> {
        vec![
            v3(x, lw * k2, fl(x) + lh * 0.9),
            v3(x, lw * k2, fl(x)),
            v3(x, -lw * k2, fl(x)),
            v3(x, -lw * k2, fl(x) + lh * 0.9),
        ]
    };
    trough(o, "paint", &[cs(xt - 0.004, 1.0), cs(0.0, 0.95)], 0.008);
    let bare = |x: f32, k2: f32| -> Vec<Vec3> {
        let y = lw * k2 - 0.0088;
        vec![
            v3(x, y, fl(x) + lh * 0.84),
            v3(x, y, fl(x) + 0.0088),
            v3(x, -y, fl(x) + 0.0088),
            v3(x, -y, fl(x) + lh * 0.84),
        ]
    };
    trough(
        o,
        "inside",
        &[bare(xt + 0.03, 1.0), bare(-0.012, 0.95)],
        0.0025,
    );
    // Rim: square tube round the mouth.
    let e = 0.032;
    for (a, b) in [
        (v3(xa - e, -w - 2.0 * e, z), v3(xa - e, w + 2.0 * e, z)),
        (v3(xb + e, -w - 2.0 * e, z), v3(xb + e, w + 2.0 * e, z)),
        (v3(xa - 0.002, w + e, z), v3(xb + 0.002, w + e, z)),
        (v3(xa - 0.002, -w - e, z), v3(xb + 0.002, -w - e, z)),
    ] {
        beam(o, "paint", a, b, 0.07, 0.07);
    }
    // Stiffeners down the sides, back and front.
    let rib = |o: &mut Out, a: Vec3, b: Vec3, out: Vec3| {
        let d = (b - a).normalize();
        let n = (out - d * out.dot(d)).normalize();
        let s = d.cross(n) * 0.005;
        let q = [a - n * 0.002, b - n * 0.002, b + n * 0.02, a + n * 0.055];
        let ring = |s: Vec3| -> Vec<Vec3> { q.iter().map(|p| *p + s).collect() };
        o.add("paint", skin(&[ring(-s), ring(s)]));
    };
    both_sides(o, |o| {
        let g = |t: f32| v[0].lerp(v[1], t);
        rib(
            o,
            g(0.02).lerp(v[4], 0.05),
            g(0.02).lerp(v[4], 0.95),
            v3(0.0, 1.0, -1.0),
        );
        // (Along the fold from the rear corner to the throat, then the front.)
        rib(
            o,
            v[0].lerp(v[6], 0.12),
            v[0].lerp(v[6], 0.96),
            v3(0.0, 1.0, -1.0),
        );
        rib(
            o,
            v[1].lerp(v[6], 0.08),
            v[1].lerp(v[6], 0.95),
            v3(0.0, 1.0, -0.6),
        );
    });
    for s in [-0.33f32, 0.33] {
        let a = v3(xa, s * 1.6 * w, z);
        rib(
            o,
            a.lerp(v3(xf, s * 1.6 * lw, fl(xf)), 0.06),
            a.lerp(v3(xf, s * 1.6 * lw, fl(xf)), 0.96),
            v3(-1.0, 0.0, -0.6),
        );
    }
    // ---- legs
    let g = -(h.leg as f32);
    let ly = h.leg_y as f32;
    both_sides(o, |o| {
        for x in [xa + 0.03, xb - 0.06] {
            let y = ly + 0.032;
            beam(
                o,
                "paint",
                v3(x, y, g - 0.001),
                v3(x, y, z - 0.033),
                0.08,
                0.08,
            );
            o_block(
                o,
                "paint",
                (x - 0.07, x + 0.07),
                (ly - 0.07, ly + 0.074),
                (g - 0.001, g + 0.012),
            );
            for (bx, by) in [(-1.0f32, -0.052f32), (1.0, -0.052)] {
                bolt(
                    o,
                    "metal",
                    v3(x + bx * 0.052, ly + by, g + 0.012),
                    Vec3::Z,
                    0.012,
                );
            }
        }
        let (a, b) = (xa + 0.07, xb - 0.1);
        beam(
            o,
            "paint",
            v3(a, ly + 0.032, 0.45 * g),
            v3(b, ly + 0.032, 0.45 * g),
            0.05,
            0.05,
        );
        beam(
            o,
            "paint",
            v3(a, ly + 0.032, 0.9 * g),
            v3(b, ly + 0.032, 0.48 * g),
            0.04,
            0.04,
        );
        beam(
            o,
            "paint",
            v3(b, ly + 0.032, 0.42 * g),
            v3(a, ly + 0.032, 0.05 * g),
            0.04,
            0.04,
        );
    });
    beam(
        o,
        "paint",
        v3(xa + 0.03, -ly + 0.01, 0.45 * g),
        v3(xa + 0.03, ly - 0.01, 0.45 * g),
        0.05,
        0.05,
    );
    // ---- grizzly: bars in a frame, tilted so big stones roll off the back
    let a = (h.grizzly_tilt_deg as f32).to_radians();
    let len = h.mouth[0] as f32 + 0.16;
    let q = Quat::from_rotation_y(-a);
    let mut one = Out::default();
    for y in [-w - 0.01, w + 0.01] {
        o_block(
            &mut one,
            "paint",
            (0.0, len),
            (y - 0.008, y + 0.008),
            (0.0, 0.11),
        );
    }
    for x in [0.03f32, len - 0.03] {
        boss(
            &mut one,
            "paint",
            v3(x, -w - 0.003, 0.035),
            Vec3::Y,
            0.026,
            2.0 * w + 0.006,
        );
    }
    let n = h.bars;
    for i in 0..n {
        let y = -w + 2.0 * w * (i as f32 + 1.0) / (n as f32 + 1.0);
        side(
            &mut one,
            "metal",
            &rounded(
                &[
                    v2(0.004, 0.034),
                    v2(len - 0.004, 0.034),
                    v2(len - 0.004, 0.1),
                    v2(0.004, 0.1),
                ],
                0.004,
            ),
            &[],
            (y - 0.008, y + 0.008),
        );
    }
    let rise = len * a.sin();
    let at = v3(xa - 0.075, 0.0, z + 0.029);
    set(o, one, q, at);
    both_sides(o, |o| {
        if rise > 0.03 {
            // Props from the rim's front corners.
            beam(
                o,
                "paint",
                v3(xb + 0.03, w + 0.012, z + 0.03),
                v3(xb + 0.03, w + 0.012, at.z + rise * 0.985),
                0.05,
                0.05,
            );
        }
        // Spray pipe along the side with nozzles, fed through the back.
        let yp = w - 0.13;
        let zp = z - 0.075;
        rod(
            o,
            "metal",
            &[v3(xa + 0.02, yp, zp), v3(xb - 0.05, yp, zp)],
            0.017,
            0.0,
        );
        boss(o, "metal", v3(xb - 0.052, yp, zp), Vec3::X, 0.022, 0.016);
        for i in 0..5 {
            let x = xa + 0.22 + (xb - xa - 0.36) * i as f32 / 4.0;
            let d = v3(0.0, -0.5, -0.85).normalize();
            turned(
                o,
                "metal",
                v3(x, yp, zp) + d * 0.014,
                d,
                &[
                    (0.0, 0.0),
                    (0.01, 0.0),
                    (0.01, 0.014),
                    (0.015, 0.018),
                    (0.015, 0.028),
                    (0.0, 0.034),
                ],
            );
        }
        // Hangers off the side wall.
        for t in [0.12f32, 0.85] {
            let x = xa + (xb - xa) * t;
            beam(
                o,
                "paint",
                v3(x, yp + 0.012, zp + 0.012),
                v3(x, w - 0.004 - 0.01 * (w - lw) / (z - fl(xt)), z - 0.01),
                0.03,
                0.008,
            );
        }
        // Outside the back: feed pipe joining both sides.
        // (Welded to the back wall, which leans in below the rim.)
        let xw = xa + (xf - xa) * (z - zp) / (z - fl(xf));
        rod(
            o,
            "metal",
            &[
                v3(xw - 0.002, yp, zp),
                v3(xa - 0.1, yp, zp),
                v3(xa - 0.1, 0.0, zp - 0.085 + 0.0),
            ],
            0.017,
            0.05,
        );
        collar(
            o,
            "metal",
            v3(xw - 0.022, yp, zp),
            Vec3::X,
            (0.03, 0.0165),
            0.012,
        );
    });
    let s = h.anchors()[0].1.map(|v| v as f32);
    boss(
        o,
        "metal",
        v3(s[0], 0.0, s[2] - 0.045),
        Vec3::Z,
        0.026,
        0.075,
    );
}

// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Trommel {
    pub diameter: f64,
    pub length: f64,
    pub rings: f64,
    pub screen: [f64; 2],
    pub hole: f64,
    pub pitch: f64,
    pub mouth: f64,
    pub lifters: usize,
}

impl Default for Trommel {
    fn default() -> Self {
        Self {
            diameter: 0.9,
            length: 2.4,
            rings: 1.05,
            screen: [-0.4, 0.82],
            hole: 0.045,
            pitch: 0.078,
            mouth: 0.68,
            lifters: 4,
        }
    }
}

pub const TROMMEL_ROLES: &[&str] = &["paint", "metal", "screen"];

impl Trommel {
    pub fn check(&self) -> Result<(), String> {
        within("diameter", self.diameter, 0.5, 1.6)?;
        within("length", self.length, 1.4, 6.0)?;
        let h = 0.5 * self.length;
        within("rings", self.rings, 0.7 * h, h - 0.12)?;
        within(
            "screen start",
            self.screen[0],
            -h + 0.15,
            self.screen[1] - 0.3,
        )?;
        within("screen end", self.screen[1], self.screen[0] + 0.3, h - 0.05)?;
        within("hole", self.hole, 0.01, 0.2)?;
        within("pitch", self.pitch, 1.3 * self.hole, 0.4)?;
        within(
            "mouth",
            self.mouth,
            0.4 * self.diameter,
            0.95 * self.diameter,
        )?;
        count("lifters", self.lifters, 0, 12)?;
        let (n, m) = self.cells();
        if n * m > 1400 {
            return Err(format!(
                "{} holes are more than a game model can show (1400): use a larger pitch and hole",
                n * m
            ));
        }
        Ok(())
    }

    /// Holes round and along.
    fn cells(&self) -> (usize, usize) {
        let n = (std::f64::consts::PI * self.diameter / self.pitch)
            .round()
            .max(8.0);
        let p = std::f64::consts::PI * self.diameter / n;
        let row = 0.75f64.sqrt() * p;
        (
            n as usize,
            ((self.screen[1] - self.screen[0]) / row).round().max(2.0) as usize,
        )
    }

    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        let h = 0.5 * self.length as f32;
        named(vec![("feed", v3(-h, 0.0, 0.0)), ("out", v3(h, 0.0, 0.0))])
    }
}

pub(crate) fn trommel(d: &Trommel, o: &mut Out) {
    let (r, h) = (0.5 * d.diameter as f32, 0.5 * d.length as f32);
    let (sa, sb) = (d.screen[0] as f32, d.screen[1] as f32);
    let t = 0.008;
    let ax = Vec3::X;
    // Plain shell: scrubber end and a short outlet end.
    collar(o, "paint", v3(-h, 0.0, 0.0), ax, (r, r - t), sa + h + 0.012);
    collar(
        o,
        "paint",
        v3(sb - 0.012, 0.0, 0.0),
        ax,
        (r, r - t),
        h - sb + 0.012,
    );
    // Gravel keeps the inside bare.
    for (x, len) in [(-h + 0.02, sa + h - 0.03), (sb + 0.01, h - sb - 0.02)] {
        collar(
            o,
            "metal",
            v3(x, 0.0, 0.0),
            ax,
            (r - t - 0.0005, r - t - 0.003),
            len,
        );
    }
    // Feed end: an inward collar holds the material back.
    collar(
        o,
        "paint",
        v3(-h - 0.004, 0.0, 0.0),
        ax,
        (r - 0.003, 0.5 * d.mouth as f32),
        0.01,
    );
    // ---- punched screen: six-sided cells round real holes
    let (n, m) = d.cells();
    let (ro, ri) = (r - 0.001, r - 0.007);
    let row = (sb - sa) / m as f32;
    let step = TAU / n as f32;
    let hr = 0.5 * d.hole as f32;
    let mut mesh = MeshData::default();
    let mut put = |s: f32, a: f32, rad: f32, nrm: Vec3| -> u32 {
        let (c, z) = (a.cos(), a.sin());
        mesh.positions.push([s, rad * c, rad * z]);
        mesh.normals.push(nrm.to_array());
        mesh.positions.len() as u32 - 1
    };
    let mut idx: Vec<u32> = Vec::new();
    for j in 0..m {
        let s = sa + (j as f32 + 0.5) * row;
        for i in 0..n {
            let a = (i as f32 + 0.5 * (j % 2) as f32) * step;
            // Cell corners (along, round) and hole points, 12 each.
            let hex: Vec<Vec2> = (0..6)
                .map(|k| {
                    let (ds, da) = [
                        (row / 1.5, 0.0),
                        (row / 3.0, 0.5),
                        (-row / 3.0, 0.5),
                        (-row / 1.5, 0.0),
                        (-row / 3.0, -0.5),
                        (row / 3.0, -0.5),
                    ][k];
                    v2(ds, da * step)
                })
                .collect();
            for (rad, out) in [(ro, 1.0f32), (ri, -1.0)] {
                let nr = |a: f32| v3(0.0, a.cos(), a.sin()) * out;
                let hx: Vec<u32> = hex
                    .iter()
                    .map(|p| put(s + p.x, a + p.y, rad, nr(a + p.y)))
                    .collect();
                let ho: Vec<u32> = (0..12)
                    .map(|k| {
                        let c = Vec2::from_angle(TAU * k as f32 / 12.0) * hr;
                        let b = a + c.y / r;
                        put(s + c.x, b, rad, nr(b))
                    })
                    .collect();
                let mut tri = |a: u32, b: u32, c: u32| {
                    if out > 0.0 {
                        idx.extend([a, b, c]);
                    } else {
                        idx.extend([a, c, b]);
                    }
                };
                for k in 0..6 {
                    let (a0, a1) = (hx[k], hx[(k + 1) % 6]);
                    let (b0, b1, b2) = (ho[2 * k], ho[2 * k + 1], ho[(2 * k + 2) % 12]);
                    tri(a0, b1, b0);
                    tri(a0, a1, b1);
                    tri(a1, b2, b1);
                }
            }
            // Hole's wall.
            let mut ring = Vec::with_capacity(24);
            for k in 0..12 {
                let c = Vec2::from_angle(TAU * k as f32 / 12.0);
                let b = a + c.y * hr / r;
                let nn = v3(-c.x, c.y * b.sin(), -c.y * b.cos());
                ring.push(put(s + c.x * hr, b, ro, nn));
                ring.push(put(s + c.x * hr, b, ri, nn));
            }
            for k in 0..12 {
                let (a0, b0) = (ring[2 * k], ring[2 * k + 1]);
                let (a1, b1) = (ring[(2 * k + 2) % 24], ring[(2 * k + 3) % 24]);
                idx.extend([a0, a1, b1, a0, b1, b0]);
            }
        }
    }
    mesh.indices = idx;
    o.add("screen", mesh);
    // Bands over the screen's ends and middle, straps along it.
    for x in [sa - 0.03, sb - 0.03] {
        collar(
            o,
            "paint",
            v3(x, 0.0, 0.0),
            ax,
            (r + 0.006, r - 0.0095),
            0.06,
        );
    }
    let mid = 0.5 * (sa + sb);
    collar(
        o,
        "paint",
        v3(mid - 0.02, 0.0, 0.0),
        ax,
        (r + 0.005, r - 0.0015),
        0.04,
    );
    for i in 0..4 {
        let a = TAU * i as f32 / 4.0;
        for (x0, x1) in [(sa + 0.028, mid - 0.019), (mid + 0.019, sb - 0.028)] {
            let mut one = Out::default();
            o_block(
                &mut one,
                "paint",
                (x0, x1),
                (-0.02, 0.02),
                (r + 0.0005, r + 0.007),
            );
            set(o, one, Quat::from_rotation_x(a), Vec3::ZERO);
        }
    }
    // Rolled plates' seams, welded along the drum and round it.
    for (xa, xb, a) in [
        (-h + 0.02, -d.rings as f32 - 0.08, 0.6f32),
        (-d.rings as f32 + 0.08, sa - 0.04, 0.6),
        (sb + 0.04, h - 0.02, 2.4),
    ] {
        if xb - xa > 0.05 {
            let (y, z) = (r * a.cos(), r * a.sin());
            weld(o, "paint", &[v3(xa, y, z), v3(xb, y, z)], 0.009);
        }
    }
    // Support rings, on blocks, with their joint welded.
    for s in [-1.0f32, 1.0] {
        let x = s * d.rings as f32;
        collar(
            o,
            "metal",
            v3(x - 0.04, 0.0, 0.0),
            ax,
            (r + 0.05, r - 0.001),
            0.08,
        );
        for i in 0..12 {
            let mut one = Out::default();
            for k in [-1.0f32, 1.0] {
                side(
                    &mut one,
                    "paint",
                    &[
                        v2(k * 0.0395, r - 0.001),
                        v2(k * 0.0395, r + 0.03),
                        v2(k * 0.075, r - 0.001),
                    ],
                    &[],
                    (-0.004, 0.004),
                );
            }
            set(
                o,
                one,
                Quat::from_rotation_x(TAU * (i as f32 + 0.5) / 12.0),
                v3(x, 0.0, 0.0),
            );
        }
    }
    // Lifters: angle bars inside the scrubber, set at a slant.
    for i in 0..d.lifters {
        let mut one = Out::default();
        let a = TAU * i as f32 / d.lifters as f32;
        beam(
            &mut one,
            "metal",
            v3(-h + 0.1, 0.0, -r + 0.035),
            v3(sa - 0.06, 0.0, -r + 0.035),
            0.012,
            0.058,
        );
        // A lower bar on over the screen tumbles the stones.
        beam(
            &mut one,
            "metal",
            v3(sa - 0.05, 0.0, -r + 0.026),
            v3(sb + 0.05, 0.0, -r + 0.026),
            0.012,
            0.034,
        );
        set(o, one, Quat::from_rotation_x(a), Vec3::ZERO);
    }
}

// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Sluice {
    pub length: f64,
    pub width: f64,
    pub depth: f64,
    pub slope_deg: f64,
    pub riffles: usize,
    pub head_z: f64,
}

impl Default for Sluice {
    fn default() -> Self {
        Self {
            length: 3.0,
            width: 0.9,
            depth: 0.25,
            slope_deg: 7.0,
            riffles: 18,
            head_z: 0.75,
        }
    }
}

pub const SLUICE_ROLES: &[&str] = &["paint", "metal", "mat", "dark"];

impl Sluice {
    pub fn check(&self) -> Result<(), String> {
        within("length", self.length, 1.0, 8.0)?;
        within("width", self.width, 0.3, 1.6)?;
        within("depth", self.depth, 0.12, 0.6)?;
        within("slope_deg", self.slope_deg, 2.0, 14.0)?;
        count("riffles", self.riffles, 2, 60)?;
        let fall = self.length * self.slope_deg.to_radians().sin();
        within("head_z", self.head_z, fall + 0.2, 3.0)?;
        if (self.length - 0.75) / self.riffles as f64 >= 0.06 {
            Ok(())
        } else {
            Err("too many riffles for the length: leave 0.06 m between them".into())
        }
    }

    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        let a = (self.slope_deg as f32).to_radians();
        let l = self.length as f32;
        named(vec![("tail", v3(l * a.cos(), 0.0, -l * a.sin()))])
    }
}

pub(crate) fn sluice(b: &Sluice, o: &mut Out) {
    let (l, w, h) = (b.length as f32, 0.5 * b.width as f32, b.depth as f32);
    let a = (b.slope_deg as f32).to_radians();
    let q = Quat::from_rotation_y(a);
    let mut one = Out::default();
    let e = 0.035; // folded flange
    let cs =
        |x: f32| -> Vec<Vec3> { vec![v3(x, w, h), v3(x, w, 0.0), v3(x, -w, 0.0), v3(x, -w, h)] };
    trough(&mut one, "paint", &[cs(0.0), cs(l)], 0.005);
    // Head wall under the spout.
    o_block(
        &mut one,
        "paint",
        (0.0, 0.006),
        (-w + 0.004, w - 0.004),
        (0.004, 0.62 * h),
    );
    both_sides(&mut one, |o| {
        beam(
            o,
            "paint",
            v3(0.0, w + 0.5 * e, h - 0.008),
            v3(l, w + 0.5 * e, h - 0.008),
            e,
            0.02,
        );
        let n = (l / 0.75).ceil() as usize;
        for i in 0..=n {
            let x = 0.05 + (l - 0.1) * i as f32 / n as f32;
            side(
                o,
                "paint",
                &[
                    v2(x - 0.004, 0.0),
                    v2(x + 0.004, 0.0),
                    v2(x + 0.004, h - 0.016),
                    v2(x - 0.004, h - 0.016),
                ],
                &[],
                (w - 0.001, w + 0.03),
            );
        }
    });
    // Ties across the top; ribs under the floor.
    let n = (l / 1.1).ceil() as usize;
    for i in 0..n {
        let x = 0.55 + (l - 0.75) * i as f32 / (n - 1).max(1) as f32;
        beam(
            &mut one,
            "paint",
            v3(x, -w - 0.03, h + 0.012),
            v3(x, w + 0.03, h + 0.012),
            0.035,
            0.022,
        );
        for y in [-w - 0.018, w + 0.018] {
            bolt(&mut one, "metal", v3(x, y, h + 0.023), Vec3::Z, 0.01);
        }
        beam(
            &mut one,
            "paint",
            v3(x, -w + 0.01, -0.016),
            v3(x, w - 0.01, -0.016),
            0.035,
            0.034,
        );
    }
    // Punched plate at the head, on two bars.
    let (px0, px1) = (0.03, 0.5);
    for y in [-w + 0.03, w - 0.03] {
        o_block(
            &mut one,
            "metal",
            (px0, px1),
            (y - 0.012, y + 0.012),
            (0.004, 0.05),
        );
    }
    let mut holes = Vec::new();
    let (nx, ny) = (6usize, ((2.0 * w - 0.12) / 0.075) as usize);
    for i in 0..nx {
        for j in 0..ny {
            let y = -w + 0.06 + (2.0 * w - 0.12) * (j as f32 + 0.5) / ny as f32;
            let x = px0 + 0.045 + (px1 - px0 - 0.09) * i as f32 / (nx - 1) as f32;
            holes.push(circle(v2(x, y), 0.016, 8));
        }
    }
    flat(
        &mut one,
        "metal",
        &rect(px0, px1, -w + 0.012, w - 0.012, 0.004),
        &holes,
        (0.049, 0.055),
    );
    // Matting, then angle riffles leaning back at the water, in a frame.
    let (rx0, rx1) = (0.55, l - 0.12);
    o_block(
        &mut one,
        "mat",
        (0.52, l - 0.02),
        (-w + 0.008, w - 0.008),
        (0.0045, 0.013),
    );
    let mut x = 0.535;
    while x < l - 0.03 {
        o_block(
            &mut one,
            "mat",
            (x, x + 0.012),
            (-w + 0.008, w - 0.008),
            (0.012, 0.017),
        );
        x += 0.055;
    }
    for y in [-w + 0.022, w - 0.022] {
        o_block(
            &mut one,
            "metal",
            (rx0, rx1),
            (y - 0.006, y + 0.006),
            (0.0165, 0.056),
        );
    }
    for i in 0..b.riffles {
        let x = rx0 + 0.03 + (rx1 - rx0 - 0.06) * i as f32 / (b.riffles - 1) as f32;
        let p = [v2(x + 0.022, 0.05), v2(x, 0.052), v2(x - 0.012, 0.0185)];
        side(
            &mut one,
            "metal",
            &band(&p, 0.004),
            &[],
            (-w + 0.0165, w - 0.0165),
        );
    }
    // Hold-down wedges.
    for x in [rx0 + 0.2, rx1 - 0.25] {
        for y in [-w + 0.014, w - 0.014] {
            o_block(
                &mut one,
                "metal",
                (x - 0.035, x + 0.035),
                (y - 0.0095, y + 0.016),
                (0.0555, 0.075),
            );
        }
    }
    set(o, one, q, Vec3::ZERO);
    // ---- legs: tube, screw, pad; upright on the ground
    let g = -b.head_z as f32;
    for s in [0.16 * l + 0.25, 0.84 * l] {
        let p = q * v3(s, 0.0, 0.0);
        beam(
            o,
            "paint",
            v3(p.x, -w - 0.08, p.z - 0.022),
            v3(p.x, w + 0.08, p.z - 0.022),
            0.05,
            0.05,
        );
        for y in [-w - 0.055, w + 0.055] {
            beam(
                o,
                "paint",
                v3(p.x, y, p.z - 0.044),
                v3(p.x, y, g + 0.14),
                0.05,
                0.05,
            );
            boss(o, "metal", v3(p.x, y, g + 0.12), Vec3::Z, 0.022, 0.024);
            boss(o, "metal", v3(p.x, y, g + 0.012), Vec3::Z, 0.013, 0.13);
            boss(o, "metal", v3(p.x, y, g), Vec3::Z, 0.06, 0.014);
        }
        if p.z - g > 0.45 {
            let z = g + 0.24;
            beam(
                o,
                "paint",
                v3(p.x, -w - 0.032, z),
                v3(p.x, w + 0.032, z),
                0.035,
                0.035,
            );
        }
    }
}

// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct WaterPump {
    pub size: f64,
}

impl Default for WaterPump {
    fn default() -> Self {
        Self { size: 1.0 }
    }
}

pub const WATER_PUMP_ROLES: &[&str] = &["paint", "cast", "metal", "dark", "red"];

impl WaterPump {
    pub fn check(&self) -> Result<(), String> {
        within("size", self.size, 0.4, 2.5)
    }

    pub fn anchors(&self) -> Vec<(&'static str, [f64; 3])> {
        let k = self.size as f32;
        named(vec![
            ("suction", v3(-0.46, 0.0, 0.29) * k),
            ("out_l", v3(-0.3, 0.255, 0.84) * k),
            ("out_r", v3(-0.3, 0.035, 0.84) * k),
        ])
    }
}

pub(crate) fn water_pump(p: &WaterPump, o: &mut Out) {
    let k = p.size as f32;
    let mut one = Out::default();
    let zc = 0.29;
    // Base: two channels and cross plates.
    for y in [-0.15f32, 0.15] {
        beam(
            &mut one,
            "paint",
            v3(-0.4, y, 0.04),
            v3(0.5, y, 0.04),
            0.05,
            0.08,
        );
    }
    for (a, b) in [(-0.38f32, -0.2f32), (-0.07, 0.18), (0.3, 0.42)] {
        o_block(&mut one, "paint", (a, b), (-0.19, 0.19), (0.079, 0.091));
        for y in [-0.15f32, 0.15] {
            bolt(
                &mut one,
                "metal",
                v3(0.5 * (a + b), y, 0.091),
                Vec3::Z,
                0.012,
            );
        }
    }
    // Spiral casing: grows round the wheel from the tongue to the outlet.
    let n = 72;
    let c = v2(0.0, zc);
    let mut sp: Vec<Vec2> = (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            c + Vec2::from_angle(0.8 + (TAU - 0.8) * t) * (0.118 + 0.075 * t)
        })
        .collect();
    sp.push(v2(0.193, 0.5));
    sp.push(v2(0.097, 0.5));
    let cx = -0.3;
    // (Cast: its section round, not a sawn disc.)
    let rings: Vec<Vec<Vec3>> = (0..=8)
        .map(|i| {
            let a = std::f32::consts::PI * (i as f32 / 8.0 - 0.5);
            let k = 1.0 - 0.2 * (1.0 - a.cos());
            sp.iter()
                .map(|p| {
                    let q = c + (*p - c) * k;
                    v3(cx + 0.066 * a.sin(), q.x, q.y.min(0.5))
                })
                .collect()
        })
        .collect();
    let mut casing = skin(&rings);
    crate::smooth::smooth_normals(&mut casing);
    one.add("cast", casing);
    turned(
        &mut one,
        "cast",
        v3(cx + 0.055, 0.0, zc),
        Vec3::X,
        &[
            (0.0, 0.0),
            (0.14, 0.0),
            (0.14, 0.02),
            (0.075, 0.03),
            (0.062, 0.12),
            (0.075, 0.125),
            (0.075, 0.17),
            (0.0, 0.17),
        ],
    );
    bolt_circle(
        &mut one,
        "metal",
        v3(cx + 0.075, 0.0, zc),
        Vec3::X,
        0.122,
        10,
        0.012,
    );
    turned(
        &mut one,
        "cast",
        v3(cx - 0.055, 0.0, zc),
        -Vec3::X,
        &[
            (0.0, 0.0),
            (0.1, 0.0),
            (0.095, 0.012),
            (0.056, 0.03),
            (0.05, 0.078),
            (0.095, 0.082),
            (0.095, 0.1),
            (0.04, 0.1),
            (0.04, 0.0905),
            (0.0, 0.09),
        ],
    );
    bolt_circle(
        &mut one,
        "metal",
        v3(cx - 0.139, 0.0, zc),
        Vec3::X,
        0.077,
        8,
        0.012,
    );
    turned(
        &mut one,
        "cast",
        v3(cx, 0.145, 0.49),
        Vec3::Z,
        &[
            (0.0, 0.0),
            (0.044, 0.0),
            (0.044, 0.062),
            (0.085, 0.066),
            (0.085, 0.084),
            (0.035, 0.084),
            (0.035, 0.0745),
            (0.0, 0.074),
        ],
    );
    bolt_circle(
        &mut one,
        "metal",
        v3(cx, 0.145, 0.558),
        -Vec3::Z,
        0.069,
        8,
        0.01,
    );
    boss(
        &mut one,
        "metal",
        v3(cx, -0.03, zc + 0.13),
        Vec3::Z,
        0.013,
        0.03,
    );
    // Outlet header: riser, cross tube, a ball valve and hose tail each way.
    turned(
        &mut one,
        "metal",
        v3(cx, 0.145, 0.5735),
        Vec3::Z,
        &[
            (0.0, 0.0),
            (0.085, 0.0),
            (0.085, 0.016),
            (0.042, 0.018),
            (0.042, 0.08),
            (0.0, 0.08),
        ],
    );
    boss(
        &mut one,
        "metal",
        v3(cx, -0.015, 0.68),
        Vec3::Y,
        0.044,
        0.32,
    );
    for y in [0.035f32, 0.255] {
        turned(
            &mut one,
            "cast",
            v3(cx, y, 0.715),
            Vec3::Z,
            &[
                (0.0, 0.0),
                (0.04, 0.0),
                (0.04, 0.012),
                (0.034, 0.014),
                (0.034, 0.06),
                (0.04, 0.062),
                (0.04, 0.076),
                (0.028, 0.078),
                (0.028, 0.125),
                (0.0, 0.125),
            ],
        );
        boss(
            &mut one,
            "metal",
            v3(cx + 0.03, y, 0.752),
            Vec3::X,
            0.01,
            0.026,
        );
        beam(
            &mut one,
            "red",
            v3(cx + 0.052, y, 0.74),
            v3(cx + 0.057, y, 0.85),
            0.018,
            0.005,
        );
    }
    // Casing's feet.
    for y in [-0.085f32, 0.085] {
        side(
            &mut one,
            "cast",
            &[
                v2(cx - 0.05, 0.0905),
                v2(cx + 0.055, 0.0905),
                v2(cx + 0.045, 0.2),
                v2(cx - 0.04, 0.2),
            ],
            &[],
            (y - 0.01, y + 0.01),
        );
    }
    // Shaft under a guard, then the motor.
    boss(
        &mut one,
        "metal",
        v3(cx + 0.22, 0.0, zc),
        Vec3::X,
        0.02,
        0.16,
    );
    let gd: Vec<Vec2> = (0..=16)
        .map(|i| v2(0.0, zc) + Vec2::from_angle(std::f32::consts::PI * i as f32 / 16.0) * 0.066)
        .collect();
    let mut path = vec![v2(0.066, 0.0905)];
    path.extend(gd);
    path.push(v2(-0.066, 0.0905));
    across(
        &mut one,
        "dark",
        &band(&path, 0.003),
        &[],
        (cx + 0.235, cx + 0.345),
    );
    motor(&mut one, v3(cx + 0.355, 0.0, zc), Vec3::X, 0.13, 0.46);
    for x in [0.12f32, 0.36] {
        for y in [-0.12f32, 0.12] {
            across(
                &mut one,
                "cast",
                &[
                    v2(y - 0.03, 0.0905),
                    v2(y + 0.03, 0.0905),
                    v2(y * 0.75 + 0.012, zc - 0.075),
                    v2(y * 0.75 - 0.012, zc - 0.075),
                ],
                &[],
                (x - 0.03, x + 0.03),
            );
        }
    }
    for (role, mut m) in one.0 {
        for p in &mut m.positions {
            *p = p.map(|v| v * k);
        }
        o.add(&role, m);
    }
}
