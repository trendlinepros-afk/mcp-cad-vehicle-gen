//! The project's `game` block: what Dirt Digger needs to drive, dig and
//! light a machine that the model alone doesn't say. Saved as `game.json`
//! in the project. Points are in the machine's own coordinates, the same
//! as its parts (X forward, Y left, Z up, metres, at rest); the exporter
//! converts them.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const GAME_FILE: &str = "game.json";

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    #[default]
    Wheeled,
    Tracked,
    Trailer,
    Attachment,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Wheeled => "wheeled",
            Kind::Tracked => "tracked",
            Kind::Trailer => "trailer",
            Kind::Attachment => "attachment",
        }
    }
}

/// One game body: a part of the machine that moves as one.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Body {
    pub mass_kg: Option<f64>,
    /// The machine's parts that make it up (the first hinged one is its
    /// pivot). Parts not listed anywhere join the body of the part they
    /// hang on.
    #[serde(default)]
    pub parts: Vec<String>,
    /// Drawn only: no mass, no collision, no pin of its own (a tailgate
    /// hanging on its hinge, a jack leg, a steering wheel). The game moves
    /// it; its origin is its part's.
    #[serde(default)]
    pub drawn: bool,
}

/// A hydraulic motor turning a pin (an excavator's slew).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Motor {
    pub lever: String,
    pub deg_per_s: f64,
    pub torque_nm: f64,
    pub flow_m3s: f64,
}

/// What the game needs about one of the machine's cylinders. The closed
/// length and stroke come from the model.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Cylinder {
    /// Bore and rod diameters, metres. Default: from the cylinder's own.
    pub bore: Option<f64>,
    pub rod: Option<f64>,
    pub lever: Option<String>,
    #[serde(default)]
    pub reverse: bool,
    /// "parallel" or "crosswise", for two cylinders on one pin.
    pub pair: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Seat {
    /// The driver's hips, eyes, and the place on the ground by the door.
    pub point: [f64; 3],
    pub camera: [f64; 3],
    pub exit: [f64; 3],
    /// The body the cab is on (an excavator's turret). Default: the main body.
    pub body: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Lamp {
    pub point: [f64; 3],
    /// Which way it shines. Default: forward.
    pub aim: Option<[f64; 3]>,
    /// "head", "tail", "work" or "beacon".
    pub kind: String,
    pub group: Option<String>,
    pub body: Option<String>,
    /// Its name after `LAMP_`. Default: kind and number.
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Wheel {
    /// The part drawn as the wheel (its tyre, rim and hub); it turns about
    /// its centre. Its own body in the game. Left out: the game draws a
    /// wheel at `point`.
    pub part: Option<String>,
    /// The wheel's centre, when the game draws the wheel.
    pub point: Option<[f64; 3]>,
    /// Its name after `WHL_`. Default: the part's name, or axle and side.
    pub name: Option<String>,
    /// "front", "rear" or a name of your own.
    pub axle: String,
    #[serde(default)]
    pub steer: bool,
    /// true, false or "4wd".
    #[serde(default)]
    pub driven: Value,
    /// The body it hangs on (articulated machines). Default: the main body.
    pub frame: Option<String>,
    pub radius: Option<f64>,
    pub width: Option<f64>,
    #[serde(default)]
    pub duals: bool,
    pub oscillate_deg: Option<f64>,
}

/// A named place in the game, at a point on a body: hitch, jack, bed floor,
/// tow point, coupler pins, a bucket's cutting edge, a station...
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Place {
    pub point: [f64; 3],
    pub body: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GameSpec {
    /// 4 to 40 of a-z 0-9 _ -.
    pub id: String,
    /// What players see. Never a maker's name or model number.
    pub name: String,
    pub kind: Kind,
    pub controls: Option<String>,
    pub shelf: Option<String>,
    pub price: Option<f64>,
    pub fuel_tank_l: Option<f64>,
    /// Bodies by name. Left out: one per hinged part, named after it.
    #[serde(default)]
    pub bodies: BTreeMap<String, Body>,
    /// Centre of mass, in the machine's own coordinates.
    pub com: Option<[f64; 3]>,
    /// The spec sheet's `machine` numbers (engine, gears, brakes,
    /// suspension, track drive...), named as in the spec sheet reference.
    /// `com` and the track geometry are added from the model.
    #[serde(default)]
    pub machine: serde_json::Map<String, Value>,
    /// Hydraulic motors, by the body they turn.
    #[serde(default)]
    pub motors: BTreeMap<String, Motor>,
    /// By the machine's cylinder names.
    #[serde(default)]
    pub cylinders: BTreeMap<String, Cylinder>,
    pub system_pressure: Option<f64>,
    pub pump_flow: Option<f64>,
    pub seat: Option<Seat>,
    #[serde(default)]
    pub lamps: Vec<Lamp>,
    #[serde(default)]
    pub wheels: Vec<Wheel>,
    /// Places by their full name: "HITCH_Ball", "JACK_Side", "BED_Floor",
    /// "TOW_Ball", "COUPLER_Plate", "EDGE_L", "STN_Panel"...
    #[serde(default)]
    pub places: BTreeMap<String, Place>,
    /// Further spec-sheet sections written as the reference describes them
    /// (hitch, bed, tow, coupler, levers, actions, stations, tiedowns,
    /// ramps, winch, fifth_wheel, steering_wheel, deck...), naming places
    /// and bodies by their game names.
    #[serde(default)]
    pub sheet: serde_json::Map<String, Value>,
    /// Draw a tracked machine's belts as fixed mesh on the main body: they
    /// won't move. Default off: the game draws moving tracks from one shoe,
    /// the sprocket, the idler and a roller, which the export gives it.
    #[serde(default)]
    pub static_tracks: bool,
    /// Values worked out rather than read off a spec sheet.
    #[serde(default)]
    pub estimated: Vec<String>,
}

impl GameSpec {
    /// A start for a new project: everything else is filled in by Claude.
    pub fn new(id: &str, name: &str, kind: Kind) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind,
            controls: None,
            shelf: None,
            price: None,
            fuel_tank_l: None,
            bodies: BTreeMap::new(),
            com: None,
            machine: Default::default(),
            motors: BTreeMap::new(),
            cylinders: BTreeMap::new(),
            system_pressure: None,
            pump_flow: None,
            seat: None,
            lamps: vec![],
            wheels: vec![],
            places: BTreeMap::new(),
            sheet: Default::default(),
            static_tracks: false,
            estimated: vec![],
        }
    }
}

/// A valid pack id: 4 to 40 of a-z 0-9 _ -.
pub fn id_ok(id: &str) -> bool {
    (4..=40).contains(&id.len())
        && id
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-')
}

/// A name usable in the model: letters, digits and _, starting with a letter.
pub fn node_name(s: &str) -> String {
    let mut out = String::new();
    let mut up = true;
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(if up { c.to_ascii_uppercase() } else { c });
            up = false;
        } else {
            up = true;
        }
    }
    if out.is_empty() || !out.as_bytes()[0].is_ascii_alphabetic() {
        out.insert_str(0, "Part");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_and_names() {
        assert!(id_ok("mini_excavator_35"));
        assert!(!id_ok("ab"));
        assert!(!id_ok("Mini"));
        assert_eq!(node_name("boom_cyl"), "BoomCyl");
        assert_eq!(node_name("track frame-l"), "TrackFrameL");
        assert_eq!(node_name("2nd"), "Part2nd");
    }

    #[test]
    fn the_suggested_block_parses() {
        let s: GameSpec = serde_json::from_str(
            r#"{ "id": "mini_excavator_35", "name": "3.5 t Mini Excavator", "kind": "tracked", "controls": "excavator",
                 "bodies": { "Chassis": { "mass_kg": 1500, "parts": ["frame"] } },
                 "motors": { "Turret": { "lever": "swing", "deg_per_s": 54, "torque_nm": 6000, "flow_m3s": 0.0005 } },
                 "cylinders": { "boom_cyl": { "bore": 0.075, "rod": 0.045, "lever": "boom" } },
                 "system_pressure": 24500000, "pump_flow": 0.0015,
                 "seat": { "point": [0.1, 0.35, 1.05], "camera": [0.15, 0.35, 1.75], "exit": [0.1, 1.3, 0.0] },
                 "lamps": [ { "point": [0.4, 0.0, 1.9], "aim": [1, 0, -0.2], "kind": "work" } ],
                 "estimated": ["com"] }"#,
        )
        .unwrap();
        assert!(!s.static_tracks);
        assert_eq!(s.kind, Kind::Tracked);
    }
}
