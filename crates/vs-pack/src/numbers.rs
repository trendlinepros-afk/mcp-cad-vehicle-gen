//! The names the game reads in a spec sheet's `machine` block, and in the
//! sections a dump body and a trailer need: what each means, for the AI
//! that fills them in, and a check that names nothing else.

use serde_json::{Map, Value};

use crate::spec::{GameSpec, Kind};

/// Which machines read a field.
#[derive(Clone, Copy, PartialEq, Eq)]
enum For {
    /// Driven on wheels as a pickup or a truck.
    Road,
    /// Road machines and trailers.
    Wheels,
    /// Loaders (also a compact track loader).
    Loader,
    Tracked,
}

/// Name (nested ones with a dot), who reads it, meaning.
const FIELDS: &[(&str, For, &str)] = &[
    ("mass", For::Wheels, "kg, the whole machine empty (left out: the bodies' sum)"),
    ("com", For::Wheels, "added from the block's own `com`"),
    ("wheel_radius", For::Wheels, "m (from the wheels)"),
    ("tyre_width", For::Wheels, "m, one tyre (from the wheels)"),
    ("track", For::Wheels, "m, left to right wheel centres (from the wheels)"),
    ("wheelbase", For::Road, "m (from the wheels)"),
    ("front_share", For::Road, "0 to 1, share of the weight on the front axle"),
    ("engine.power_w", For::Road, "W, at most 2,000,000"),
    ("engine.peak_torque_nm", For::Road, "N m"),
    ("engine.peak_rpm", For::Road, "rpm of the peak torque, one number or [from, to]"),
    ("engine.max_rpm", For::Road, "rpm, governed speed"),
    ("engine.idle_rpm", For::Road, "rpm"),
    ("engine.friction_nm", For::Road, "N m"),
    ("engine.inertia", For::Road, "kg m2"),
    ("gears", For::Road, "gearbox ratios only, first to top, 0.2 to 20 each"),
    ("reverse", For::Road, "gearbox ratio, positive"),
    ("final_drive", For::Road, "axle ratio, 1 to 60; overall = gear x final_drive"),
    ("low_range", For::Road, "transfer case ratio"),
    ("converter.stall_rpm", For::Road, "rpm"),
    ("converter.stall_ratio", For::Road, "torque ratio at stall"),
    ("converter.coupling_sr", For::Road, "speed ratio where it couples"),
    ("converter.lockup_kmh", For::Road, "km/h"),
    ("road_speed_limit_kmh", For::Road, "km/h, governed top speed"),
    ("max_steer_deg", For::Road, "degrees"),
    ("steer_ratio", For::Road, "steering wheel to road wheel"),
    ("brake_nm.front", For::Road, "N m per axle"),
    ("brake_nm.rear", For::Wheels, "N m per axle (a trailer: per wheel)"),
    ("park_brake_nm", For::Wheels, "N m"),
    ("drag_area", For::Road, "m2, Cd x frontal area"),
    ("suspension.static_front", For::Wheels, "m the front springs are pressed in standing empty (0.05 to 0.11)"),
    ("suspension.static_rear", For::Wheels, "m, the same at the rear"),
    ("suspension.damping", For::Wheels, "share of critical damping (0.3 to 0.4)"),
    ("suspension.travel", For::Wheels, "m (0.10 to 0.17)"),
    ("suspension.tyre_deflection", For::Wheels, "m (0.02 to 0.04)"),
    ("suspension.wheel_inertia", For::Wheels, "kg m2 (trailer 1.2 to 1.6, truck 10 to 22)"),
    ("engine.power", For::Tracked, "W"),
    ("engine.governed_rpm", For::Tracked, "rpm"),
    ("engine.idle_rpm", For::Tracked, "rpm"),
    ("engine.travel_kmh", For::Tracked, "[low, high] km/h"),
    ("engine.tractive_kn", For::Tracked, "kN"),
    ("engine.travel_kw", For::Tracked, "kW for the travel motors"),
    ("tracks", For::Tracked, "width, yc, xe, re, belt_t, roller_r, roller_x, pitch, belly: added from the model's tracks"),
    ("engine.power", For::Loader, "W"),
    ("engine.peak_torque", For::Loader, "N m"),
    ("engine.governed_rpm", For::Loader, "rpm"),
    ("engine.idle_rpm", For::Loader, "rpm"),
    ("engine.stall_ratio", For::Loader, "converter torque ratio at stall"),
    ("gears", For::Loader, "gearbox ratios only"),
    ("reverse", For::Loader, "gearbox ratio"),
    ("final_drive", For::Loader, "axle ratio with the hub reduction"),
    ("masses_kg", For::Loader, "{Rear, Front, Arm, Bucket} kg"),
    ("cylinders", For::Loader, "{Lift, Tilt, Steer}: {bore, rod, closed, stroke, count, spool_flow}"),
    ("system_pressure", For::Loader, "Pa"),
    ("pump_flow", For::Loader, "m3/s"),
    ("tyres", For::Loader, "the tyres"),
    ("limits_deg", For::Loader, "joint limits"),
    ("zbar", For::Loader, "the linkage"),
    ("bucket", For::Loader, "{width, cavity, edge_tip}"),
];

/// Names often written for the ones the game reads.
const INSTEAD: &[(&str, &str)] = &[
    ("engine.governed_rpm", "engine.max_rpm"),
    ("engine.power", "engine.power_w"),
    ("engine.power_kw", "engine.power_w (in W)"),
    ("engine.torque_nm", "engine.peak_torque_nm"),
    ("engine.peak_torque", "engine.peak_torque_nm"),
    ("engine.gears", "gears, at the top of machine"),
    ("engine.reverse", "reverse, at the top of machine"),
    ("engine.final_drive", "final_drive, at the top of machine"),
    ("travel_kmh", "road_speed_limit_kmh"),
    ("top_speed_kmh", "road_speed_limit_kmh"),
    ("suspension.travel_m", "suspension.travel"),
    (
        "suspension.spring_n_m",
        "suspension.static_front and static_rear",
    ),
    ("suspension.damper_n_s_m", "suspension.damping"),
    ("brake_nm", "brake_nm: {front, rear}"),
    ("mass_kg", "mass"),
];

fn reads(kind: Kind, controls: &str, f: For) -> bool {
    let loader = matches!(controls, "loader" | "ctl");
    match kind {
        Kind::Trailer => f == For::Wheels,
        Kind::Wheeled if loader => f != For::Tracked,
        Kind::Wheeled => matches!(f, For::Road | For::Wheels),
        Kind::Tracked if loader => f != For::Road,
        Kind::Tracked => f == For::Tracked,
        Kind::Attachment => true,
    }
}

/// Fields of the `machine` block the game has no name for (each does
/// nothing), and a tipping body without its bed: worth saying before the
/// export.
pub fn unknown(spec: &GameSpec) -> Vec<String> {
    if spec.kind == Kind::Attachment {
        return Vec::new();
    }
    let controls = spec.controls.as_deref().unwrap_or("");
    let known: Vec<&str> = FIELDS
        .iter()
        .filter(|(_, f, _)| reads(spec.kind, controls, *f))
        .map(|(n, _, _)| *n)
        .chain(["mass", "com"])
        .collect();
    let mut out = Vec::new();
    let mut bad = |name: String| {
        let hint = INSTEAD
            .iter()
            .find(|(n, w)| {
                *n == name && known.iter().any(|k| w.starts_with(k) || k.starts_with(*n))
            })
            .map(|(_, w)| format!(": write {w}"))
            .unwrap_or_default();
        out.push(format!(
            "machine.{name} is no field of the spec sheet for this kind of machine, so the game takes no notice of it{hint}"
        ));
    };
    for (k, v) in &spec.machine {
        let group = known
            .iter()
            .any(|n| n.split_once('.').is_some_and(|(g, _)| g == k));
        match (known.contains(&k.as_str()), group, v.as_object()) {
            (true, _, _) => {}
            (false, true, Some(o)) => {
                for x in o.keys() {
                    let name = format!("{k}.{x}");
                    if !known.contains(&name.as_str()) {
                        bad(name);
                    }
                }
            }
            _ => bad(k.clone()),
        }
    }
    if spec.sheet.get("bed").is_none()
        && spec
            .cylinders
            .values()
            .any(|c| c.lever.as_deref() == Some("tip"))
    {
        out.push("a cylinder on the tip lever but no sheet.bed: the body tips but holds no dirt (get_schema of `game_numbers` has the bed's fields)".into());
    }
    out
}

/// What a dump body's and a trailer's sections still lack, before the game
/// or the checker says so.
pub fn sections(spec: &GameSpec) -> Vec<String> {
    let mut out = Vec::new();
    let place = |v: Option<&Value>, prefix: &str| -> bool {
        v.and_then(Value::as_str)
            .is_some_and(|n| n.starts_with(prefix) && spec.places.contains_key(n))
    };
    if let (Kind::Trailer, Some(h)) = (spec.kind, spec.sheet.get("hitch")) {
        if !place(h.get("node"), "HITCH_") {
            out.push("sheet.hitch.node: the name of a HITCH_ place given in `places` (hitch: {\"node\": \"HITCH_Ball\", \"type\": \"ball\"})".into());
        }
        if h.get("jack").is_some() && !place(h.get("jack"), "JACK_") {
            out.push("sheet.hitch.jack: the name of a JACK_ place given in `places`".into());
        }
    }
    if let Some(b) = spec.sheet.get("bed") {
        if !place(b.get("node"), "BED_") {
            out.push("sheet.bed.node: the name of a BED_ place given in `places` (the floor, middle of its tail edge)".into());
        }
        for k in ["length", "width", "height"] {
            if b.get(k).and_then(Value::as_f64).is_none() {
                out.push(format!("sheet.bed.{k} (inside, m)"));
            }
        }
    }
    if let Some(t) = spec.sheet.get("tow") {
        if !place(t.get("node"), "TOW_") {
            out.push("sheet.tow.node: the name of a TOW_ place given in `places`".into());
        }
    }
    out
}

/// The names, in words, for get_schema.
pub fn doc() -> String {
    let mut s = String::from(
        "The spec sheet's numbers, as the game names them. Leave out what you don't know (the game takes the value of the machine whose `controls` it uses); a name not listed here does nothing.\n\n`machine` in the game block, nested ones written nested ({\"engine\": {\"power_w\": 190000}}):\n",
    );
    for (title, f) in [
        (
            "Wheeled machine with `controls` pickup, truck or semi",
            For::Road,
        ),
        (
            "The same and trailers (a trailer reads only these)",
            For::Wheels,
        ),
        ("Tracked machine", For::Tracked),
        ("With `controls` loader", For::Loader),
    ] {
        s.push_str(&format!("{title}:\n"));
        for (n, x, d) in FIELDS {
            if *x == f {
                s.push_str(&format!("- {n}: {d}\n"));
            }
        }
    }
    s.push_str(
        r#"
`sheet` sections, for a body that tips and for a trailer:
- bed: {"node": "BED_Floor" (a place: the floor, middle of its tail edge), "body": the tipping body's name, "length", "width", "height": inside, m, "tail_lip": 0.05, "tip": {"pin": "PIN_<Body>", "lever": "tip", "max_deg": 5 to 60, "tail_open_deg": 6, "control": "hold"}, "tailgate": {"body": a body marked "drawn": true, "max_deg": 100, "swing": "free", "locked": false}}. Without a bed the body holds no dirt. The hoist cylinder's lever is the tip lever.
- hitch (trailers): {"node": "HITCH_Ball" (a place: the ball's middle in the coupler), "type": ball | eye | kingpin, "jack": "JACK_Side" (a place: the top of the jack's leg), "jack_m": 0 to 1.5, from there down to its foot, "jack_travel_m", "jack_stow_m": 0 to 0.6, "jack_leg": a drawn body}.
- tow: {"node": "TOW_Ball" (a place), "type": ball | pintle | eye}.
A trailer's wheels are all "axle": "rear", with no steer or driven; its weight on the tongue comes from `com`: 10 to 15 % of the way from the axles' middle to the ball. duals: true on a wheel drawn as a pair, with `width` one tyre's.

A road truck, single axle, empty, as a start:
{"front_share": 0.5, "engine": {"power_w": 190000, "peak_torque_nm": 1000, "peak_rpm": 1400, "max_rpm": 2300, "idle_rpm": 700}, "gears": [6.0, 3.6, 2.2, 1.4, 1.0, 0.78], "reverse": 6.0, "final_drive": 5.3, "road_speed_limit_kmh": 95, "max_steer_deg": 38, "brake_nm": {"front": 9000, "rear": 12000}, "park_brake_nm": 12000, "drag_area": 6.0, "suspension": {"static_front": 0.1, "static_rear": 0.1, "damping": 0.35, "travel": 0.15, "tyre_deflection": 0.03, "wheel_inertia": 10}}
A tandem trailer:
{"brake_nm": {"rear": 1800}, "park_brake_nm": 1800, "suspension": {"static_front": 0.05, "static_rear": 0.05, "damping": 0.3, "travel": 0.1, "tyre_deflection": 0.02, "wheel_inertia": 1.2}}
"#,
    );
    s
}

/// Typical `machine` numbers for a road truck of this empty weight.
pub fn truck(mass_kg: f64, engine_kw: Option<f64>) -> Map<String, Value> {
    let kw = engine_kw.unwrap_or((mass_kg / 1000.0 * 28.0).clamp(90.0, 380.0));
    let axle = mass_kg * 1.6;
    let v = serde_json::json!({
        "front_share": 0.5,
        "engine": { "power_w": (kw * 1000.0).round(), "peak_torque_nm": (kw * 5.4).round(),
                    "peak_rpm": 1400, "max_rpm": 2300, "idle_rpm": 700 },
        "gears": [6.0, 3.6, 2.2, 1.4, 1.0, 0.78], "reverse": 6.0, "final_drive": 5.3,
        "road_speed_limit_kmh": 95, "max_steer_deg": 38,
        "brake_nm": { "front": (axle * 0.85).round(), "rear": (axle * 1.15).round() },
        "park_brake_nm": (axle * 1.15).round(), "drag_area": 6.0,
        "suspension": { "static_front": 0.1, "static_rear": 0.1, "damping": 0.35, "travel": 0.15,
                        "tyre_deflection": 0.03, "wheel_inertia": 10 }
    });
    v.as_object().cloned().unwrap_or_default()
}

/// Turn a road truck's numbers into an articulated hauler's: all wheels
/// driven, steered by the hinge, geared down in the hubs.
pub fn hauler(m: &mut Map<String, Value>, mass_kg: f64, engine_kw: Option<f64>) {
    let kw = engine_kw.unwrap_or((mass_kg / 1000.0 * 11.0).clamp(150.0, 400.0));
    let brake = (mass_kg * 1.2).round();
    m.remove("max_steer_deg");
    let v = serde_json::json!({
        "engine": { "power_w": (kw * 1000.0).round(), "peak_torque_nm": (kw * 7.0).round(),
                    "peak_rpm": 1300, "max_rpm": 2100, "idle_rpm": 800 },
        "gears": [5.35, 3.45, 2.28, 1.52, 1.0, 0.68], "reverse": 5.1, "final_drive": 14.0,
        "road_speed_limit_kmh": 55,
        "brake_nm": { "front": brake, "rear": brake }, "park_brake_nm": (brake * 1.5).round(),
    });
    if let Value::Object(v) = v {
        m.extend(v);
    }
}

/// Typical `machine` numbers for a small road trailer.
pub fn trailer(mass_kg: f64) -> Map<String, Value> {
    let brake = (mass_kg).clamp(500.0, 14_000.0).round();
    let v = serde_json::json!({
        "brake_nm": { "rear": brake }, "park_brake_nm": brake,
        "suspension": { "static_front": 0.05, "static_rear": 0.05, "damping": 0.3, "travel": 0.1,
                        "tyre_deflection": 0.02, "wheel_inertia": 1.2 }
    });
    v.as_object().cloned().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn spec(kind: Kind, controls: Option<&str>, machine: Value) -> GameSpec {
        let mut s = GameSpec::new("some_machine", "Some machine", kind);
        s.controls = controls.map(str::to_owned);
        s.machine = machine.as_object().unwrap().clone();
        s
    }

    #[test]
    fn made_up_fields_are_named_and_real_ones_pass() {
        let s = spec(
            Kind::Wheeled,
            Some("truck"),
            json!({ "engine": { "power_w": 1, "governed_rpm": 2400 }, "travel_kmh": 95, "brake_nm": 14000,
                    "suspension": { "travel": 0.1, "spring_n_m": 1 } }),
        );
        let u = unknown(&s);
        assert_eq!(u.len(), 4, "{u:#?}");
        assert!(u.iter().any(|x| x.contains("write engine.max_rpm")));
        assert!(u.iter().any(|x| x.contains("write road_speed_limit_kmh")));
        for (kind, controls, machine) in [
            (
                Kind::Wheeled,
                Some("truck"),
                Value::Object(truck(6500.0, None)),
            ),
            (Kind::Trailer, None, Value::Object(trailer(1800.0))),
        ] {
            let u = unknown(&spec(kind, controls, machine));
            assert!(u.is_empty(), "{u:?}");
        }
        for text in [
            include_str!("../tests/fixtures/mini_ex_game.json"),
            include_str!("../tests/fixtures/truck_game.json"),
            include_str!("../tests/fixtures/trailer_game.json"),
        ] {
            let s: GameSpec = serde_json::from_str(text).unwrap();
            assert!(unknown(&s).is_empty(), "{:?}", unknown(&s));
            assert!(sections(&s).is_empty(), "{:?}", sections(&s));
        }
    }

    #[test]
    fn a_hitch_without_its_place_is_missing() {
        let mut s = spec(Kind::Trailer, None, json!({}));
        s.sheet
            .insert("hitch".into(), json!({ "place": "HITCH_Ball" }));
        assert!(sections(&s)[0].contains("hitch.node"));
        s.sheet
            .insert("hitch".into(), json!({ "node": "HITCH_Ball" }));
        assert_eq!(sections(&s).len(), 1, "the place itself is missing");
    }
}
