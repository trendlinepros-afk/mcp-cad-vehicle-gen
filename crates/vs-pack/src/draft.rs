//! A first game block worked out from the model (and the researched spec,
//! when there is one), every guess marked as an estimate, for Claude to
//! check and correct.

use std::collections::BTreeMap;

use glam::Vec3;
use serde_json::json;
use vs_parts::custom::CustomMachine;
use vs_scene::Scene;

use crate::spec::{id_ok, node_name, Body, Cylinder, GameSpec, Kind, Lamp, Motor, Seat, Wheel};

/// What the research found, where it helps.
#[derive(Debug, Clone, Default)]
pub struct Known {
    pub operating_weight_t: Option<f64>,
    pub engine_kw: Option<f64>,
    pub fuel_l: Option<f64>,
    /// The machine class ("excavator", "dump_truck", "trailer"...).
    pub class: String,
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
    let kind = if class.contains("trailer") {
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
    let total: f64 = masses.values().sum();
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
    // Centre of mass: the bodies' middles, by mass.
    let mut com = Vec3::ZERO;
    let mut sum = 0.0;
    let world = scene.world_transforms(&scene.default_pose());
    for (i, p) in m.parts.iter().enumerate() {
        if let (Some(n), Some(kg)) = (node(&p.name), masses.get(&body_of[i])) {
            let c = world[n].transform_point3(Vec3::ZERO);
            com += c * (*kg as f32);
            sum += *kg;
        }
    }
    if sum > 0.0 {
        let c = com / sum as f32;
        spec.com = Some([round(c.x), round(c.y), round(c.z)]);
        est.push("com".into());
    }
    // Wheels.
    for p in &wheel_parts {
        if let Some(n) = node(&p.name) {
            let c = world[n].transform_point3(Vec3::ZERO);
            let front = c.x > 0.0;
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
                frame: None,
                radius: None,
                width: None,
                duals: false,
                oscillate_deg: None,
            });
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
        if let Some(n) = seat.or(cab) {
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
    // Lamps on parts called lamp or light.
    for p in m
        .parts
        .iter()
        .filter(|p| has(p, &["lamp", "light", "beacon"]))
    {
        if let Some(n) = node(&p.name) {
            let c = world[n].transform_point3(Vec3::ZERO);
            let i = m.parts.iter().position(|x| x.name == p.name).unwrap();
            spec.lamps.push(Lamp {
                point: [round(c.x), round(c.y), round(c.z)],
                aim: Some(if c.x >= 0.0 {
                    [1.0, 0.0, -0.2]
                } else {
                    [-1.0, 0.0, -0.2]
                }),
                kind: if has(p, &["beacon"]) {
                    "beacon".into()
                } else if has(p, &["head"]) {
                    "head".into()
                } else {
                    "work".into()
                },
                group: None,
                body: Some(body_of[i].clone()).filter(|b| b != "Chassis"),
                name: Some(node_name(&p.name)),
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
                "operator_station" | "seat" if kind != Kind::Trailer && spec.seat.is_none() => {
                    let side = if at.y >= 0.0 { 1.0 } else { -1.0 };
                    spec.seat = Some(Seat {
                        point: [round(at.x), round(at.y), round(at.z + 0.12)],
                        camera: [round(at.x + 0.05), round(at.y), round(at.z + 0.78)],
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
                k @ ("work_light" | "beacon") => {
                    lamp_no += 1;
                    spec.lamps.push(Lamp {
                        point: [round(at.x), round(at.y), round(at.z)],
                        aim: (k == "work_light").then_some(if at.x >= 0.0 {
                            [1.0, 0.0, -0.25]
                        } else {
                            [-1.0, 0.0, -0.25]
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
    // A pin that stands upright and has no cylinder (a boom's swing post):
    // a motor on a spare lever, so it doesn't swing loose.
    for p in m.parts.iter().skip(1) {
        let Some(h) = &p.hinge else { continue };
        let b = node_name(&p.name);
        if h.axis[2].abs() > 0.9
            && (h.max_deg - h.min_deg) < 359.0
            && swing_body.as_deref() != Some(b.as_str())
            && !wheel_parts.iter().any(|w| w.name == p.name)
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
            "boom", "stick", "arm", "bucket", "blade", "tip", "steer", "thumb",
        ]
        .iter()
        .find(|w| n.contains(*w))
        .map(|w| match *w {
            "arm" => "stick",
            "thumb" => "aux1",
            w => w,
        })
        .unwrap_or("aux1");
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
        spec.system_pressure = Some(25_000_000.0);
        // About 25 L/min for each tonne (a 3.5 t excavator pumps about 90).
        spec.pump_flow = Some(((0.0003 + kg / 1000.0 * 0.00035) * 1e5).round() / 1e5);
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
    // Spec numbers known from the research.
    if let Some(kw) = known.engine_kw {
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
