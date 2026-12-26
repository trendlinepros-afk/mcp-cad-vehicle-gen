//! Machines designed from scratch: every model, of every machine type, is
//! assembled part by part from the reference photos by Claude (over MCP or
//! the in-app chat). There are no whole-machine templates.
//!
//! Each part is one or more shapes (boxes, rounded boxes, cylinders,
//! spheres, extruded profiles, tubes, swept pipes, lathe-turned profiles,
//! bellows) with materials, a position and rotation, an optional parent,
//! and an optional hinge, or it spins with a crawler track. Machine-level
//! components join parts the way real ones do: crawler tracks (a chain of
//! shoes round sprocket and idler) and hydraulic cylinders (barrel and rod
//! on pins between two parts). Positions are in the parent part's frame
//! (its pivot point; the parent's own rotation is not applied to
//! children). Machine axes: X forward, Y left, Z up, metres.

use std::collections::HashMap;
use std::f64::consts::PI;

use serde::{Deserialize, Serialize};
use vs_kernel::{Kernel, Profile, TessellationParams, Transform};
use vs_scene::{Joint, Material, Scene};

use crate::builder::{soften, srgb_to_linear, tube, BuildError, BuildResult, Ctx, NodeBuilder};

/// A shape's axis: "x", "y" or "z" (also accepted as three numbers along
/// one axis, e.g. [0, 0, 1], the form hinges use).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Axis {
    X,
    Y,
    #[default]
    Z,
}

impl schemars::JsonSchema for Axis {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Axis".into()
    }
    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "description": "\"x\", \"y\" or \"z\", or three numbers along one of them ([0, 0, 1])",
            "anyOf": [
                { "type": "string", "enum": ["x", "y", "z"] },
                { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 }
            ]
        })
    }
}

/// Schema for a direction: three numbers or a letter.
pub fn direction_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({
        "description": "three numbers like [0, 1, 0], or \"x\", \"y\", \"z\" (\"-y\" the other way)",
        "anyOf": [
            { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
            { "type": "string", "enum": ["x", "y", "z", "-x", "-y", "-z"] }
        ]
    })
}

impl<'de> Deserialize<'de> for Axis {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = serde_json::Value::deserialize(d)?;
        let letter = |s: &str| match s.trim_start_matches(['-', '+']).to_lowercase().as_str() {
            "x" => Some(Axis::X),
            "y" => Some(Axis::Y),
            "z" => Some(Axis::Z),
            _ => None,
        };
        let found = match &v {
            serde_json::Value::String(s) => letter(s),
            serde_json::Value::Array(a) if a.len() == 3 => {
                let n: Vec<f64> = a.iter().filter_map(|x| x.as_f64()).collect();
                let big: Vec<usize> = (0..n.len()).filter(|&i| n[i].abs() > 1e-6).collect();
                match (n.len(), big.as_slice()) {
                    (3, [0]) => Some(Axis::X),
                    (3, [1]) => Some(Axis::Y),
                    (3, [2]) => Some(Axis::Z),
                    _ => None,
                }
            }
            _ => None,
        };
        found.ok_or_else(|| {
            serde::de::Error::custom(format!(
                "axis {v}: \"x\", \"y\" or \"z\" (or three numbers along one of them, e.g. [0, 0, 1])"
            ))
        })
    }
}

/// A direction: three numbers, or a letter ("x", "-y"...), for hinges and
/// spinning parts.
pub fn direction<'de, D: serde::Deserializer<'de>>(d: D) -> Result<[f32; 3], D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    match &v {
        serde_json::Value::String(s) => {
            let sign = if s.starts_with('-') { -1.0 } else { 1.0 };
            match s.trim_start_matches(['-', '+']).to_lowercase().as_str() {
                "x" => Ok([sign, 0.0, 0.0]),
                "y" => Ok([0.0, sign, 0.0]),
                "z" => Ok([0.0, 0.0, sign]),
                _ => Err(serde::de::Error::custom(format!(
                    "axis {v}: three numbers like [0, 1, 0], or \"x\", \"y\", \"z\" (\"-y\" for the other way)"
                ))),
            }
        }
        _ => <[f32; 3]>::deserialize(v.clone()).map_err(|_| {
            serde::de::Error::custom(format!(
                "axis {v}: three numbers like [0, 1, 0], or \"x\", \"y\", \"z\""
            ))
        }),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Shape {
    /// Box centred on the part position.
    Box {
        size: [f64; 3],
    },
    /// Cylinder centred on the part position, along `axis`.
    Cylinder {
        radius: f64,
        length: f64,
        #[serde(default)]
        axis: Axis,
    },
    Sphere {
        radius: f64,
    },
    /// Closed 2-D outline extruded symmetrically: the outline lies in the
    /// plane normal to `axis` (for axis Y: points are (x, z), a side profile).
    /// `smooth`: the outline is a smooth curve through the points (give a
    /// point twice to keep a sharp corner there); `holes`: outlines cut
    /// through (pin bores); `edge_radius`: truly rounded edges.
    Extrude {
        points: Vec<[f64; 2]>,
        thickness: f64,
        #[serde(default)]
        axis: Axis,
        #[serde(default)]
        smooth: bool,
        #[serde(default)]
        holes: Vec<Vec<[f64; 2]>>,
        #[serde(default)]
        edge_radius: f64,
    },
    /// A bent plate: an open curve through `path` (smooth unless
    /// `smooth: false`; repeat a point for a sharp bend), thickened to
    /// `thickness` and run across `width` along `axis` (bucket wrappers,
    /// fenders, hoods, curved panels, chutes).
    Plate {
        path: Vec<[f64; 2]>,
        thickness: f64,
        width: f64,
        #[serde(default)]
        axis: Axis,
        #[serde(default = "yes")]
        smooth: bool,
        #[serde(default)]
        edge_radius: f64,
    },
    /// A solid through outlines at stations along `axis` (tapered booms,
    /// flared bucket sides, fuel tanks, cab shells). Every section has the
    /// same number of points, in matching order.
    Loft {
        sections: Vec<LoftSection>,
        #[serde(default)]
        axis: Axis,
        #[serde(default = "yes")]
        smooth: bool,
    },
    /// Pipe from `from` to `to` (relative to the part position).
    Tube {
        from: [f64; 3],
        to: [f64; 3],
        radius: f64,
    },
    /// Box with truly rounded edges and corners; `crown` domes the top face
    /// (roofs, cushions), `bulge` bows the sides out. Smooth-shaded.
    RoundedBox {
        size: [f64; 3],
        radius: f64,
        #[serde(default)]
        crown: f64,
        #[serde(default)]
        bulge: f64,
    },
    /// A round section of `radius` swept along a 3-D polyline (bent pipes,
    /// handrails, hoses, wiring looms, welts). Open ends are capped.
    Sweep {
        path: Vec<[f64; 3]>,
        radius: f64,
        #[serde(default)]
        closed: bool,
    },
    /// A (radius, height) profile turned about `axis` (wheels, tyres, hubs,
    /// lenses, knobs, bosses, tanks, exhaust tips). Smooth-shaded.
    Lathe {
        profile: Vec<[f64; 2]>,
        #[serde(default)]
        axis: Axis,
    },
    /// Rubber bellows / gaiter along `axis`, centred on the part position.
    Bellows {
        bottom_radius: f64,
        top_radius: f64,
        height: f64,
        #[serde(default = "folds")]
        folds: usize,
        #[serde(default = "fold_depth")]
        depth: f64,
        #[serde(default)]
        axis: Axis,
    },
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct LoftSection {
    /// Position along the loft's axis.
    pub at: f64,
    pub points: Vec<[f64; 2]>,
}

fn folds() -> usize {
    6
}
fn fold_depth() -> f64 {
    0.008
}

/// One more shape in a part: offset and turned within the part's frame,
/// optionally in its own material.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct SubShape {
    pub shape: Shape,
    #[serde(default)]
    pub position: [f64; 3],
    #[serde(default)]
    pub rotation_deg: [f64; 3],
    /// Defaults to the part's material.
    #[serde(default)]
    pub material: Option<String>,
    #[serde(default)]
    pub fillet: f64,
}

/// Spin with a crawler track (sprockets, idlers, rollers): turns about
/// `axis` (parent frame) as the track runs, at the rate a wheel of `radius`
/// rolling on the chain would.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct SpinWith {
    pub track: String,
    #[serde(default = "y_axis", deserialize_with = "direction")]
    #[schemars(schema_with = "direction_schema")]
    pub axis: [f32; 3],
    pub radius: f64,
}

fn y_axis() -> [f32; 3] {
    [0.0, 1.0, 0.0]
}

/// A crawler track: a chain of shoes (plate, grousers, link rails,
/// bushing) running round the rear and front wheel centres on a pitch line,
/// in the side plane at `y` of `parent`'s frame. It adds a drive input
/// named after the track; parts that `spin_with` it turn with it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct CrawlerTrack {
    pub name: String,
    /// The part whose frame holds the loop (usually the undercarriage).
    pub parent: String,
    /// Rear and front wheel centres (x, z) and their pitch-line radii.
    pub rear: [f64; 2],
    pub front: [f64; 2],
    pub rear_radius: f64,
    pub front_radius: f64,
    pub y: f64,
    pub shoe_width: f64,
    /// Chain pitch (shoe length), about 0.19 m on a 20 t excavator.
    pub shoe_pitch: f64,
    /// Grouser (or rubber lug) tip height above the pitch line; default
    /// 0.55 x pitch for steel, 0.36 x pitch for rubber.
    #[serde(default)]
    pub grouser_height: Option<f64>,
    /// `steel` (a chain of triple-grouser shoes; default),
    /// `single_grouser` (the same chain with one tall bar a shoe: dozers) or `rubber` (a
    /// continuous belt with moulded lugs, for minis).
    #[serde(default)]
    pub style: crate::pieces_under::TrackStyle,
    pub material: String,
}

/// A hydraulic cylinder: barrel pinned to one part, rod pinned to another,
/// staying on both pins as the hinges between them move, whichever way those
/// turn: level (booms, buckets, dump bodies), upright (boom swing, steering
/// across an articulated frame) or lengthwise (blade tilt).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct CustomCylinder {
    pub name: String,
    /// Barrel end: part and pin point in that part's frame.
    pub from: String,
    pub from_point: [f64; 3],
    /// Rod end: part and pin point in that part's frame.
    pub to: String,
    pub to_point: [f64; 3],
    /// Barrel outer radius; the rod is about 60 % of it.
    pub radius: f64,
    /// Held at mid-length by pins on the barrel's sides instead of an eye at
    /// its end: where along the barrel from its closed end, 0.1-0.7
    /// (from_point is then those pins). For a long stroke in a short space.
    #[serde(default)]
    pub trunnion: Option<f64>,
    pub barrel_material: String,
    pub rod_material: String,
    /// Pins and fittings; defaults to the rod material.
    #[serde(default)]
    pub fitting_material: Option<String>,
    /// The real cylinder: bore (piston) and rod diameters, metres. Left
    /// out: worked out from the drawn radius. Closed length and stroke come
    /// from the pin points over the hinges' range.
    #[serde(default)]
    pub bore: Option<f64>,
    #[serde(default)]
    pub rod: Option<f64>,
    /// The control that works it: "boom", "stick", "bucket", "tip",
    /// "steer", "blade", "aux1"...
    #[serde(default)]
    pub lever: Option<String>,
    /// "parallel" or "crosswise": one of a pair working the same pin.
    #[serde(default)]
    pub pair: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct CustomMaterial {
    pub name: String,
    /// sRGB 0-1.
    pub color: [f32; 3],
    #[serde(default = "half")]
    pub roughness: f32,
    #[serde(default)]
    pub metallic: f32,
    #[serde(default = "one")]
    pub opacity: f32,
    #[serde(default = "wear")]
    pub wear: f32,
    #[serde(default)]
    pub finish: vs_scene::Finish,
}

fn half() -> f32 {
    0.5
}
fn one() -> f32 {
    1.0
}
fn wear() -> f32 {
    0.3
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Hinge {
    /// Unit axis in the parent frame (three numbers, or "x"/"-y"...).
    #[serde(deserialize_with = "direction")]
    #[schemars(schema_with = "direction_schema")]
    pub axis: [f32; 3],
    pub min_deg: f32,
    pub max_deg: f32,
    #[serde(default)]
    pub default_deg: f32,
}

/// A part that follows others, turning about Y at its position (its
/// parent's Y): the bars of a linkage. The target is listed before it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Follow {
    /// Its +X points at `point` of part `target` (a bar pinned at both
    /// ends: the bucket's H-link aiming at the side links' far pin).
    Aim { target: String, point: [f64; 3] },
    /// Closes a four-bar linkage: the point [length, 0, 0] stays `reach`
    /// away from `point` of part `target` (bucket side links: target the
    /// bucket, point its link pin, reach the H-link's length). `flip`
    /// picks the other of the two solutions.
    Reach {
        target: String,
        point: [f64; 3],
        length: f64,
        reach: f64,
        #[serde(default)]
        flip: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct CustomPart {
    pub name: String,
    #[serde(default)]
    pub parent: Option<String>,
    /// The part's main shape (optional when `shapes` lists them all).
    #[serde(default)]
    pub shape: Option<Shape>,
    /// Further shapes making up this part (a bracket with its plate and
    /// gussets, a light with housing, lens and bezel).
    #[serde(default)]
    pub shapes: Vec<SubShape>,
    #[serde(default)]
    pub position: [f64; 3],
    /// Rotation of the main `shape` (not of `shapes`, `details` or the parts
    /// on this one), degrees about X, then Y, then Z.
    #[serde(default)]
    pub rotation_deg: [f64; 3],
    pub material: String,
    /// Edge rounding radius (0 = sharp). Applied when the kernel can.
    #[serde(default)]
    pub fillet: f64,
    /// Makes this part move: it turns about `axis` through its position.
    #[serde(default)]
    pub hinge: Option<Hinge>,
    /// Makes this part turn with a crawler track instead (wheels on the
    /// chain).
    #[serde(default)]
    pub spins_with: Option<SpinWith>,
    /// Makes this part follow other parts instead (linkage bars).
    #[serde(default)]
    pub follow: Option<Follow>,
    /// Real-life overlaps with other parts: the only overlaps the
    /// no-clipping rule allows besides this part's own hinge. `pin`: a pin or
    /// shaft through both at `point` (this part's frame) within `radius`;
    /// `slides`: one telescopes inside the other; `meshes`: gears, chains.
    #[serde(default)]
    pub contacts: Vec<CustomContact>,
    /// Ready-made details (bolts, hoses, pins, tyres, lights, seats...)
    /// built from a few sizes; see [`crate::generators::DOC`].
    #[serde(default)]
    pub details: Vec<crate::generators::PartDetail>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct CustomContact {
    /// The other part's name.
    pub with: String,
    #[serde(flatten)]
    pub kind: vs_scene::rules::ContactKind,
}

/// A hose between two parts that move against each other. It leaves each
/// fitting straight along its `dir`, then bends freely; it is drawn again
/// for every pose. Checked at every joint angle: it may hit nothing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct CustomHose {
    pub name: String,
    pub from: HoseEnd,
    pub to: HoseEnd,
    /// Outer diameter (0.015 to 0.03 on most machines).
    pub diameter: f64,
    /// Its length: the slack loops out along both dirs as the ends come
    /// together. Left out: it grows and shrinks with the gap.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<f64>,
    pub material: String,
    /// The crimped fittings at both ends (left out: the hose's material).
    #[serde(default)]
    pub fitting_material: Option<String>,
}

/// One end of a hose: a point on a part with the way the hose leaves it,
/// or a cylinder's port.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(untagged)]
pub enum HoseEnd {
    Part {
        part: String,
        point: [f64; 3],
        dir: [f64; 3],
    },
    Port {
        cylinder: String,
        port: CylinderPort,
    },
}

/// Both ports sit on the barrel near its base eye, facing up.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CylinderPort {
    Base,
    Head,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct CustomMachine {
    pub materials: Vec<CustomMaterial>,
    pub parts: Vec<CustomPart>,
    pub tracks: Vec<CrawlerTrack>,
    pub cylinders: Vec<CustomCylinder>,
    /// Hoses across joints: they bend with the machine.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hoses: Vec<CustomHose>,
    /// 0 = brand new ... 1 = derelict.
    #[serde(default = "condition")]
    pub condition: f32,
}

fn condition() -> f32 {
    0.35
}

impl Default for CustomMachine {
    fn default() -> Self {
        Self {
            materials: Vec::new(),
            parts: Vec::new(),
            tracks: Vec::new(),
            cylinders: Vec::new(),
            hoses: Vec::new(),
            condition: condition(),
        }
    }
}

impl CustomMachine {
    pub fn validate(&self) -> BuildResult<()> {
        let mut names = HashMap::new();
        for (i, p) in self.parts.iter().enumerate() {
            if p.name.trim().is_empty() {
                return Err(BuildError::Param(format!("part {i} has no name")));
            }
            if names.insert(p.name.as_str(), i).is_some() {
                return Err(BuildError::Param(format!(
                    "two parts are named `{}`",
                    p.name
                )));
            }
            let has_material = |m: &str| self.materials.iter().any(|x| x.name == m);
            if !has_material(&p.material) {
                return Err(BuildError::Param(format!(
                    "part `{}`: unknown material `{}`",
                    p.name, p.material
                )));
            }
            if p.shape.is_none() && p.shapes.is_empty() && p.details.is_empty() {
                return Err(BuildError::Param(format!(
                    "part `{}` has no shape (give `shape`, `shapes` or `details`)",
                    p.name
                )));
            }
            for (k, d) in p.details.iter().enumerate() {
                let bad = |what: String| {
                    BuildError::Param(format!(
                        "part `{}`: detail {k} ({}): {what}",
                        p.name,
                        d.kind.name()
                    ))
                };
                let roles = d.kind.roles();
                let mut given: Vec<(&String, &String)> = d.materials.iter().collect();
                given.sort();
                for (role, m) in given {
                    if !roles.contains(&role.as_str()) {
                        return Err(bad(format!(
                            "unknown role `{role}` (roles: {})",
                            roles.join(", ")
                        )));
                    }
                    if !has_material(m) {
                        return Err(bad(format!("unknown material `{m}`")));
                    }
                }
                if d.position
                    .iter()
                    .chain(&d.rotation_deg)
                    .any(|v| !v.is_finite())
                {
                    return Err(bad("position and rotation must be finite".into()));
                }
                crate::generators::expand(&d.kind).map_err(bad)?;
            }
            for s in &p.shapes {
                if let Some(m) = &s.material {
                    if !has_material(m) {
                        return Err(BuildError::Param(format!(
                            "part `{}`: unknown material `{m}`",
                            p.name
                        )));
                    }
                }
            }
            for s in p.shape.iter().chain(p.shapes.iter().map(|s| &s.shape)) {
                check_shape(&p.name, s)?;
            }
            if p.hinge.is_some() && p.spins_with.is_some() {
                return Err(BuildError::Param(format!(
                    "part `{}`: give either a hinge or spins_with, not both",
                    p.name
                )));
            }
            if let Some(f) = &p.follow {
                let (target, sizes) = match f {
                    Follow::Aim { target, .. } => (target, [1.0, 1.0]),
                    Follow::Reach {
                        target,
                        length,
                        reach,
                        ..
                    } => (target, [*length, *reach]),
                };
                if p.hinge.is_some() || p.spins_with.is_some() {
                    return Err(BuildError::Param(format!(
                        "part `{}`: give either follow, a hinge or spins_with",
                        p.name
                    )));
                }
                if !names.contains_key(target.as_str()) || target == &p.name {
                    return Err(BuildError::Param(format!(
                        "part `{}`: follow: list its target `{target}` before it",
                        p.name
                    )));
                }
                if sizes.iter().any(|v| !v.is_finite() || *v <= 0.0) {
                    return Err(BuildError::Param(format!(
                        "part `{}`: follow: length and reach must be positive",
                        p.name
                    )));
                }
            }
            if let Some(sw) = &p.spins_with {
                if !self.tracks.iter().any(|t| t.name == sw.track) {
                    return Err(BuildError::Param(format!(
                        "part `{}`: unknown track `{}`",
                        p.name, sw.track
                    )));
                }
                if i == 0 {
                    return Err(BuildError::Param(
                        "the first part is the machine's base and can't spin".into(),
                    ));
                }
                if sw.radius <= 0.0 {
                    return Err(BuildError::Param(format!(
                        "part `{}`: spin radius must be positive",
                        p.name
                    )));
                }
            }
        }
        let mut others = HashMap::new();
        for t in &self.tracks {
            if !names.contains_key(t.parent.as_str()) {
                return Err(BuildError::Param(format!(
                    "track `{}`: unknown parent `{}`",
                    t.name, t.parent
                )));
            }
            if !self.materials.iter().any(|m| m.name == t.material) {
                return Err(BuildError::Param(format!(
                    "track `{}`: unknown material `{}`",
                    t.name, t.material
                )));
            }
            let d = ((t.front[0] - t.rear[0]).powi(2) + (t.front[1] - t.rear[1]).powi(2)).sqrt();
            if t.shoe_pitch <= 0.02
                || t.shoe_width <= 0.05
                // Two link rails (0.37 x pitch each) must fit under the shoe.
                || t.shoe_width <= 0.75 * t.shoe_pitch + 0.01
                || t.rear_radius <= t.shoe_pitch * 0.5
                || t.front_radius <= t.shoe_pitch * 0.5
                || d <= (t.rear_radius - t.front_radius).abs() + 0.05
            {
                return Err(BuildError::Param(format!(
                    "track `{}`: wheel centres, radii, shoe pitch or width out of range",
                    t.name
                )));
            }
            if names.contains_key(format!("{}_shoe", t.name).as_str()) {
                return Err(BuildError::Param(format!(
                    "part `{}_shoe`: that name is taken by track `{}`'s shoes",
                    t.name, t.name
                )));
            }
            if names.contains_key(t.name.as_str()) || others.insert(t.name.as_str(), ()).is_some() {
                return Err(BuildError::Param(format!(
                    "track `{}`: name already used",
                    t.name
                )));
            }
        }
        for c in &self.cylinders {
            for part in [&c.from, &c.to] {
                if !names.contains_key(part.as_str()) {
                    return Err(BuildError::Param(format!(
                        "cylinder `{}`: unknown part `{part}`",
                        c.name
                    )));
                }
            }
            for m in [
                Some(&c.barrel_material),
                Some(&c.rod_material),
                c.fitting_material.as_ref(),
            ]
            .into_iter()
            .flatten()
            {
                if !self.materials.iter().any(|x| &x.name == m) {
                    return Err(BuildError::Param(format!(
                        "cylinder `{}`: unknown material `{m}`",
                        c.name
                    )));
                }
            }
            if c.radius <= 0.005 || c.from == c.to {
                return Err(BuildError::Param(format!(
                    "cylinder `{}`: needs a radius and two different parts",
                    c.name
                )));
            }
            if names.contains_key(c.name.as_str()) || others.insert(c.name.as_str(), ()).is_some() {
                return Err(BuildError::Param(format!(
                    "cylinder `{}`: name already used",
                    c.name
                )));
            }
        }
        for h in &self.hoses {
            let err = |m: String| Err(BuildError::Param(format!("hose `{}`: {m}", h.name)));
            for e in [&h.from, &h.to] {
                match e {
                    HoseEnd::Part { part, dir, .. } => {
                        if !names.contains_key(part.as_str()) {
                            return err(format!("unknown part `{part}`"));
                        }
                        if dir.iter().map(|v| v * v).sum::<f64>() < 1e-9 {
                            return err("an end's dir must point somewhere: the way the hose leaves the fitting".into());
                        }
                    }
                    HoseEnd::Port { cylinder, .. } => {
                        if !self.cylinders.iter().any(|c| &c.name == cylinder) {
                            return err(format!("unknown cylinder `{cylinder}`"));
                        }
                    }
                }
            }
            for m in [Some(&h.material), h.fitting_material.as_ref()]
                .into_iter()
                .flatten()
            {
                if !self.materials.iter().any(|x| &x.name == m) {
                    return err(format!("unknown material `{m}`"));
                }
            }
            if !(0.005..=0.2).contains(&h.diameter) {
                return err("diameter must be 0.005 to 0.2 m".into());
            }
            if h.length.is_some_and(|l| !(0.05..=20.0).contains(&l)) {
                return err("length must be 0.05 to 20 m".into());
            }
            if names.contains_key(h.name.as_str()) || others.insert(h.name.as_str(), ()).is_some() {
                return err("name already used".into());
            }
        }
        for p in &self.parts {
            if let Some(parent) = &p.parent {
                let Some(&pi) = names.get(parent.as_str()) else {
                    return Err(BuildError::Param(format!(
                        "part `{}`: unknown parent `{parent}`",
                        p.name
                    )));
                };
                // Parents must be listed before children (also rules out cycles).
                if pi >= names[p.name.as_str()] {
                    return Err(BuildError::Param(format!(
                        "part `{}`: list parent `{parent}` before it",
                        p.name
                    )));
                }
            }
            if let Some(h) = &p.hinge {
                if h.min_deg > h.max_deg || h.default_deg < h.min_deg || h.default_deg > h.max_deg {
                    return Err(BuildError::Param(format!(
                        "part `{}`: hinge limits out of order",
                        p.name
                    )));
                }
            }
        }
        Ok(())
    }
}

fn check_shape(part: &str, s: &Shape) -> BuildResult<()> {
    let bad = |what: &str| Err(BuildError::Param(format!("part `{part}`: {what}")));
    match s {
        Shape::Box { size } | Shape::RoundedBox { size, .. } if size.iter().any(|v| *v <= 0.0) => {
            bad("box sizes must be positive")
        }
        Shape::Cylinder { radius, length, .. } if *radius <= 0.0 || *length <= 0.0 => {
            bad("cylinder radius and length must be positive")
        }
        Shape::Sphere { radius } | Shape::Tube { radius, .. } | Shape::Sweep { radius, .. }
            if *radius <= 0.0 =>
        {
            bad("radius must be positive")
        }
        Shape::Extrude {
            points,
            thickness,
            holes,
            ..
        } if points.len() < 3 || *thickness <= 0.0 || holes.iter().any(|h| h.len() < 3) => {
            bad("an extrusion needs 3+ outline points (and 3+ per hole) and a thickness")
        }
        Shape::Plate {
            path,
            thickness,
            width,
            ..
        } if path.len() < 2 || *thickness <= 0.0 || *width <= 0.0 => {
            bad("a plate needs 2+ path points, a thickness and a width")
        }
        Shape::Loft { sections, .. }
            if sections.len() < 2
                || sections
                    .iter()
                    .any(|s| s.points.len() < 3 || s.points.len() != sections[0].points.len())
                || sections.windows(2).any(|w| w[1].at <= w[0].at) =>
        {
            bad("a loft needs 2+ sections at increasing `at`, each with the same number (3+) of points")
        }
        Shape::Sweep { path, .. } if path.len() < 2 => bad("a sweep needs 2+ path points"),
        Shape::Lathe { profile, .. } if profile.len() < 2 || profile.iter().any(|p| p[0] < 0.0) => {
            bad("a lathe profile needs 2+ (radius >= 0, height) points")
        }
        Shape::Bellows {
            bottom_radius,
            top_radius,
            height,
            ..
        } if *bottom_radius <= 0.0 || *top_radius <= 0.0 || *height <= 0.0 => {
            bad("bellows radii and height must be positive")
        }
        _ => Ok(()),
    }
}

fn axis_rotation(axis: Axis) -> Transform {
    match axis {
        Axis::Z => Transform::IDENTITY,
        Axis::X => Transform::rotation([0.0, 1.0, 0.0], PI / 2.0),
        Axis::Y => Transform::rotation([1.0, 0.0, 0.0], -PI / 2.0),
    }
}

fn axis_quat(axis: Axis) -> glam::Quat {
    match axis {
        Axis::Z => glam::Quat::IDENTITY,
        Axis::X => glam::Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        Axis::Y => glam::Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
    }
}

/// The (u, v, w) profile frame turned onto `axis`, as the kernel's
/// extrusions are: for Y, outline (x, z) with thickness across Y; for X,
/// outline (y, z).
fn profile_quat(axis: Axis) -> glam::Quat {
    match axis {
        Axis::Z => glam::Quat::IDENTITY,
        Axis::Y => glam::Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
        Axis::X => {
            glam::Quat::from_axis_angle(glam::Vec3::ONE.normalize(), std::f32::consts::TAU / 3.0)
        }
    }
}

pub fn euler_quat(deg: [f64; 3]) -> glam::Quat {
    let r = deg.map(|d| (d as f32).to_radians());
    glam::Quat::from_rotation_z(r[2])
        * glam::Quat::from_rotation_y(r[1])
        * glam::Quat::from_rotation_x(r[0])
}

/// A shape as a kernel solid or as a smooth mesh.
enum Built {
    Solid(vs_kernel::ShapeId),
    Mesh(vs_scene::MeshData),
}

fn build_shape<K: Kernel>(k: &mut K, shape: &Shape, fillet: f64) -> BuildResult<Built> {
    use crate::smooth;
    let v3 = |p: [f64; 3]| glam::Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32);
    // Rounded edges as true smooth meshes, whatever the kernel.
    match shape {
        Shape::Box { size } if fillet > 0.0 => {
            let s = size.map(|v| v as f32);
            return Ok(Built::Mesh(smooth::rounded(
                s,
                smooth::Soft::round(fillet as f32),
            )));
        }
        Shape::Cylinder {
            radius,
            length,
            axis,
        } if fillet > 0.0 => {
            let (r, h) = (*radius as f32, *length as f32 * 0.5);
            let f = (fillet as f32).min(r * 0.9).min(h * 0.9);
            let mut prof = vec![(0.0, -h)];
            for k in 0..=4 {
                let a = std::f32::consts::FRAC_PI_2 * k as f32 / 4.0;
                prof.push((r - f + f * a.sin(), -h + f - f * a.cos()));
            }
            for k in 0..=4 {
                let a = std::f32::consts::FRAC_PI_2 * k as f32 / 4.0;
                prof.push((r - f + f * a.cos(), h - f + f * a.sin()));
            }
            prof.push((0.0, h));
            let segs = ((r * 160.0) as usize).clamp(16, 64);
            let mut m = smooth::lathe(&prof, segs);
            smooth::smooth_normals(&mut m);
            return Ok(Built::Mesh(smooth::place(
                m,
                axis_quat(*axis),
                glam::Vec3::ZERO,
            )));
        }
        _ => {}
    }
    let solid = match shape {
        Shape::Box { size } => {
            let b = k.make_box(*size)?;
            k.transform(
                b,
                &Transform::translation([-size[0] / 2.0, -size[1] / 2.0, -size[2] / 2.0]),
            )?
        }
        Shape::Cylinder {
            radius,
            length,
            axis,
        } => {
            let c = k.make_cylinder(*radius, *length)?;
            let c = k.transform(c, &Transform::translation([0.0, 0.0, -length / 2.0]))?;
            k.transform(c, &axis_rotation(*axis))?
        }
        Shape::Sphere { radius } => k.make_sphere(*radius)?,
        Shape::Extrude {
            points,
            thickness,
            axis,
            smooth,
            holes,
            edge_radius,
        } if *smooth || !holes.is_empty() || *edge_radius > 0.0 || fillet > 0.0 => {
            use crate::profile;
            let curve = |pts: &[[f64; 2]]| -> Vec<glam::Vec2> {
                let pts: Vec<glam::Vec2> = pts
                    .iter()
                    .map(|p| glam::Vec2::new(p[0] as f32, p[1] as f32))
                    .collect();
                if *smooth {
                    profile::spline(&pts, true, 0.015)
                } else {
                    pts
                }
            };
            let holes: Vec<Vec<glam::Vec2>> = holes.iter().map(|h| curve(h)).collect();
            let r = if *edge_radius > 0.0 {
                *edge_radius
            } else {
                fillet
            };
            let m = profile::prism(&curve(points), &holes, *thickness as f32, r as f32);
            return Ok(Built::Mesh(smooth::place(
                m,
                profile_quat(*axis),
                glam::Vec3::ZERO,
            )));
        }
        Shape::Plate {
            path,
            thickness,
            width,
            axis,
            smooth: smooth_path,
            edge_radius,
        } => {
            use crate::profile;
            let pts: Vec<glam::Vec2> = path
                .iter()
                .map(|p| glam::Vec2::new(p[0] as f32, p[1] as f32))
                .collect();
            let pts = if *smooth_path {
                profile::spline(&pts, false, 0.015)
            } else {
                pts
            };
            let r = if *edge_radius > 0.0 {
                *edge_radius
            } else {
                fillet
            };
            let m = profile::plate(&pts, *thickness as f32, *width as f32, r as f32);
            return Ok(Built::Mesh(smooth::place(
                m,
                profile_quat(*axis),
                glam::Vec3::ZERO,
            )));
        }
        Shape::Loft {
            sections,
            axis,
            smooth: smooth_sections,
        } => {
            use crate::profile;
            let curves: Vec<Vec<glam::Vec2>> = sections
                .iter()
                .map(|s| {
                    let pts: Vec<glam::Vec2> = s
                        .points
                        .iter()
                        .map(|p| glam::Vec2::new(p[0] as f32, p[1] as f32))
                        .collect();
                    if *smooth_sections {
                        profile::spline(&pts, true, 0.015)
                    } else {
                        pts
                    }
                })
                .collect();
            // The same number of samples on every section, in step.
            let count = curves
                .iter()
                .map(|c| c.len())
                .max()
                .unwrap_or(3)
                .clamp(3, 400);
            let secs: Vec<(f32, Vec<glam::Vec2>)> = sections
                .iter()
                .zip(&curves)
                .map(|(s, c)| (s.at as f32, profile::resample(c, count)))
                .collect();
            let m = profile::loft(&secs);
            return Ok(Built::Mesh(smooth::place(
                m,
                profile_quat(*axis),
                glam::Vec3::ZERO,
            )));
        }
        Shape::Extrude {
            points,
            thickness,
            axis,
            ..
        } => {
            let e = k.extrude(
                &Profile {
                    points: points.clone(),
                },
                *thickness,
            )?;
            let e = k.transform(e, &Transform::translation([0.0, 0.0, -thickness / 2.0]))?;
            // Profile coordinates map to the two remaining axes in order.
            let r = match axis {
                Axis::Z => Transform::IDENTITY,
                Axis::Y => Transform::rotation([1.0, 0.0, 0.0], PI / 2.0),
                // (u, v, w) -> (w, u, v): rotate about (1,1,1) by 120°.
                Axis::X => Transform::rotation([1.0, 1.0, 1.0], 2.0 * PI / 3.0),
            };
            k.transform(e, &r)?
        }
        Shape::Tube { from, to, radius } => tube(k, *from, *to, *radius)?,
        Shape::RoundedBox {
            size,
            radius,
            crown,
            bulge,
        } => {
            let s = size.map(|v| v as f32);
            return Ok(Built::Mesh(smooth::rounded(
                s,
                smooth::Soft {
                    radius: *radius as f32,
                    crown: *crown as f32,
                    bulge: *bulge as f32,
                    step: (s.iter().cloned().fold(0.0, f32::max) / 24.0).clamp(0.01, 0.06),
                },
            )));
        }
        Shape::Sweep {
            path,
            radius,
            closed,
        } => {
            let pts: Vec<glam::Vec3> = path.iter().map(|p| v3(*p)).collect();
            let segs = ((*radius * 600.0) as usize).clamp(10, 32);
            let mut m = smooth::sweep(&pts, *closed, *radius as f32, segs);
            if !*closed {
                // Cap both ends with discs.
                for (end, prev) in [(pts[0], pts[1]), (pts[pts.len() - 1], pts[pts.len() - 2])] {
                    // Facing out of the pipe's end.
                    let d = (end - prev).normalize_or(glam::Vec3::X);
                    let disc = smooth::lathe(&[(0.0, 0.0), (*radius as f32, 0.0)], segs);
                    let q = glam::Quat::from_rotation_arc(glam::Vec3::Z, d);
                    smooth::merge(&mut m, smooth::place(disc, q, end));
                }
            }
            return Ok(Built::Mesh(m));
        }
        Shape::Lathe { profile, axis } => {
            let prof: Vec<(f32, f32)> =
                profile.iter().map(|p| (p[0] as f32, p[1] as f32)).collect();
            let rmax = prof.iter().map(|p| p.0).fold(0.0, f32::max);
            let segs = ((rmax * 160.0) as usize).clamp(16, 64);
            let mut m = smooth::lathe(&prof, segs);
            smooth::smooth_normals(&mut m);
            return Ok(Built::Mesh(smooth::place(
                m,
                axis_quat(*axis),
                glam::Vec3::ZERO,
            )));
        }
        Shape::Bellows {
            bottom_radius,
            top_radius,
            height,
            folds,
            depth,
            axis,
        } => {
            let m = smooth::bellows(
                *bottom_radius as f32,
                *top_radius as f32,
                *height as f32,
                (*folds).clamp(1, 40),
                *depth as f32,
            );
            let m = smooth::place(
                m,
                glam::Quat::IDENTITY,
                glam::Vec3::new(0.0, 0.0, -*height as f32 / 2.0),
            );
            return Ok(Built::Mesh(smooth::place(
                m,
                axis_quat(*axis),
                glam::Vec3::ZERO,
            )));
        }
    };
    Ok(Built::Solid(if fillet > 0.0 {
        soften(k, solid, fillet)
    } else {
        solid
    }))
}

/// Place a built shape: turned by `rot` (degrees, X then Y then Z) and
/// moved by `offset`, then added to the node.
fn add_shape<K: Kernel>(
    k: &mut K,
    nb: &mut NodeBuilder,
    material: usize,
    built: Built,
    rot: [f64; 3],
    offset: [f64; 3],
) -> BuildResult<()> {
    match built {
        Built::Solid(mut s) => {
            for (axis, deg) in [
                ([1.0, 0.0, 0.0], rot[0]),
                ([0.0, 1.0, 0.0], rot[1]),
                ([0.0, 0.0, 1.0], rot[2]),
            ] {
                if deg != 0.0 {
                    s = k.transform(s, &Transform::rotation(axis, deg.to_radians()))?;
                }
            }
            if offset != [0.0; 3] {
                s = k.transform(s, &Transform::translation(offset))?;
            }
            nb.add(material, s);
        }
        Built::Mesh(m) => {
            let at = glam::Vec3::new(offset[0] as f32, offset[1] as f32, offset[2] as f32);
            nb.add_mesh(material, crate::smooth::place(m, euler_quat(rot), at));
        }
    }
    Ok(())
}

/// The pitch-line loop round two wheels: bottom run toward the rear, round
/// the rear wheel, forward along the top, round the front wheel.
fn track_loop(t: &CrawlerTrack) -> Vec<[f32; 2]> {
    let (c1, c2) = (t.rear, t.front);
    let (r1, r2) = (t.rear_radius, t.front_radius);
    let (dx, dz) = (c2[0] - c1[0], c2[1] - c1[1]);
    let d = (dx * dx + dz * dz).sqrt();
    let base = dz.atan2(dx);
    // Angle from the rear-to-front direction to the tangent points.
    let alpha = ((r1 - r2) / d).clamp(-0.99, 0.99).acos();
    let seg = 24;
    let mut pts = Vec::new();
    // Rear wheel: from the bottom tangent round the back to the top.
    let (a0, a1) = (base - alpha, base + alpha - 2.0 * PI);
    for i in 0..=seg {
        let a = a0 + (a1 - a0) * i as f64 / seg as f64;
        pts.push([(c1[0] + r1 * a.cos()) as f32, (c1[1] + r1 * a.sin()) as f32]);
    }
    // Front wheel: from the top tangent round the front to the bottom.
    let (b0, b1) = (base + alpha, base - alpha);
    for i in 0..=seg {
        let a = b0 + (b1 - b0) * i as f64 / seg as f64;
        pts.push([(c2[0] + r2 * a.cos()) as f32, (c2[1] + r2 * a.sin()) as f32]);
    }
    // Start at the front of the bottom run.
    let last = pts.pop().unwrap();
    pts.insert(0, last);
    pts
}

/// The length of a track's pitch line, metres.
pub fn track_length(t: &CrawlerTrack) -> f64 {
    vs_scene::TrackPath {
        points: track_loop(t),
        y: t.y as f32,
    }
    .length() as f64
}

/// Build the scene: one node per part, then tracks and cylinders.
pub fn build<K: Kernel>(k: &mut K, m: &CustomMachine) -> BuildResult<Scene> {
    m.validate()?;
    let mut ctx = Ctx::new(
        k,
        TessellationParams {
            linear_deflection: 0.003,
            angular_deflection: 0.3,
        },
    );
    let mat_index: HashMap<&str, usize> = m
        .materials
        .iter()
        .enumerate()
        .map(|(i, mm)| (mm.name.as_str(), i))
        .collect();
    let mut stickers: Vec<Sticker> = Vec::new();
    let mut node_of: HashMap<&str, usize> = HashMap::new();
    let mut drive_of: HashMap<&str, usize> = HashMap::new();
    if m.parts.is_empty() {
        // An empty root so the scene is valid while Claude starts building.
        ctx.push(NodeBuilder::new("root", None, [0.0; 3], Joint::Fixed))?;
    }
    for (pi, p) in m.parts.iter().enumerate() {
        let parent = p.parent.as_deref().map(|n| node_of[n]);
        let joint = match (&p.hinge, &p.spins_with) {
            (Some(h), _) => Joint::Revolute {
                axis: h.axis,
                min: h.min_deg.to_radians(),
                max: h.max_deg.to_radians(),
                default: h.default_deg.to_radians(),
            },
            (None, Some(sw)) => Joint::Spin {
                drive: drive_of[sw.track.as_str()],
                axis: sw.axis,
                ratio: (1.0 / sw.radius) as f32,
            },
            (None, None) => match &p.follow {
                Some(Follow::Aim { target, point }) => Joint::AimY {
                    target: node_of[target.as_str()],
                    point: point.map(|v| v as f32),
                },
                Some(Follow::Reach {
                    target,
                    point,
                    length,
                    reach,
                    flip,
                }) => Joint::Reach {
                    target: node_of[target.as_str()],
                    point: point.map(|v| v as f32),
                    length: *length as f32,
                    reach: *reach as f32,
                    flip: *flip,
                },
                None => Joint::Fixed,
            },
        };
        // Spinning parts hang off the base when no parent is given.
        let parent = parent.or(if pi > 0 && p.spins_with.is_some() {
            Some(0)
        } else {
            None
        });
        let mut nb = NodeBuilder::new(&p.name, parent, p.position, joint);
        let main = mat_index[p.material.as_str()];
        if let Some(shape) = &p.shape {
            let k = &mut *ctx.k;
            let built = build_shape(k, shape, p.fillet)?;
            add_shape(k, &mut nb, main, built, p.rotation_deg, [0.0; 3])?;
        }
        for s in &p.shapes {
            let k = &mut *ctx.k;
            // The part's fillet is the default for each of its shapes.
            let fillet = if s.fillet > 0.0 { s.fillet } else { p.fillet };
            let built = build_shape(k, &s.shape, fillet)?;
            let mat = s.material.as_deref().map(|n| mat_index[n]).unwrap_or(main);
            add_shape(k, &mut nb, mat, built, s.rotation_deg, s.position)?;
        }
        for (di, d) in p.details.iter().enumerate() {
            let meshes = crate::generators::expand(&d.kind).map_err(|e| {
                BuildError::Param(format!(
                    "part `{}`: detail {di} ({}): {e}",
                    p.name,
                    d.kind.name()
                ))
            })?;
            let rot = euler_quat(d.rotation_deg);
            let offset = glam::Vec3::new(
                d.position[0] as f32,
                d.position[1] as f32,
                d.position[2] as f32,
            );
            let mut film = Vec::new();
            for (role, mesh) in meshes {
                let mat = d
                    .materials
                    .get(&role)
                    .or_else(|| {
                        d.materials
                            .get(crate::generators::Detail::stands_in(&role)?)
                    })
                    .map(|n| mat_index[n.as_str()])
                    .unwrap_or(main);
                if let crate::generators::Detail::Decal(_) = &d.kind {
                    film.push((mat, mesh));
                } else {
                    nb.add_mesh(mat, crate::smooth::place(mesh, rot, offset));
                }
            }
            if let crate::generators::Detail::Decal(c) = &d.kind {
                stickers.push(Sticker {
                    part: &p.name,
                    detail: di,
                    size: [c.size[0] as f32, c.size[1] as f32],
                    rot,
                    at: offset,
                    film,
                });
            }
        }
        let idx = ctx.push(nb)?;
        node_of.insert(p.name.as_str(), idx);
        ctx.rubs
            .extend(p.details.iter().filter_map(|d| crate::pieces::rub(d, idx)));
        for c in &p.contacts {
            ctx.contact(&p.name, &c.with, c.kind.clone());
        }
        // Track drives (travel inputs) go right after the base part.
        if pi == 0 {
            for t in &m.tracks {
                let d = ctx.push(NodeBuilder::new(
                    &t.name,
                    Some(idx),
                    [0.0; 3],
                    Joint::Drive {
                        min: -50.0,
                        max: 50.0,
                        default: 0.0,
                    },
                ))?;
                drive_of.insert(t.name.as_str(), d);
            }
        }
    }
    // Crawler tracks: shoes round the loop, riding with the drive.
    for t in &m.tracks {
        let shoe = crate::pieces_under::shoe(t);
        let path = ctx.paths.len();
        let tp = vs_scene::TrackPath {
            points: track_loop(t),
            y: t.y as f32,
        };
        let len = tp.length();
        ctx.paths.push(tp);
        let n = (len as f64 / t.shoe_pitch).round().clamp(8.0, 400.0) as usize;
        let shoe_name = format!("{}_shoe", t.name);
        for j in 0..n {
            let mut nb = NodeBuilder::new(
                &shoe_name,
                Some(node_of[t.parent.as_str()]),
                [0.0; 3],
                Joint::OnPath {
                    path,
                    drive: drive_of[t.name.as_str()],
                    offset: len * j as f32 / n as f32,
                },
            );
            nb.add_mesh(mat_index[t.material.as_str()], shoe.clone());
            ctx.push(nb)?;
        }
        // Links interlock; wheels roll on the chain.
        ctx.contact(&shoe_name, &shoe_name, vs_scene::rules::ContactKind::Meshes);
        for p in m
            .parts
            .iter()
            .filter(|p| p.spins_with.as_ref().is_some_and(|s| s.track == t.name))
        {
            ctx.contact(&shoe_name, &p.name, vs_scene::rules::ContactKind::Meshes);
        }
    }
    // Hydraulic cylinders between parts.
    let mut ports: HashMap<&str, [vs_scene::Anchor; 2]> = HashMap::new();
    for c in &m.cylinders {
        let (a, b) = (node_of[c.from.as_str()], node_of[c.to.as_str()]);
        let drivers = joints_between(&ctx, a, b);
        if drivers.is_empty() {
            return Err(BuildError::Param(format!(
                "cylinder `{}`: no hinge between `{}` and `{}` changes its length",
                c.name, c.from, c.to
            )));
        }
        let rod = mat_index[c.rod_material.as_str()];
        let nodes = crate::details::hydraulic_cylinder(
            &mut ctx,
            crate::details::CylinderSpec {
                name: &c.name,
                a: (a, c.from_point),
                b: (b, c.to_point),
                drivers,
                radius: c.radius,
                trunnion: c.trunnion.map(|t| t.clamp(0.1, 0.7)),
                barrel_material: mat_index[c.barrel_material.as_str()],
                rod_material: rod,
                fitting_material: c
                    .fitting_material
                    .as_deref()
                    .map(|n| mat_index[n])
                    .unwrap_or(rod),
            },
        )?;
        ports.insert(c.name.as_str(), nodes.ports);
    }
    let mut fittings: Vec<(usize, usize, vs_scene::MeshData)> = Vec::new();
    for h in &m.hoses {
        let end = |e: &HoseEnd| match e {
            HoseEnd::Part { part, point, dir } => vs_scene::Anchor {
                node: node_of[part.as_str()],
                point: point.map(|v| v as f32),
                dir: glam::Vec3::from(dir.map(|v| v as f32)).normalize().into(),
            },
            HoseEnd::Port { cylinder, port } => ports[cylinder.as_str()][match port {
                CylinderPort::Base => 0,
                CylinderPort::Head => 1,
            }]
            .clone(),
        };
        let material = mat_index[h.material.as_str()];
        let fit = h
            .fitting_material
            .as_deref()
            .map_or(material, |n| mat_index[n]);
        let (a, b) = (end(&h.from), end(&h.to));
        for e in [&a, &b] {
            fittings.push((
                e.node,
                fit,
                crate::generators::crimp(e.point, e.dir, h.diameter as f32),
            ));
        }
        ctx.hoses.push(vs_scene::Hose {
            name: h.name.clone(),
            a,
            b,
            radius: 0.5 * h.diameter as f32,
            material,
            length: h.length.unwrap_or(0.0) as f32,
        });
    }
    let materials = m
        .materials
        .iter()
        .map(|mm| Material {
            name: mm.name.clone(),
            base_color: srgb_to_linear(mm.color),
            roughness: mm.roughness,
            metallic: mm.metallic,
            wear: mm.wear,
            opacity: mm.opacity,
            finish: mm.finish,
            layers: Default::default(),
            emissive: 0.0,
        })
        .collect();
    let mut scene = ctx.finish(materials)?;
    stick_on(&mut scene, &node_of, stickers)?;
    for (node, material, mesh) in fittings {
        scene.nodes[node].surfaces.push(vs_scene::Surface {
            material,
            mesh,
            texture_size: 0,
        });
    }
    scene.condition = m.condition.clamp(0.0, 1.0);
    // Hinges stop where the part would meet another (real end stops).
    vs_scene::rules::fit_joint_limits(&mut scene, &Default::default());
    Ok(scene)
}

/// A decal waiting for the part it goes on to be complete.
struct Sticker<'a> {
    part: &'a str,
    detail: usize,
    size: [f32; 2],
    rot: glam::Quat,
    at: glam::Vec3,
    film: Vec<(usize, vs_scene::MeshData)>,
}

/// How far off the surface a decal may be placed: it moves onto it.
const REACH: f32 = 0.15;

/// Lay each decal on the nearest flat spot of its part to where it was put,
/// turned to lie on it. One that finds none is refused.
fn stick_on(
    scene: &mut Scene,
    node_of: &HashMap<&str, usize>,
    stickers: Vec<Sticker>,
) -> BuildResult<()> {
    use glam::{Quat, Vec3};
    let mut solid: HashMap<usize, vs_scene::bvh::Bvh> = HashMap::new();
    let mut laid: Vec<(usize, Vec3, f32)> = Vec::new();
    for s in stickers {
        let node = node_of[s.part];
        let bare = scene.nodes[node].surfaces.is_empty();
        let bvh = solid.entry(node).or_insert_with(|| {
            vs_scene::bvh::Bvh::new(
                scene.nodes[node]
                    .surfaces
                    .iter()
                    .flat_map(|f| {
                        f.mesh
                            .indices
                            .chunks_exact(3)
                            .map(|t| [0, 1, 2].map(|k| Vec3::from(f.mesh.positions[t[k] as usize])))
                    })
                    .collect(),
            )
        });
        let refuse = |why: String| {
            Err(BuildError::Param(format!(
                "part `{}`: detail {} (decal): {why}",
                s.part, s.detail
            )))
        };
        let n = s.rot * Vec3::Z;
        // The outward surface nearest to `p` along `n`: how far, its normal.
        let near = |p: Vec3, n: Vec3, reach: f32| {
            bvh.hits(p + n * reach, -n, 2.0 * reach)
                .into_iter()
                .filter(|(_, m)| m.dot(n) > 0.75)
                .map(|(t, m)| (reach - t, m))
                .min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
        };
        // Flat there: the spot, turned to the panel.
        let (hx, hy) = (0.49 * s.size[0], 0.49 * s.size[1]);
        let spot = |p: Vec3| -> Option<(Vec3, Quat)> {
            let (up, m) = near(p, n, REACH)?;
            let rot = Quat::from_rotation_arc(n, m) * s.rot;
            let at = p + n * up;
            let mut high = 0.0f32;
            for x in [-1.0f32, -0.5, 0.0, 0.5, 1.0] {
                for y in [-1.0f32, 0.0, 1.0] {
                    let q = at + rot * Vec3::new(x * hx, y * hy, 0.0);
                    high = high.max(near(q, m, 0.004)?.0);
                }
            }
            let r = hx.hypot(hy);
            let free = laid
                .iter()
                .all(|(k, c, cr)| *k != node || c.distance(at) > 0.8 * (r + cr));
            free.then_some((at + m * high, rot))
        };
        // Where it was put, else the nearest flat spot round there.
        let mut round: Vec<(i32, i32)> = (-8..=8)
            .flat_map(|a| (-8..=8).map(move |b| (a, b)))
            .filter(|(a, b)| a * a + b * b <= 64)
            .collect();
        round.sort_by_key(|(a, b)| a * a + b * b);
        let mut found = round.into_iter().find_map(|(a, b)| {
            spot(s.at + s.rot * Vec3::new(0.03 * a as f32, 0.03 * b as f32, 0.0))
        });
        if bare {
            // A part of nothing but decals: they stay where they were put.
            found = Some((s.at, s.rot));
        }
        let Some((at, rot)) = found else {
            let there = match near(s.at, n, 3.0) {
                Some((d, _)) if d.abs() > REACH => {
                    let p = s.at + n * d;
                    format!(
                        "; straight along that way there is one at ({:.3}, {:.3}, {:.3})",
                        p.x, p.y, p.z
                    )
                }
                _ => String::new(),
            };
            return refuse(format!(
                "no flat spot of {:.2} x {:.2} m facing ({:.0}, {:.0}, {:.0}) on this part near its position{there}: move it to a flat panel, turn it to face the way the panel does, or make it smaller",
                s.size[0], s.size[1], n.x, n.y, n.z
            ));
        };
        laid.push((node, at, hx.hypot(hy)));
        for (material, mesh) in s.film {
            scene.nodes[node].surfaces.push(vs_scene::Surface {
                material,
                mesh: crate::smooth::place(mesh, rot, at),
                texture_size: 0,
            });
        }
    }
    Ok(())
}

/// Revolute joints that change the distance between nodes `a` and `b`:
/// those on the tree path between them, and those a follower on that path
/// (a linkage bar) moves with.
fn joints_between<K: Kernel>(ctx: &Ctx<K>, a: usize, b: usize) -> Vec<usize> {
    let chain = |mut n: usize| {
        let mut v = vec![n];
        while let Some(p) = ctx.nodes[n].parent {
            v.push(p);
            n = p;
        }
        v
    };
    let mut out: Vec<usize> = Vec::new();
    let mut todo = vec![(a, b)];
    let mut done: Vec<(usize, usize)> = Vec::new();
    while let Some((a, b)) = todo.pop() {
        if done.contains(&(a, b)) || done.len() > 32 {
            continue;
        }
        done.push((a, b));
        let (ca, cb) = (chain(a), chain(b));
        let common = ca.iter().find(|n| cb.contains(n)).copied();
        for &n in ca
            .iter()
            .take_while(|n| Some(**n) != common)
            .chain(cb.iter().take_while(|n| Some(**n) != common))
        {
            match ctx.nodes[n].joint {
                Joint::Revolute { .. } if !out.contains(&n) => out.push(n),
                Joint::AimY { target, .. }
                | Joint::Aim { target, .. }
                | Joint::Reach { target, .. } => {
                    todo.push((ctx.nodes[n].parent.unwrap_or(0), target));
                }
                _ => {}
            }
        }
    }
    out
}

/// Shapes whose edges have no rounding at all (real parts are never
/// knife-sharp: rolled, cut and cast edges all catch the light), largest
/// first. Glass, lenses and tiny pieces (under 15 mm) are left out.
pub fn sharp_edges(m: &CustomMachine) -> Vec<String> {
    let clear = |name: &str| {
        m.materials
            .iter()
            .find(|x| x.name == name)
            .is_some_and(|x| {
                x.opacity < 0.9
                    || matches!(x.finish, vs_scene::Finish::Glass | vs_scene::Finish::Screen)
                    || ["glass", "lens", "window", "mirror"]
                        .iter()
                        .any(|w| x.name.to_lowercase().contains(w))
            })
    };
    let mut out: Vec<(f64, String)> = Vec::new();
    for p in &m.parts {
        let mut shapes: Vec<(&Shape, f64, &str, String)> = Vec::new();
        if let Some(s) = &p.shape {
            shapes.push((s, p.fillet, p.material.as_str(), "shape".into()));
        }
        for (k, s) in p.shapes.iter().enumerate() {
            let f = if s.fillet > 0.0 { s.fillet } else { p.fillet };
            let mat = s.material.as_deref().unwrap_or(p.material.as_str());
            shapes.push((&s.shape, f, mat, format!("shapes[{k}]")));
        }
        for (s, fillet, mat, at) in shapes {
            if clear(mat) || fillet > 0.0 {
                continue;
            }
            let (sharp, size, what) = match s {
                Shape::Box { size } => (true, size.iter().cloned().fold(0.0, f64::max), "box"),
                Shape::Cylinder { radius, length, .. } => {
                    (true, (2.0 * radius).max(*length), "cylinder (its rims)")
                }
                Shape::Extrude {
                    points,
                    thickness,
                    edge_radius,
                    ..
                } => (
                    *edge_radius <= 0.0,
                    extent2(points).max(*thickness),
                    "extrude",
                ),
                Shape::Plate {
                    path,
                    width,
                    edge_radius,
                    ..
                } => (*edge_radius <= 0.0, extent2(path).max(*width), "plate"),
                Shape::Loft { sections, .. } => (
                    true,
                    sections
                        .iter()
                        .map(|s| extent2(&s.points))
                        .fold(0.0, f64::max),
                    "loft (its ends)",
                ),
                Shape::RoundedBox { size, radius, .. } => (
                    *radius <= 0.0,
                    size.iter().cloned().fold(0.0, f64::max),
                    "rounded_box with radius 0",
                ),
                _ => (false, 0.0, ""),
            };
            if sharp && size >= 0.015 {
                out.push((
                    size,
                    format!(
                        "part `{}` {at}: {what} {:.0} mm with knife-sharp edges",
                        p.name,
                        size * 1000.0
                    ),
                ));
            }
        }
    }
    out.sort_by(|a, b| b.0.total_cmp(&a.0));
    out.into_iter().map(|x| x.1).collect()
}

fn extent2(pts: &[[f64; 2]]) -> f64 {
    let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
    for p in pts {
        for k in 0..2 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    (hi[0] - lo[0]).max(hi[1] - lo[1]).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use vs_kernel::preview::PreviewKernel;

    /// A small generator set: skid, enclosure, door on a hinge, exhaust.
    fn genset() -> CustomMachine {
        serde_json::from_str(
            r#"{
              "materials": [
                {"name": "paint", "color": [0.1, 0.35, 0.2]},
                {"name": "steel", "color": [0.4, 0.4, 0.4], "metallic": 0.8}
              ],
              "parts": [
                {"name": "skid", "shape": {"type": "box", "size": [4.0, 1.4, 0.2]}, "position": [0, 0, 0.1], "material": "steel"},
                {"name": "enclosure", "parent": "skid", "shape": {"type": "box", "size": [3.8, 1.3, 1.6]}, "position": [0, 0, 0.9], "material": "paint", "fillet": 0.03},
                {"name": "door", "parent": "enclosure", "shape": {"type": "box", "size": [1.0, 0.02, 1.4]}, "position": [0.5, 0.66, 0],
                 "material": "paint", "hinge": {"axis": [0, 0, 1], "min_deg": 0, "max_deg": 110}},
                {"name": "exhaust", "parent": "enclosure", "shape": {"type": "cylinder", "radius": 0.08, "length": 0.6}, "position": [-1.4, 0.3, 1.1], "material": "steel"},
                {"name": "pipe", "parent": "enclosure", "shape": {"type": "tube", "from": [0, 0, 0], "to": [0.5, 0, 0.5], "radius": 0.03}, "position": [1.0, 0, 0.8], "material": "steel"},
                {"name": "fin", "parent": "enclosure", "shape": {"type": "extrude", "points": [[0,0],[0.4,0],[0.2,0.3]], "thickness": 0.02, "axis": "y"}, "position": [0, 0, 0.8], "material": "steel"}
              ]
            }"#,
        )
        .unwrap()
    }

    #[test]
    fn builds_a_jointed_assembly() {
        let s = build(&mut PreviewKernel::new(), &genset()).unwrap();
        assert_eq!(s.nodes.len(), 6);
        assert_eq!(s.joints().len(), 1);
        let (min, max) = s.bounds(&s.default_pose()).unwrap();
        assert!(
            (max.x - min.x - 4.0).abs() < 0.01,
            "length {}",
            max.x - min.x
        );
        assert!(max.z > 2.2 && max.z < 2.5, "height {}", max.z);
    }

    #[test]
    fn rejects_bad_references() {
        let mut m = genset();
        m.parts[1].material = "chrome".into();
        assert!(build(&mut PreviewKernel::new(), &m)
            .unwrap_err()
            .to_string()
            .contains("chrome"));
        let mut m = genset();
        m.parts.swap(0, 1);
        assert!(build(&mut PreviewKernel::new(), &m).is_err());
    }

    /// A small tracked machine designed from scratch: undercarriage with
    /// wheels on two tracks, a slewing upper, a boom on a hinge worked by a
    /// cylinder, smooth shapes.
    fn tracked() -> CustomMachine {
        serde_json::from_str(
            r#"{
              "materials": [
                {"name": "paint", "color": [0.9, 0.7, 0.1]},
                {"name": "steel", "color": [0.3, 0.3, 0.3], "metallic": 0.8},
                {"name": "chrome", "color": [0.9, 0.9, 0.9], "metallic": 1.0, "roughness": 0.1},
                {"name": "rubber", "color": [0.05, 0.05, 0.05], "roughness": 0.9}
              ],
              "parts": [
                {"name": "under", "shape": {"type": "rounded_box", "size": [2.4, 1.6, 0.4], "radius": 0.04}, "position": [0, 0, 0.5], "material": "paint"},
                {"name": "sprocket_l", "parent": "under", "shape": {"type": "lathe", "profile": [[0, -0.05], [0.3, -0.05], [0.3, 0.05], [0, 0.05]], "axis": "y"},
                 "position": [-1.2, 0.9, 0], "material": "steel", "spins_with": {"track": "track_l", "radius": 0.3}},
                {"name": "idler_l", "parent": "under", "shape": {"type": "cylinder", "radius": 0.28, "length": 0.1, "axis": "y"},
                 "position": [1.2, 0.9, 0], "material": "steel", "spins_with": {"track": "track_l", "radius": 0.28}},
                {"name": "upper", "parent": "under", "shape": {"type": "rounded_box", "size": [2.0, 1.6, 0.6], "radius": 0.05, "crown": 0.02},
                 "position": [0, 0, 0.6], "material": "paint", "hinge": {"axis": [0, 0, 1], "min_deg": -180, "max_deg": 180}},
                {"name": "boom", "parent": "upper", "shapes": [
                    {"shape": {"type": "box", "size": [1.6, 0.2, 0.2]}, "position": [0.8, 0, 0]},
                    {"shape": {"type": "sweep", "path": [[0.1, 0.12, 0.05], [0.8, 0.12, 0.12], [1.5, 0.12, 0.05]], "radius": 0.012}, "material": "steel"},
                    {"shape": {"type": "bellows", "bottom_radius": 0.03, "top_radius": 0.02, "height": 0.08}, "position": [1.5, 0, 0.15], "material": "rubber"}
                 ], "position": [1.0, 0, 0.35], "material": "paint", "hinge": {"axis": [0, 1, 0], "min_deg": -40, "max_deg": 20}}
              ],
              "tracks": [
                {"name": "track_l", "parent": "under", "rear": [-1.2, 0], "front": [1.2, 0], "rear_radius": 0.3, "front_radius": 0.28,
                 "y": 0.9, "shoe_width": 0.5, "shoe_pitch": 0.17, "material": "steel"}
              ],
              "cylinders": [
                {"name": "boom_cyl", "from": "upper", "from_point": [0.5, 0, -0.1], "to": "boom", "to_point": [0.8, 0, -0.15],
                 "radius": 0.06, "barrel_material": "paint", "rod_material": "chrome", "fitting_material": "steel"}
              ]
            }"#,
        )
        .unwrap()
    }

    #[test]
    fn builds_tracks_cylinders_and_smooth_shapes() {
        let s = build(&mut PreviewKernel::new(), &tracked()).unwrap();
        s.validate().unwrap();
        let names: Vec<&str> = s.nodes.iter().map(|n| n.name.as_str()).collect();
        for n in ["track_l", "boom_cyl_barrel", "boom_cyl_rod", "track_l_shoe"] {
            assert!(names.contains(&n), "{n} missing: {names:?}");
        }
        let shoes = names.iter().filter(|n| **n == "track_l_shoe").count();
        assert!(shoes > 25, "{shoes} shoes");
        assert!(matches!(
            s.nodes[names.iter().position(|n| *n == "sprocket_l").unwrap()].joint,
            Joint::Spin { .. }
        ));
        // Boom has three shapes in three materials.
        let boom = &s.nodes[names.iter().position(|n| *n == "boom").unwrap()];
        assert_eq!(boom.surfaces.len(), 3);
        assert_eq!(s.paths.len(), 1);
    }

    #[test]
    fn a_cylinder_works_an_upright_hinge_and_stays_on_both_pins() {
        let mut m = tracked();
        m.cylinders[0].to = "under".into();
        m.cylinders[0].from = "upper".into();
        m.cylinders[0].to_point = [1.9, 0.0, -0.15];
        let c = m.cylinders[0].clone();
        let s = build(&mut PreviewKernel::new(), &m).unwrap();
        let at = |n: &str| s.nodes.iter().position(|x| x.name == n).unwrap();
        let (up, un) = (at("upper"), at("under"));
        let (ba, ro) = (
            at(&format!("{}_barrel", c.name)),
            at(&format!("{}_rod", c.name)),
        );
        let p = |v: [f64; 3]| Vec3::from(v.map(|x| x as f32));
        for turn in [-0.3f32, 0.0, 0.4] {
            let mut pose = s.default_pose();
            pose[up] += turn;
            let w = s.world_transforms(&pose);
            let a = w[up].transform_point3(p(c.from_point));
            let b = w[un].transform_point3(p(c.to_point));
            let d = (b - a).normalize();
            assert!((w[ba].transform_vector3(Vec3::X) - d).length() < 1e-4);
            assert!((w[ro].transform_vector3(Vec3::X) + d).length() < 1e-4);
        }
    }

    #[test]
    fn decals_find_the_panel_they_were_meant_for() {
        let machine = |at: [f64; 3], size: f64| -> CustomMachine {
            serde_json::from_value(serde_json::json!({
                "materials": [{"name": "paint", "color": [1, 0.7, 0]}, {"name": "black", "color": [0, 0, 0]}],
                "parts": [{"name": "box", "material": "paint",
                    "shapes": [{"shape": {"type": "box", "size": [1.0, 0.6, 0.5]}, "position": [0, 0, 0.25]}],
                    "details": [{"kind": "decal", "sign": "crush", "size": [size, size], "position": at,
                        "rotation_deg": [90, 0, 180], "materials": {"base": "paint", "ink": "black"}}]}]
            }))
            .unwrap()
        };
        // 5 cm off the side and half over its top edge: it slides on.
        let s = build(&mut PreviewKernel::new(), &machine([0.2, 0.35, 0.5], 0.1)).unwrap();
        let v = vs_scene::rules::check(&s, &Default::default());
        assert!(v.is_empty(), "{}", vs_scene::rules::report(&v));
        let ink = s.nodes[0].surfaces.last().unwrap();
        for p in &ink.mesh.positions {
            assert!((p[1] - 0.3).abs() < 0.002 && p[2] < 0.5, "{p:?}");
        }
        // Too big for the side, or nowhere near it: refused, saying where.
        let e = |at, size| match build(&mut PreviewKernel::new(), &machine(at, size)) {
            Err(e) => e.to_string(),
            Ok(_) => panic!("accepted"),
        };
        assert!(e([0.2, 0.3, 0.25], 0.6).contains("no flat spot"));
        assert!(e([0.2, 1.3, 0.25], 0.1).contains("(0.200, 0.300, 0.250)"));
    }

    #[test]
    fn hoses_cross_a_joint_and_may_hit_nothing() {
        let machine = |z: f64| -> CustomMachine {
            serde_json::from_value(serde_json::json!({
                "materials": [{"name": "paint", "color": [1, 0.7, 0]}, {"name": "rubber", "color": [0.05, 0.05, 0.05]}],
                "parts": [
                    {"name": "base", "material": "paint",
                     "shapes": [{"shape": {"type": "box", "size": [1.0, 0.4, 0.2]}, "position": [0, 0, 0.1]},
                                {"shape": {"type": "box", "size": [0.04, 0.4, 0.6]}, "position": [0.2, 0, 0.45]}]},
                    {"name": "arm", "parent": "base", "position": [0.5, 0, 0.25], "material": "paint",
                     "shapes": [{"shape": {"type": "box", "size": [1.0, 0.1, 0.1]}, "position": [0.4, 0, 0]}],
                     "hinge": {"axis": "y", "min_deg": -60, "max_deg": 0}}
                ],
                "hoses": [{"name": "feed", "diameter": 0.02, "material": "rubber",
                    "from": {"part": "base", "point": [-0.3, 0, z], "dir": [0, 0, 1]},
                    "to": {"part": "arm", "point": [0.5, 0, 0.05], "dir": [0, 0, 1]}}]
            }))
            .unwrap()
        };
        // Through the upright plate: refused. Beside it, from the arm's own
        // side, it hangs free.
        let s = build(&mut PreviewKernel::new(), &machine(0.2)).unwrap();
        let v = vs_scene::rules::check(&s, &Default::default());
        assert!(v.iter().any(|v| v.message.contains("hose `feed`")), "{v:?}");
        let mut m = machine(0.2);
        m.hoses[0].from = HoseEnd::Part {
            part: "base".into(),
            point: [0.35, 0.0, 0.2],
            dir: [0.0, 0.0, 1.0],
        };
        let s = build(&mut PreviewKernel::new(), &m).unwrap();
        let v = vs_scene::rules::check(&s, &Default::default());
        assert!(v.is_empty(), "{}", vs_scene::rules::report(&v));
        m.hoses[0].to = HoseEnd::Port {
            cylinder: "none".into(),
            port: CylinderPort::Base,
        };
        assert!(build(&mut PreviewKernel::new(), &m).is_err());
    }

    #[test]
    fn followers_close_a_linkage_and_a_cylinder_drives_through_them() {
        let m: CustomMachine = serde_json::from_value(serde_json::json!({
            "materials": [{"name": "paint", "color": [1, 0.7, 0]}, {"name": "chrome", "color": [0.9, 0.9, 0.9]}],
            "parts": [
                {"name": "stick", "position": [0.7, 0, 1.0], "material": "paint",
                 "shapes": [{"shape": {"type": "box", "size": [0.4, 0.1, 0.12]}, "position": [-0.5, 0, 0]}]},
                {"name": "bucket", "parent": "stick", "position": [0.7, 0, 0], "material": "paint",
                 "shapes": [{"shape": {"type": "box", "size": [0.2, 0.3, 0.2]}, "position": [0.2, 0, -0.3]}],
                 "hinge": {"axis": "y", "min_deg": -20, "max_deg": 100}},
                {"name": "side_links", "parent": "stick", "position": [0.54, 0, 0.04], "material": "paint",
                 "shapes": [{"shape": {"type": "box", "size": [0.25, 0.02, 0.04]}, "position": [0.125, 0.05, 0]}],
                 "follow": {"kind": "reach", "target": "bucket", "point": [-0.02, 0, 0.185], "length": 0.25, "reach": 0.27, "flip": true}},
                {"name": "h_link", "parent": "bucket", "position": [-0.02, 0, 0.185], "material": "paint",
                 "shapes": [{"shape": {"type": "box", "size": [0.27, 0.02, 0.04]}, "position": [0.135, -0.05, 0]}],
                 "follow": {"kind": "aim", "target": "side_links", "point": [0.25, 0, 0]}}
            ],
            "cylinders": [{"name": "bucket_cylinder", "from": "stick", "from_point": [-0.4, 0, 0.24],
                           "to": "side_links", "to_point": [0.25, 0, 0], "radius": 0.03,
                           "barrel_material": "paint", "rod_material": "chrome"}]
        }))
        .unwrap();
        let s = build(&mut PreviewKernel::new(), &m).unwrap();
        s.validate().unwrap();
        let node = |n: &str| s.nodes.iter().position(|x| x.name == n).unwrap();
        let (bucket, side, h) = (node("bucket"), node("side_links"), node("h_link"));
        let mut lengths = Vec::new();
        for deg in [-20.0f32, 30.0, 100.0] {
            let mut pose = s.default_pose();
            pose[bucket] = deg.to_radians();
            let w = s.world_transforms(&pose);
            let tip = w[side].transform_point3(Vec3::new(0.25, 0.0, 0.0));
            let q = w[bucket].transform_point3(Vec3::new(-0.02, 0.0, 0.185));
            assert!(
                (tip.distance(q) - 0.27).abs() < 1e-3,
                "{deg}: {}",
                tip.distance(q)
            );
            let h_tip = w[h].transform_point3(Vec3::new(0.27, 0.0, 0.0));
            assert!(h_tip.distance(tip) < 1e-3, "{deg}: {}", h_tip.distance(tip));
            let base = w[node("stick")].transform_point3(Vec3::new(-0.4, 0.0, 0.24));
            lengths.push(base.distance(tip));
        }
        // Curling the bucket in pushes the cylinder out.
        assert!(
            lengths[0] < lengths[1] && lengths[1] < lengths[2],
            "{lengths:?}"
        );

        // A follower's target has to come first, and it takes no hinge.
        let mut bad = m.clone();
        bad.parts.swap(1, 2);
        let e = build(&mut PreviewKernel::new(), &bad)
            .unwrap_err()
            .to_string();
        assert!(e.contains("follow"), "{e}");
    }

    #[test]
    fn empty_machine_is_valid() {
        let s = build(&mut PreviewKernel::new(), &CustomMachine::default()).unwrap();
        s.validate().unwrap();
    }

    #[test]
    fn knife_sharp_edges_are_listed_and_rounded_ones_are_not() {
        let m: CustomMachine = serde_json::from_value(serde_json::json!({
            "materials": [{"name": "paint", "color": [1, 0.7, 0]}, {"name": "glass", "color": [0.2, 0.2, 0.2], "opacity": 0.3, "finish": "glass"}],
            "parts": [
                {"name": "frame", "shape": {"type": "box", "size": [2, 1, 0.5]}, "material": "paint"},
                {"name": "hood", "shape": {"type": "box", "size": [1, 1, 0.5]}, "position": [0, 0, 0.5], "material": "paint", "fillet": 0.02},
                {"name": "pane", "parent": "hood", "shape": {"type": "box", "size": [0.01, 0.6, 0.4]}, "position": [0.5, 0, 0.5], "material": "glass"},
                {"name": "bolt", "parent": "frame", "shape": {"type": "cylinder", "radius": 0.005, "length": 0.01, "axis": "z"}, "position": [0, 0, 0.255], "material": "paint"}
            ]
        }))
        .unwrap();
        let s = sharp_edges(&m);
        assert_eq!(s.len(), 1, "{s:?}");
        assert!(s[0].contains("frame") && s[0].contains("2000 mm"), "{s:?}");
    }

    #[test]
    fn both_axis_forms_are_accepted_everywhere() {
        let s: Shape = serde_json::from_value(serde_json::json!(
            {"type": "cylinder", "radius": 0.1, "length": 0.2, "axis": [0, 1, 0]}))
        .unwrap();
        assert!(matches!(s, Shape::Cylinder { axis: Axis::Y, .. }));
        let h: Hinge = serde_json::from_value(serde_json::json!(
            {"axis": "-y", "min_deg": -10, "max_deg": 10}))
        .unwrap();
        assert_eq!(h.axis, [0.0, -1.0, 0.0]);
        let h: Hinge = serde_json::from_value(serde_json::json!(
            {"axis": [1, 0, 0], "min_deg": -10, "max_deg": 10}))
        .unwrap();
        assert_eq!(h.axis, [1.0, 0.0, 0.0]);
        let e = serde_json::from_value::<Shape>(serde_json::json!(
            {"type": "cylinder", "radius": 0.1, "length": 0.2, "axis": [1, 1, 0]}))
        .unwrap_err();
        assert!(e.to_string().contains("\"x\""), "{e}");
    }
}
