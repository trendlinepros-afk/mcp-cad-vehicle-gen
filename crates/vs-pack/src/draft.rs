//! A first game block worked out from the model (and the researched spec,
//! when there is one), every guess marked as an estimate, for Claude to
//! check and correct.

use std::collections::BTreeMap;

use glam::Vec3;
use serde_json::json;
use vs_parts::custom::CustomMachine;
use vs_parts::generators::Detail;
use vs_scene::Scene;

use crate::spec::{
    id_ok, node_name, Body, Cylinder, GameSpec, Kind, Lamp, Motor, Place, Seat, Wheel,
};

/// What the research found, where it helps.
#[derive(Debug, Clone, Default)]
pub struct Known {
    /// Empty, for a truck or a trailer.
    pub operating_weight_t: Option<f64>,
    pub engine_kw: Option<f64>,
    pub fuel_l: Option<f64>,
    /// The machine class ("excavator", "dump_truck", "trailer"...).
    pub class: String,
}

/// Area of a node's surfaces (m²) and their middle, in the node's frame.
/// Vehicles are built of plate: area says more about where the weight is
/// than the space a hollow part takes up.
fn area(scene: &Scene, node: usize) -> (f64, Vec3) {
    let (mut sum, mut mid) = (0.0f64, Vec3::ZERO);
    for s in &scene.nodes[node].surfaces {
        for t in s.mesh.indices.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(s.mesh.positions[t[k] as usize]));
            let w = (b - a).cross(c - a).length() * 0.5;
            sum += w as f64;
            mid += (a + b + c) / 3.0 * w;
        }
    }
    (sum, mid / (sum as f32).max(1e-9))
}

/// Volume of a node's closed shells (m³).
fn volume(scene: &Scene, node: usize) -> f64 {
    scene.nodes[node]
        .surfaces
        .iter()
        .map(|s| {
            s.mesh
                .indices
                .chunks_exact(3)
                .map(|t| {
                    let [a, b, c] =
                        [0, 1, 2].map(|k| Vec3::from(s.mesh.positions[t[k] as usize]).as_dvec3());
                    a.dot(b.cross(c)) / 6.0
                })
                .sum::<f64>()
                .abs()
        })
        .sum()
}

/// An id from a name: lower case, words joined by `_`, without `banned` words.
pub fn id_from(name: &str, banned: &[String]) -> String {
    let mut words: Vec<String> = name
        .to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .filter(|w| {
            !banned
                .iter()
                .any(|b| !b.is_empty() && (w.contains(b.as_str()) || b.contains(*w)))
        })
        .map(str::to_owned)
        .collect();
    if words.is_empty() {
        words.push("machine".into());
    }
    let mut id = words.join("_");
    id.truncate(40);
    while id.len() < 4 {
        id.push_str("_x");
    }
    id.trim_end_matches('_').to_string()
}

pub fn draft(
    scene: &Scene,
    m: &CustomMachine,
    name: &str,
    banned: &[String],
    known: &Known,
) -> GameSpec {
    let id = id_from(name, banned);
    let clean_name: String = name
        .split_whitespace()
        .filter(|w| {
            !banned
                .iter()
                .any(|b| !b.is_empty() && w.to_lowercase().contains(b.as_str()))
        })
        .collect::<Vec<_>>()
        .join(" ");
    let class = known.class.to_lowercase();
    let low = |s: &str| s.to_lowercase();
    let has = |p: &vs_parts::custom::CustomPart, words: &[&str]| {
        words.iter().any(|w| low(&p.name).contains(w))
    };
    let wheel_parts: Vec<&vs_parts::custom::CustomPart> = m
        .parts
        .iter()
        .filter(|p| has(p, &["wheel", "tyre", "tire"]) && p.spins_with.is_none())
        .collect();
    // (Something with a trailer's coupler and no seat is towed, whatever it
    // does when it gets there: a wash plant, a light tower.)
    let towed = m
        .parts
        .iter()
        .flat_map(|p| &p.details)
        .any(|d| matches!(d.kind, Detail::TrailerCoupler(_)))
        && !m
            .parts
            .iter()
            .flat_map(|p| &p.details)
            .any(|d| matches!(d.kind, Detail::OperatorStation(_) | Detail::Seat(_)));
    let kind = if class.contains("trailer") || towed {
        Kind::Trailer
    } else if !m.tracks.is_empty() {
        Kind::Tracked
    } else {
        Kind::Wheeled
    };
    let mut spec = GameSpec::new(
        if id_ok(&id) { &id } else { "machine_pack" },
        if clean_name.is_empty() {
            "Machine"
        } else {
            &clean_name
        },
        kind,
    );
    let mut est: Vec<String> = Vec::new();
    // Bodies: one per hinged part, the rest on the body they hang on.
    let node = |name: &str| scene.nodes.iter().position(|n| n.name == name);
    let mut body_of: Vec<String> = Vec::new();
    let mut masses: BTreeMap<String, f64> = BTreeMap::new();
    let mut swing_body: Option<String> = None;
    for (i, p) in m.parts.iter().enumerate() {
        let b = if i == 0 {
            "Chassis".to_string()
        } else if p.hinge.is_some() && !wheel_parts.iter().any(|w| w.name == p.name) {
            node_name(&p.name)
        } else {
            p.parent
                .as_deref()
                .and_then(|pp| m.parts.iter().position(|x| x.name == pp))
                .map(|k| body_of[k].clone())
                .unwrap_or_else(|| "Chassis".into())
        };
        if let Some(h) = &p.hinge {
            if (h.max_deg - h.min_deg) >= 359.0 && h.axis[2].abs() > 0.9 {
                swing_body = Some(node_name(&p.name));
            }
        }
        if let Some(n) = node(&p.name) {
            // Solid volume of steel, most of it hollow plate in reality.
            let solid = if has(p, &["counterweight", "weight", "ballast"]) {
                0.9
            } else {
                0.3
            };
            if !wheel_parts.iter().any(|w| w.name == p.name) {
                *masses.entry(b.clone()).or_default() += volume(scene, n) * 7850.0 * solid;
            }
        }
        body_of.push(b);
    }
    let world = scene.world_transforms(&scene.default_pose());
    let detail = |f: &dyn Fn(&Detail) -> bool| -> Option<(usize, usize)> {
        m.parts
            .iter()
            .enumerate()
            .find_map(|(i, p)| p.details.iter().position(|d| f(&d.kind)).map(|k| (i, k)))
    };
    // Where a point of a detail (in its own frame) is on the machine.
    let detail_at = |i: usize, k: usize, p: Vec3| -> Option<Vec3> {
        let d = &m.parts[i].details[k];
        let at = Vec3::new(
            d.position[0] as f32,
            d.position[1] as f32,
            d.position[2] as f32,
        );
        let q = vs_parts::custom::euler_quat(d.rotation_deg) * p + at;
        Some(world[node(&m.parts[i].name)?].transform_point3(q))
    };
    // A dump body and its tailgate, from the ready-made pieces.
    let bed = detail(&|d| matches!(d, Detail::DumpBody(_) | Detail::HaulBody(_)));
    let gate = detail(&|d| matches!(d, Detail::Tailgate(_)));
    if let (Some((bi, _)), Some((gi, _))) = (bed, gate) {
        // The game hangs a tailgate itself: a drawn body, no mass.
        if body_of[gi] != body_of[bi] && m.parts[gi].hinge.is_some() {
            masses.remove(&body_of[gi]);
            spec.bodies.insert(
                body_of[gi].clone(),
                Body {
                    mass_kg: None,
                    parts: vec![m.parts[gi].name.clone()],
                    drawn: true,
                },
            );
        }
    }
    // A tracked machine's undercarriage is solid (rollers, motors, track):
    // about a third of the whole, where its thin frames measure far less.
    if kind == Kind::Tracked {
        let all: f64 = masses.values().sum();
        if let Some(chassis) = masses.get_mut("Chassis") {
            let rest = all - *chassis;
            if rest > 0.0 && *chassis < 0.33 * all {
                *chassis = rest * 0.33 / 0.67;
            }
        }
    }
    let mut total: f64 = masses.values().sum();
    // A truck or a trailer is hollow: hood, cab and tanks take up far more
    // room than they weigh. Its empty weight goes by its footprint, the
    // tipping body's by its plates; the chassis has the rest.
    let truck = kind == Kind::Wheeled && class.contains("truck");
    if truck || kind == Kind::Trailer {
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for (n, w) in world.iter().enumerate() {
            for q in scene.nodes[n]
                .surfaces
                .iter()
                .flat_map(|s| &s.mesh.positions)
            {
                let q = w.transform_point3(Vec3::from(*q));
                lo = lo.min(q);
                hi = hi.max(q);
            }
        }
        let foot = ((hi.x - lo.x) * (hi.y - lo.y)).max(1.0) as f64;
        let empty = known
            .operating_weight_t
            .map(|t| t * 1000.0)
            .unwrap_or(foot * if truck { 390.0 } else { 135.0 });
        let mut rest = empty;
        for (i, p) in m.parts.iter().enumerate() {
            let b = &body_of[i];
            if b == "Chassis" || !masses.contains_key(b) || node_name(&p.name) != *b {
                continue;
            }
            // Both faces of a 6 mm mean plate.
            let plates: f64 = (0..m.parts.len())
                .filter(|&k| body_of[k] == *b)
                .filter_map(|k| node(&m.parts[k].name))
                .map(|n| area(scene, n).0 * 0.5 * 0.006 * 7850.0)
                .sum();
            let kg = plates.min(0.45 * empty);
            masses.insert(b.clone(), kg);
            rest -= kg;
        }
        masses.insert("Chassis".into(), rest.max(0.3 * empty));
        total = masses.values().sum();
    }
    let scale = match known.operating_weight_t {
        Some(t) if total > 0.0 => t * 1000.0 / total,
        _ => 1.0,
    };
    for (b, kg) in &masses {
        spec.bodies.insert(
            b.clone(),
            Body {
                mass_kg: Some(((kg * scale).max(5.0) / 5.0).round() * 5.0),
                parts: if b == "Chassis" {
                    vec![m.parts[0].name.clone()]
                } else {
                    vec![]
                },
                drawn: false,
            },
        );
        est.push(format!("bodies.{b}.mass_kg"));
    }
    // Centre of mass: the middles of the bodies' plates, by mass.
    let mut com = Vec3::ZERO;
    let mut sum = 0.0;
    for (b, kg) in &masses {
        let (mut a, mut c) = (0.0f64, Vec3::ZERO);
        for (i, p) in m
            .parts
            .iter()
            .enumerate()
            .filter(|(i, _)| body_of[*i] == *b)
        {
            if let Some(n) = node(&p.name).filter(|_| !wheel_parts.iter().any(|w| w.name == p.name))
            {
                let (w, mid) = area(scene, n);
                c += world[n].transform_point3(mid) * w as f32;
                a += w;
            }
            let _ = i;
        }
        if a > 0.0 {
            com += c / a as f32 * *kg as f32;
            sum += *kg;
        }
    }
    let wheel_at: Vec<Vec3> = wheel_parts
        .iter()
        .filter_map(|p| Some(world[node(&p.name)?].transform_point3(Vec3::ZERO)))
        .collect();
    let axles = (
        wheel_at.iter().map(|c| c.x).fold(f32::MAX, f32::min),
        wheel_at.iter().map(|c| c.x).fold(f32::MIN, f32::max),
    );
    // The middle of the axles is where a trailer balances.
    let axle_mid = 0.5 * (axles.0 + axles.1);
    // A trailer's ball: at its foremost point, in the coupler there.
    let ball = (kind == Kind::Trailer)
        .then(|| {
            let mut best: Option<Vec3> = None;
            for (n, w) in world.iter().enumerate() {
                for q in scene.nodes[n]
                    .surfaces
                    .iter()
                    .flat_map(|s| &s.mesh.positions)
                {
                    let q = w.transform_point3(Vec3::from(*q));
                    if best.is_none_or(|b| q.x > b.x) {
                        best = Some(q);
                    }
                }
            }
            best.map(|b| Vec3::new(b.x - 0.06, 0.0, b.z))
        })
        .flatten();
    if sum > 0.0 {
        let mut c = com / sum as f32;
        if truck && axles.1 - axles.0 > 1.0 {
            // An empty truck stands about evenly on its two ends, the
            // engine low between the front wheels.
            c.x = axle_mid;
            c.y = 0.0;
            c.z = c.z.min(wheel_at[0].z + 0.45);
        } else if let (Some(b), false) = (ball, wheel_at.is_empty()) {
            // About an eighth of the weight on the tongue.
            c.x = axle_mid + 0.125 * (b.x - axle_mid);
            c.y = 0.0;
        }
        spec.com = Some([round(c.x), round(c.y), round(c.z)]);
        est.push("com".into());
    }
    // Wheels.
    for p in &wheel_parts {
        if let Some(n) = node(&p.name) {
            let c = world[n].transform_point3(Vec3::ZERO);
            // A trailer's axles are all its rear ones; a machine's front
            // wheels are those of its foremost axle.
            let front = kind == Kind::Wheeled && c.x > axles.1 - 0.4 && axles.1 - axles.0 > 0.4;
            let tyres: Vec<_> = p
                .details
                .iter()
                .filter_map(|d| match &d.kind {
                    Detail::Tyre(t) => Some(t),
                    _ => None,
                })
                .collect();
            // On an articulated machine: the frame it turns with. The hinge
            // steers, so no wheel does, and every wheel drives.
            let carrier = p
                .parent
                .as_ref()
                .and_then(|up| m.parts.iter().position(|q| q.name == *up))
                .map(|i| body_of[i].clone())
                .filter(|b| b != "Chassis" && kind == Kind::Wheeled);
            spec.wheels.push(Wheel {
                part: Some(p.name.clone()),
                point: None,
                name: None,
                axle: if front { "front".into() } else { "rear".into() },
                steer: front && kind == Kind::Wheeled,
                driven: if kind == Kind::Wheeled && !front {
                    json!(true)
                } else {
                    json!(null)
                },
                frame: carrier,
                radius: tyres.first().map(|t| t.diameter * 0.5),
                width: tyres.first().map(|t| t.width),
                duals: tyres.len() == 2,
                oscillate_deg: None,
            });
        }
    }
    let articulated = spec.wheels.iter().any(|w| w.frame.is_some());
    if articulated {
        for w in &mut spec.wheels {
            w.steer = false;
            w.driven = json!(true);
        }
    }
    if !spec.wheels.is_empty() {
        est.push("wheels".into());
    }
    // Seat: on the seat part, eyes 0.65 m above it, out on the door side.
    if kind != Kind::Trailer {
        let seat = m
            .parts
            .iter()
            .find(|p| has(p, &["seat"]))
            .and_then(|p| node(&p.name));
        let cab = m
            .parts
            .iter()
            .find(|p| has(p, &["cab"]))
            .and_then(|p| node(&p.name));
        // (A seat inside a part says better where it is than the cab does.)
        let inside = detail(&|d| matches!(d, Detail::OperatorStation(_) | Detail::Seat(_)));
        if let Some(n) = seat.or(cab.filter(|_| inside.is_none())) {
            let c = world[n].transform_point3(Vec3::ZERO);
            let body = m
                .parts
                .iter()
                .position(|p| node(&p.name) == Some(n))
                .map(|i| body_of[i].clone());
            spec.seat = Some(Seat {
                point: [round(c.x), round(c.y), round(c.z + 0.1)],
                camera: [round(c.x + 0.05), round(c.y), round(c.z + 0.75)],
                exit: [round(c.x), round(c.y + 1.4), 0.0],
                body: body.filter(|b| b != "Chassis"),
            });
            est.push("seat".into());
        }
    }
    // Lamps on parts called lamp or light: at the middle of what is drawn; a
    // bar right across the machine has one at each end.
    for (i, p) in m.parts.iter().enumerate() {
        if !has(p, &["lamp", "light", "beacon"]) || has(p, &["marker", "clearance"]) {
            continue;
        }
        let Some(n) = node(&p.name) else { continue };
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for q in scene.nodes[n]
            .surfaces
            .iter()
            .flat_map(|s| &s.mesh.positions)
        {
            let q = world[n].transform_point3(Vec3::from(*q));
            lo = lo.min(q);
            hi = hi.max(q);
        }
        if lo.x > hi.x {
            continue;
        }
        let c = (lo + hi) * 0.5;
        let kind = if has(p, &["beacon"]) {
            "beacon"
        } else if has(p, &["head"]) {
            "head"
        } else if matches!(kind, Kind::Wheeled | Kind::Trailer)
            && !has(p, &["work"])
            && (c.x < 0.0 || has(p, &["tail", "rear", "stop"]))
        {
            // (Found by their red glass below.)
            continue;
        } else {
            "work"
        };
        let across = kind != "beacon" && hi.y - lo.y > 0.6 && c.y.abs() < 0.2;
        let ends = if across {
            vec![(lo.y + 0.08, "R"), (hi.y - 0.08, "L")]
        } else {
            vec![(c.y, "")]
        };
        for (y, side) in ends {
            spec.lamps.push(Lamp {
                point: [round(c.x), round(y), round(c.z)],
                aim: Some(if c.x >= 0.0 {
                    [1.0, 0.0, -0.2]
                } else {
                    [-1.0, 0.0, -0.2]
                }),
                kind: kind.into(),
                group: None,
                body: Some(body_of[i].clone()).filter(|b| b != "Chassis"),
                name: Some(format!("{}{side}", node_name(&p.name))),
            });
        }
    }
    // The same from ready-made pieces inside parts: the seat of an operator
    // station (or a seat detail), work lights and beacons.
    for (i, p) in m.parts.iter().enumerate() {
        let Some(n) = node(&p.name) else { continue };
        let body = Some(body_of[i].clone()).filter(|b| b != "Chassis");
        let mut lamp_no = 0;
        for d in &p.details {
            let at = world[n].transform_point3(Vec3::new(
                d.position[0] as f32,
                d.position[1] as f32,
                d.position[2] as f32,
            ));
            match d.kind.name() {
                // (Of two seats the left one is the driver's.)
                "operator_station" | "seat"
                    if kind != Kind::Trailer
                        && spec
                            .seat
                            .as_ref()
                            .is_none_or(|s| at.y > 0.1 && s.point[1] < -0.1) =>
                {
                    let side = if at.y >= 0.0 { 1.0 } else { -1.0 };
                    // The top of the cushion.
                    let up = match &d.kind {
                        Detail::Seat(s) => s.height as f32,
                        _ => 0.12,
                    };
                    spec.seat = Some(Seat {
                        point: [round(at.x), round(at.y), round(at.z + up)],
                        camera: [round(at.x + 0.05), round(at.y), round(at.z + up + 0.68)],
                        exit: [round(at.x + 0.2), round(at.y + side * 1.15), 0.0],
                        body: body.clone(),
                    });
                    est.push("seat".into());
                }
                "canopy" | "cab_shell" => {
                    // Lights the piece draws itself.
                    let own = match &d.kind {
                        vs_parts::generators::Detail::Canopy(c) => c.lights > 0,
                        _ => false,
                    };
                    for (name, a) in vs_parts::pieces::anchors(d).unwrap_or_default() {
                        if !(own && matches!(name, "light_l" | "light_r")) {
                            continue;
                        }
                        let at = world[n].transform_point3(Vec3::new(
                            a[0] as f32,
                            a[1] as f32,
                            a[2] as f32,
                        ));
                        lamp_no += 1;
                        spec.lamps.push(Lamp {
                            point: [round(at.x), round(at.y), round(at.z - 0.03)],
                            aim: Some([1.0, 0.0, -0.25]),
                            kind: "work".into(),
                            group: None,
                            body: body.clone(),
                            name: Some(format!("{}Light{lamp_no}", node_name(&p.name))),
                        });
                    }
                }
                "hood" => {
                    for (name, a) in vs_parts::pieces::anchors(d).unwrap_or_default() {
                        if !matches!(name, "lamp_l" | "lamp_r") {
                            continue;
                        }
                        let at = world[n].transform_point3(Vec3::new(
                            a[0] as f32,
                            a[1] as f32,
                            a[2] as f32,
                        ));
                        spec.lamps.push(Lamp {
                            point: [round(at.x), round(at.y), round(at.z)],
                            aim: Some([1.0, 0.0, -0.08]),
                            kind: "head".into(),
                            group: None,
                            body: body.clone(),
                            name: Some(if name == "lamp_l" { "HeadL" } else { "HeadR" }.into()),
                        });
                    }
                }
                k @ ("work_light" | "beacon") => {
                    lamp_no += 1;
                    spec.lamps.push(Lamp {
                        point: [round(at.x), round(at.y), round(at.z)],
                        aim: (k == "work_light").then(|| {
                            // The way its lens faces, a little down.
                            let a = world[n].transform_vector3(
                                vs_parts::custom::euler_quat(d.rotation_deg) * Vec3::X,
                            );
                            [round(a.x), round(a.y), round(a.z.min(-0.1) - 0.15)]
                        }),
                        kind: if k == "beacon" { "beacon" } else { "work" }.into(),
                        group: None,
                        body: body.clone(),
                        name: Some(format!(
                            "{}{}{lamp_no}",
                            node_name(&p.name),
                            if k == "beacon" { "Beacon" } else { "Light" }
                        )),
                    });
                }
                _ => {}
            }
        }
    }
    // A truck's headlamps, drawn by hand: the outermost pale lens each side
    // at the very front.
    if class.contains("truck") && !spec.lamps.iter().any(|l| l.kind == "head") {
        let pale = |i: usize| {
            scene.materials.get(i).is_some_and(|mt| {
                let (c, n) = (mt.base_color, low(&mt.name));
                c[..3].iter().all(|v| *v > 0.3)
                    && ["lens", "lamp", "light"].iter().any(|w| n.contains(w))
            })
        };
        let mut front = f32::MIN;
        let mut pts: Vec<(usize, Vec3)> = Vec::new();
        for (n, w) in world.iter().enumerate() {
            for s in &scene.nodes[n].surfaces {
                for q in &s.mesh.positions {
                    let q = w.transform_point3(Vec3::from(*q));
                    front = front.max(q.x);
                    if pale(s.material) {
                        pts.push((n, q));
                    }
                }
            }
        }
        for side in [1.0f32, -1.0] {
            let far = pts
                .iter()
                .filter(|(_, q)| q.x > front - 0.9 && q.y * side > 0.3)
                .max_by(|a, b| (a.1.y * side).total_cmp(&(b.1.y * side)));
            if let Some((n, q)) = far {
                spec.lamps.push(Lamp {
                    point: [round(q.x + 0.01), round(q.y - side * 0.08), round(q.z)],
                    aim: Some([1.0, 0.0, -0.08]),
                    kind: "head".into(),
                    group: None,
                    body: m
                        .parts
                        .iter()
                        .position(|p| node(&p.name) == Some(*n))
                        .map(|i| body_of[i].clone())
                        .filter(|b| b != "Chassis"),
                    name: Some(if side > 0.0 { "HeadL" } else { "HeadR" }.into()),
                });
                est.push(format!(
                    "lamps (head {})",
                    if side > 0.0 { "left" } else { "right" }
                ));
            }
        }
    }
    // Tail lamps: the outermost red glass each side at the very back.
    if matches!(kind, Kind::Wheeled | Kind::Trailer) && !spec.lamps.iter().any(|l| l.kind == "tail")
    {
        let red = |i: usize| {
            scene.materials.get(i).is_some_and(|mt| {
                let c = mt.base_color;
                mt.finish == vs_scene::Finish::Glass && c[0] > 0.2 && c[1] < 0.1 && c[2] < 0.1
            })
        };
        let mut pts: Vec<(usize, Vec3)> = Vec::new();
        let mut rear = f32::MAX;
        for (n, w) in world.iter().enumerate() {
            for s in &scene.nodes[n].surfaces {
                for q in &s.mesh.positions {
                    let q = w.transform_point3(Vec3::from(*q));
                    rear = rear.min(q.x);
                    if red(s.material) {
                        pts.push((n, q));
                    }
                }
            }
        }
        // Tail lamps sit low; red marker lamps along a body's top rail don't
        // count while there are any lower down.
        if pts.iter().any(|(_, q)| q.x < rear + 0.6 && q.z < 1.6) {
            pts.retain(|(_, q)| q.z < 1.6);
        }
        for side in [1.0f32, -1.0] {
            let far = pts
                .iter()
                .filter(|(_, q)| q.x < rear + 0.6 && q.y * side > 0.1)
                .max_by(|a, b| (a.1.y * side).total_cmp(&(b.1.y * side)));
            if let Some((n, q)) = far {
                spec.lamps.push(Lamp {
                    point: [round(q.x - 0.01), round(q.y - side * 0.05), round(q.z)],
                    aim: Some([-1.0, 0.0, 0.0]),
                    kind: "tail".into(),
                    group: None,
                    body: m
                        .parts
                        .iter()
                        .position(|p| node(&p.name) == Some(*n))
                        .map(|i| body_of[i].clone())
                        .filter(|b| b != "Chassis"),
                    name: Some(if side > 0.0 { "TailL" } else { "TailR" }.into()),
                });
                est.push(format!(
                    "lamps ({})",
                    if side > 0.0 {
                        "tail left"
                    } else {
                        "tail right"
                    }
                ));
            }
        }
    }
    // A pin that stands upright and has no cylinder (a boom's swing post):
    // a motor on a spare lever, so it doesn't swing loose.
    for p in m.parts.iter().skip(1) {
        let Some(h) = &p.hinge else { continue };
        let b = node_name(&p.name);
        if h.axis[2].abs() > 0.9
            && (h.max_deg - h.min_deg) < 359.0
            && swing_body.as_deref() != Some(b.as_str())
            && !wheel_parts.iter().any(|w| w.name == p.name)
            // It carries something that moves; a door or gate doesn't.
            && (m.parts.iter().any(|q| q.parent.as_deref() == Some(p.name.as_str()) && q.hinge.is_some())
                || m.cylinders.iter().any(|c| c.from == p.name || c.to == p.name))
            && !m
                .cylinders
                .iter()
                .any(|c| crate::cyl::turns(scene, c).contains(&node(&p.name).unwrap_or(usize::MAX)))
        {
            spec.motors.insert(
                b.clone(),
                Motor {
                    lever: "aux1".into(),
                    deg_per_s: 25.0,
                    torque_nm: (total.max(500.0) * scale * 1.0)
                        .clamp(300.0, 500_000.0)
                        .round(),
                    flow_m3s: 0.0003,
                },
            );
            est.push(format!("motors.{b}"));
        }
    }
    // Cylinders: the lever from the name.
    for c in &m.cylinders {
        let n = low(&c.name);
        let lever = [
            "swing", "boom", "stick", "arm", "bucket", "blade", "tip", "steer", "thumb", "lift",
        ]
        .iter()
        .find(|w| n.contains(*w))
        .copied()
        .map(|w| match w {
            "arm" if class.contains("loader") => "boom",
            "arm" => "stick",
            // A loader's arms are lifted, a blade too.
            "lift" if class.contains("loader") => "boom",
            "lift" => "aux1",
            // ("swing" is the house's slew.)
            "thumb" | "swing" => "aux1",
            w => w,
        })
        .unwrap_or("aux1");
        // Whatever it is called, the cylinder under a dump body tips it.
        let tips = bed.is_some_and(|(i, _)| c.from == m.parts[i].name || c.to == m.parts[i].name)
            || (truck || kind == Kind::Trailer)
                && ["hoist", "lift", "dump"].iter().any(|w| n.contains(w));
        let lever = if tips { "tip" } else { lever };
        spec.cylinders.insert(
            c.name.clone(),
            Cylinder {
                bore: c.bore,
                rod: c.rod,
                lever: Some(c.lever.clone().unwrap_or_else(|| lever.to_string())),
                reverse: false,
                pair: c.pair.clone(),
            },
        );
        est.push(format!("cylinders.{}.lever", c.name));
    }
    // Hydraulics, sized by weight.
    let kg = total.max(500.0) * scale;
    if !m.cylinders.is_empty() || swing_body.is_some() {
        let (pressure, flow) = if kind == Kind::Trailer {
            // A 12 V pump in the tongue box: up in about half a minute.
            (19_000_000.0, 0.00025)
        } else if truck {
            // A gear pump on the gearbox.
            (16_000_000.0, 0.0012)
        } else {
            // About 25 L/min for each tonne (a 3.5 t excavator pumps about 90).
            (25_000_000.0, 0.0003 + kg / 1000.0 * 0.00035)
        };
        spec.system_pressure = Some(pressure);
        spec.pump_flow = Some((flow * 1e5).round() / 1e5);
        est.extend(["system_pressure".into(), "pump_flow".into()]);
    }
    if let Some(b) = swing_body {
        spec.motors.insert(
            b.clone(),
            Motor {
                lever: "swing".into(),
                deg_per_s: 50.0,
                torque_nm: (kg * 1.8).clamp(500.0, 2_000_000.0).round(),
                flow_m3s: 0.0005,
            },
        );
        est.push(format!("motors.{b}"));
    }
    // A tracked machine's engine and travel, by weight where nothing is
    // known: about 5.3 kW a tonne, two travel speeds, pull near its weight.
    if kind == Kind::Tracked && known.engine_kw.is_none() {
        let t = kg / 1000.0;
        let kw = (t * 5.3).max(8.0);
        let small = t < 8.0;
        spec.machine.insert(
            "engine".into(),
            json!({
                "power": (kw * 1000.0).round(),
                "governed_rpm": if small { 2400.0 } else { 2000.0 },
                "idle_rpm": if small { 1100.0 } else { 900.0 },
                "travel_kmh": if small { [2.6, 4.6] } else { [3.2, 5.5] },
                "tractive_kn": (t * 8.5 * 10.0).round() / 10.0,
                "travel_kw": (kw * 0.75 * 10.0).round() / 10.0,
            }),
        );
        est.push("machine.engine".into());
    }
    if truck {
        spec.machine = crate::numbers::truck(kg, known.engine_kw);
        if articulated {
            crate::numbers::hauler(&mut spec.machine, kg, known.engine_kw);
        }
        est.push("machine".into());
    } else if kind == Kind::Trailer {
        spec.machine = crate::numbers::trailer(kg);
        est.push("machine".into());
    }
    // A loader's axles are bolted to its frames: nothing springs but the tyres.
    if kind == Kind::Wheeled && !spec.machine.contains_key("suspension") {
        spec.machine.insert(
            "suspension".into(),
            json!({ "static_front": 0.04, "static_rear": 0.04, "damping": 0.35, "travel": 0.06, "tyre_deflection": 0.05, "wheel_inertia": r3((kg / 300.0).clamp(1.0, 80.0)) }),
        );
        est.push("machine.suspension".into());
    }
    // The dump body as the game fills and tips it.
    if let Some((bi, k)) = bed {
        if let Detail::HaulBody(d) = &m.parts[bi].details[k].kind {
            if let Some(at) = detail_at(bi, k, Vec3::new(-0.4, 0.0, d.floor as f32 + 0.012)) {
                let body = body_of[bi].clone();
                spec.places.insert(
                    "BED_Floor".into(),
                    Place {
                        point: [round(at.x), round(at.y), round(at.z)],
                        body: Some(body.clone()),
                    },
                );
                let v = json!({
                    "node": "BED_Floor", "body": body, "length": r3(d.front + 0.4), "width": r3(d.width - 0.08),
                    "height": r3(0.8 * d.height), "tail_lip": r3(d.tail_rise),
                    // (The game tips no bed further than 60 degrees.)
                    "tip": { "pin": format!("PIN_{body}"), "lever": "tip", "max_deg": 60.0, "tail_open_deg": 25, "control": "hold" }
                });
                spec.sheet.insert("bed".into(), v);
                est.push("sheet.bed".into());
            }
        }
        if let Detail::DumpBody(d) = &m.parts[bi].details[k].kind {
            let floor = d.sill + 0.012 + d.floor_rake_deg.to_radians().tan() * d.length;
            let tail = Vec3::new(-(d.length as f32), 0.0, floor as f32);
            if let (Some(at), Some(h)) = (detail_at(bi, k, tail), &m.parts[bi].hinge) {
                let body = body_of[bi].clone();
                spec.places.insert(
                    "BED_Floor".into(),
                    Place {
                        point: [round(at.x), round(at.y), round(at.z)],
                        body: Some(body.clone()),
                    },
                );
                let max = h
                    .max_deg
                    .abs()
                    .max(h.min_deg.abs())
                    .clamp(5.0, 60.0)
                    .round();
                let mut v = json!({
                    "node": "BED_Floor", "body": body, "length": r3(d.length), "width": r3(d.width - 0.024),
                    "height": r3(d.height), "tail_lip": 0.05,
                    "tip": { "pin": format!("PIN_{body}"), "lever": "tip", "max_deg": max, "tail_open_deg": 6, "control": "hold" }
                });
                if let Some((gi, _)) =
                    gate.filter(|g| spec.bodies.get(&body_of[g.0]).is_some_and(|b| b.drawn))
                {
                    v["tailgate"] = json!({ "body": body_of[gi], "max_deg": 100, "swing": "free", "locked": false });
                }
                spec.sheet.insert("bed".into(), v);
                est.push("sheet.bed".into());
            }
        }
    }
    if let Some(b) = ball {
        spec.places.insert(
            "HITCH_Ball".into(),
            Place {
                point: [round(b.x), 0.0, round(b.z)],
                body: None,
            },
        );
        let mut hitch = json!({ "node": "HITCH_Ball", "type": "ball" });
        // The jack: a part named for it, its leg's top 0.9 m up at most.
        let jack = m
            .parts
            .iter()
            .find(|p| has(p, &["jack"]))
            .and_then(|p| node(&p.name));
        if let Some(n) = jack {
            let mut top = Vec3::splat(f32::MIN);
            for q in scene.nodes[n]
                .surfaces
                .iter()
                .flat_map(|s| &s.mesh.positions)
            {
                top = top.max(world[n].transform_point3(Vec3::from(*q)));
            }
            let c = world[n].transform_point3(area(scene, n).1);
            let z = top.z.min(0.9);
            spec.places.insert(
                "JACK_Side".into(),
                Place {
                    point: [round(c.x), round(c.y), round(z)],
                    body: None,
                },
            );
            hitch["jack"] = json!("JACK_Side");
            hitch["jack_m"] = json!(round(z));
        }
        spec.sheet.insert("hitch".into(), hitch);
        est.push("sheet.hitch (check the ball's place in the coupler)".into());
    }
    // Spec numbers known from the research.
    if let Some(kw) = known.engine_kw.filter(|_| !truck) {
        let mut engine = serde_json::Map::new();
        engine.insert(
            if kind == Kind::Tracked {
                "power".into()
            } else {
                "power_w".into()
            },
            json!(kw * 1000.0),
        );
        spec.machine
            .insert("engine".into(), serde_json::Value::Object(engine));
    }
    spec.fuel_tank_l = known.fuel_l;
    spec.controls = (kind != Kind::Trailer).then(|| {
        if kind == Kind::Tracked
            && (class.contains("excavator") || spec.motors.values().any(|mo| mo.lever == "swing"))
        {
            "excavator"
        } else if class.contains("truck") {
            "truck"
        } else if class.contains("loader") {
            "loader"
        } else {
            "pickup"
        }
        .to_string()
    });
    spec.shelf = Some(
        if class.contains("excavator") {
            "excavator"
        } else if class.contains("trailer") || kind == Kind::Trailer {
            "trailer"
        } else if class.contains("truck") && articulated {
            "adt"
        } else if class.contains("truck") {
            "truck"
        } else if class.contains("loader") {
            "loader"
        } else {
            ""
        }
        .to_string(),
    )
    .filter(|s| !s.is_empty());
    spec.estimated = est;
    spec
}

fn round(v: f32) -> f64 {
    ((v as f64) * 1000.0).round() / 1000.0
}

fn r3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}
