//! Ready-made detail generators: small parameterised parts (bolts, hoses,
//! pins, tyres, rails, lights, cab interior...) that a custom part uses by
//! name with a few sizes, instead of modelling every piece by hand.
//!
//! Every generator is pure mesh (no kernel) with rounded or bevelled edges,
//! and passes the hard rules on its own: its pieces are seated into each
//! other (never through), it is seated a few mm into what it mounts on, and
//! no two faces of different roles lie in one plane.

use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Mat3, Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};
use vs_scene::MeshData;

use crate::profile;
use crate::smooth::{self, merge, place, Soft};

/// A detail in a part: what it is (with its sizes), where in the part's
/// frame, turned how, and which machine material each of its roles uses.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct PartDetail {
    #[serde(flatten)]
    pub kind: Detail,
    #[serde(default)]
    pub position: [f64; 3],
    /// Degrees about X, then Y, then Z.
    #[serde(default)]
    pub rotation_deg: [f64; 3],
    /// Role ("body", "lens", "rubber"...) to machine material; roles left
    /// out use the part's material.
    #[serde(default)]
    pub materials: HashMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Detail {
    Bolts(Bolts),
    Hose(Hose),
    Pin(Pin),
    Tyre(Tyre),
    TrackRoller(TrackRoller),
    Idler(Idler),
    Sprocket(Sprocket),
    GrabRail(GrabRail),
    Step(Step),
    Grating(Grating),
    Grille(Grille),
    Louvres(Louvres),
    Hinge(Hinge),
    Latch(Latch),
    Decal(crate::decal::Decal),
    FillerCap(FillerCap),
    WeldBead(WeldBead),
    PanelGap(PanelGap),
    WorkLight(WorkLight),
    Beacon(Beacon),
    Mirror(Mirror),
    Wiper(Wiper),
    Exhaust(Exhaust),
    Seat(Seat),
    Joystick(Joystick),
    Pedal(Pedal),
    Display(Display),
    SteeringWheel(SteeringWheel),
    HouseShell(crate::pieces_body::HouseShell),
    Counterweight(crate::pieces_body::Counterweight),
    Canopy(crate::pieces_body::Canopy),
    CabShell(crate::pieces_body::CabShell),
    OperatorStation(crate::pieces_body::OperatorStation),
    Hood(crate::pieces_body::Hood),
    Fender(crate::pieces_body::Fender),
    DumpBody(crate::pieces_body::DumpBody),
    Tailgate(crate::pieces_body::Tailgate),
    Boom(crate::pieces_arm::Boom),
    Stick(crate::pieces_arm::Stick),
    Bucket(crate::pieces_arm::Bucket),
    BucketLink(crate::pieces_arm::BucketLink),
    SwingBracket(crate::pieces_arm::SwingBracket),
    DozerBlade(crate::pieces_arm::DozerBlade),
    HoseRun(crate::pieces_arm::HoseRun),
    TrackFrame(crate::pieces_under::TrackFrame),
    Carbody(crate::pieces_under::Carbody),
    LeafAxle(crate::pieces_haul::LeafAxle),
    TrailerCoupler(crate::pieces_haul::TrailerCoupler),
    WaterPump(crate::pieces_wash::WaterPump),
    Sluice(crate::pieces_wash::Sluice),
    Trommel(crate::pieces_wash::Trommel),
    WashHopper(crate::pieces_wash::WashHopper),
    WashFrame(crate::pieces_wash::WashFrame),
    HaulBody(crate::pieces_adt::HaulBody),
    HaulerFrame(crate::pieces_adt::HaulerFrame),
    HaulerTractor(crate::pieces_adt::HaulerTractor),
    LoaderBucket(crate::pieces_loader::LoaderBucket),
    LoaderLink(crate::pieces_loader::LoaderLink),
    Bellcrank(crate::pieces_loader::Bellcrank),
    LoaderArms(crate::pieces_loader::LoaderArms),
    LoaderRear(crate::pieces_loader::LoaderRear),
    LoaderFront(crate::pieces_loader::LoaderFront),
    PushBlade(crate::pieces_dozer::PushBlade),
    PushArms(crate::pieces_dozer::PushArms),
    DozerHull(crate::pieces_dozer::DozerHull),
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum BoltStyle {
    #[default]
    Hex,
    Nut,
    Rivet,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Pattern {
    #[default]
    Row,
    Circle,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Along {
    #[default]
    X,
    Y,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Tread {
    /// Chevron bars: tractors, backhoes, small site trucks.
    #[default]
    Lug,
    /// Grooves round it: steer axles, trailers.
    Rib,
    /// Rows of deep blocks: a truck's drive axles.
    Drive,
    /// Wide, deep, staggered lugs: earthmovers (loaders, haulers).
    Rock,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Tip {
    #[default]
    Angled,
    Straight,
    RainCap,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Bolts {
    /// Thread diameter.
    pub size: f64,
    pub style: BoltStyle,
    /// Default: yes, except for rivets.
    pub washer: Option<bool>,
    pub count: usize,
    pub pattern: Pattern,
    pub spacing: f64,
    pub along: Along,
    pub radius: f64,
}

impl Default for Bolts {
    fn default() -> Self {
        Self {
            size: 0.016,
            style: BoltStyle::Hex,
            washer: None,
            count: 1,
            pattern: Pattern::Row,
            spacing: 0.06,
            along: Along::X,
            radius: 0.08,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Hose {
    pub points: Vec<[f64; 3]>,
    pub diameter: f64,
    /// Sag between points as a fraction of their distance (toward -Z).
    pub sag: f64,
    pub clamps: usize,
    /// How the first and the last end are made off.
    pub ends: [HoseEndKind; 2],
}

/// A hose's end.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum HoseEndKind {
    /// Crimped ferrule with its union nut: hydraulics.
    #[default]
    Crimp,
    /// Pushed over a tail and held by two worm-drive clamps.
    Clamp,
    /// Cam-lock coupling with two lever arms: water and suction hoses.
    Camlock,
    /// A strainer basket hanging in the water: a suction hose's free end.
    Strainer,
}

impl Default for Hose {
    fn default() -> Self {
        Self {
            points: Vec::new(),
            diameter: 0.025,
            sag: 0.03,
            clamps: 0,
            ends: [HoseEndKind::Crimp; 2],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Pin {
    pub diameter: f64,
    /// Distance between the outer faces of the two bosses.
    pub span: f64,
    pub boss_diameter: Option<f64>,
    pub boss_length: Option<f64>,
}

impl Default for Pin {
    fn default() -> Self {
        Self {
            diameter: 0.05,
            span: 0.3,
            boss_diameter: None,
            boss_length: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Tyre {
    pub diameter: f64,
    pub width: f64,
    pub rim_diameter: Option<f64>,
    pub tread: Tread,
    pub nuts: usize,
    /// Hand holes in the rim's disc (0: a plain disc).
    pub holes: usize,
    /// Two of them on one hub, disc to disc, as on a truck's drive axle;
    /// the origin is midway.
    pub dual: bool,
}

impl Default for Tyre {
    fn default() -> Self {
        Self {
            diameter: 1.0,
            width: 0.3,
            rim_diameter: None,
            tread: Tread::Lug,
            nuts: 8,
            holes: 8,
            dual: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct TrackRoller {
    pub diameter: f64,
    pub width: f64,
    /// Width of a centre groove for a rubber belt's guide lugs (0: a steel
    /// chain's flanged roller).
    pub groove: f64,
}

impl Default for TrackRoller {
    fn default() -> Self {
        Self {
            diameter: 0.16,
            width: 0.2,
            groove: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Idler {
    pub diameter: f64,
    pub width: f64,
    /// Lightening holes in the web (0: a solid dished web).
    pub holes: usize,
    /// Width of the band a rubber belt's guide lugs need (0: a steel
    /// chain's idler with a centre flange).
    pub groove: f64,
}

impl Default for Idler {
    fn default() -> Self {
        Self {
            diameter: 0.4,
            width: 0.22,
            holes: 6,
            groove: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Sprocket {
    /// Pitch diameter (where the chain's bushings ride).
    pub diameter: f64,
    pub teeth: usize,
    /// Toothed plate thickness.
    pub width: f64,
    pub hub_width: f64,
    /// Tooth tip above the pitch circle; default 0.13 x radius. Lower it
    /// for a rubber belt (the teeth stay inside the belt).
    pub tooth_height: Option<f64>,
}

impl Default for Sprocket {
    fn default() -> Self {
        Self {
            diameter: 0.4,
            teeth: 21,
            width: 0.05,
            hub_width: 0.16,
            tooth_height: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct GrabRail {
    /// Feet on the surface (z = 0 plane); the rail runs `height` above them.
    pub points: Vec<[f64; 3]>,
    pub height: f64,
    pub diameter: f64,
}

impl Default for GrabRail {
    fn default() -> Self {
        Self {
            points: Vec::new(),
            height: 0.15,
            diameter: 0.032,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Step {
    pub width: f64,
    pub depth: f64,
    pub rise: f64,
}

impl Default for Step {
    fn default() -> Self {
        Self {
            width: 0.4,
            depth: 0.2,
            rise: 0.12,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Grating {
    pub size: [f64; 2],
    pub depth: f64,
    pub pitch: f64,
}

impl Default for Grating {
    fn default() -> Self {
        Self {
            size: [0.8, 0.4],
            depth: 0.03,
            pitch: 0.033,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Grille {
    pub size: [f64; 2],
    pub bars: usize,
    pub along: Along,
    pub depth: f64,
    pub bar_diameter: f64,
    pub frame: f64,
}

impl Default for Grille {
    fn default() -> Self {
        Self {
            size: [0.4, 0.3],
            bars: 8,
            along: Along::X,
            depth: 0.03,
            bar_diameter: 0.012,
            frame: 0.025,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Louvres {
    pub size: [f64; 2],
    pub slats: usize,
    pub angle_deg: f64,
    pub depth: f64,
    pub frame: f64,
}

impl Default for Louvres {
    fn default() -> Self {
        Self {
            size: [0.4, 0.3],
            slats: 6,
            angle_deg: 35.0,
            depth: 0.04,
            frame: 0.025,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Hinge {
    pub length: f64,
    pub diameter: f64,
    pub knuckles: usize,
    pub leaf_width: f64,
}

impl Default for Hinge {
    fn default() -> Self {
        Self {
            length: 0.16,
            diameter: 0.022,
            knuckles: 3,
            leaf_width: 0.05,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Latch {
    pub length: f64,
}

impl Default for Latch {
    fn default() -> Self {
        Self { length: 0.12 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct FillerCap {
    pub diameter: f64,
}

impl Default for FillerCap {
    fn default() -> Self {
        Self { diameter: 0.09 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct WeldBead {
    pub points: Vec<[f64; 3]>,
    /// Bead width.
    pub size: f64,
}

impl Default for WeldBead {
    fn default() -> Self {
        Self {
            points: Vec::new(),
            size: 0.008,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct PanelGap {
    pub points: Vec<[f64; 3]>,
    pub width: f64,
}

impl Default for PanelGap {
    fn default() -> Self {
        Self {
            points: Vec::new(),
            width: 0.004,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct WorkLight {
    /// Housing width.
    pub width: f64,
    pub round: bool,
}

impl Default for WorkLight {
    fn default() -> Self {
        Self {
            width: 0.12,
            round: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Beacon {
    pub diameter: f64,
    pub height: f64,
}

impl Default for Beacon {
    fn default() -> Self {
        Self {
            diameter: 0.12,
            height: 0.14,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MirrorSide {
    Left,
    Right,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Mirror {
    /// The side of the machine it is on: `right` reaches out to -Y.
    pub side: MirrorSide,
    pub reach: f64,
    pub rise: f64,
    /// Glass width and height.
    pub size: [f64; 2],
    pub rod_diameter: f64,
}

impl Default for Mirror {
    fn default() -> Self {
        Self {
            side: MirrorSide::Left,
            reach: 0.22,
            rise: 0.22,
            size: [0.16, 0.22],
            rod_diameter: 0.02,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Wiper {
    pub length: f64,
    pub blade: f64,
}

impl Default for Wiper {
    fn default() -> Self {
        Self {
            length: 0.5,
            blade: 0.45,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Exhaust {
    pub diameter: f64,
    pub height: f64,
    pub tip: Tip,
}

impl Default for Exhaust {
    fn default() -> Self {
        Self {
            diameter: 0.08,
            height: 0.4,
            tip: Tip::Angled,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Seat {
    /// A lap belt lying across the cushion, with its reel and buckle.
    pub belt: bool,
    pub width: f64,
    /// Cushion top above the floor.
    pub height: f64,
    pub back_height: f64,
    pub armrests: bool,
}

impl Default for Seat {
    fn default() -> Self {
        Self {
            belt: true,
            width: 0.5,
            height: 0.45,
            back_height: 0.55,
            armrests: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Joystick {
    pub height: f64,
}

impl Default for Joystick {
    fn default() -> Self {
        Self { height: 0.17 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Pedal {
    pub width: f64,
    pub length: f64,
    pub angle_deg: f64,
}

impl Default for Pedal {
    fn default() -> Self {
        Self {
            width: 0.1,
            length: 0.2,
            angle_deg: 35.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Display {
    /// Screen width and height.
    pub size: [f64; 2],
    pub post: f64,
    pub tilt_deg: f64,
}

impl Default for Display {
    fn default() -> Self {
        Self {
            size: [0.2, 0.13],
            post: 0.12,
            tilt_deg: 15.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct SteeringWheel {
    pub diameter: f64,
    pub column: f64,
    pub tilt_deg: f64,
}

impl Default for SteeringWheel {
    fn default() -> Self {
        Self {
            diameter: 0.38,
            column: 0.55,
            tilt_deg: 30.0,
        }
    }
}

/// A compact reference of every detail kind, for Claude.
pub const DOC: &str = r#"DETAILS: ready-made parts, in a part's "details": [{"kind": K, ...params, "position": [x,y,z], "rotation_deg": [rx,ry,rz], "materials": {role: material}}]. A part may have only details. Metres; defaults in (). Roles left out use the part's material. Frame: unless noted the detail sits on a surface at z=0, stands out along +Z and is seated a few mm into it; turn it with rotation_deg (e.g. [0,90,0] faces +X, [-90,0,0] faces +Y; turned about X first, then Y, then Z, axes fixed).
- bolts: size (0.016 thread), style hex|nut|rivet, washer (true; rivet false), count (1), pattern row|circle, spacing (0.06), along x|y, radius (0.08, circle). Roles bolt, washer. {"kind":"bolts","size":0.02,"count":5,"spacing":0.12,"along":"y"}
- hose: points [[x,y,z],...] (2+; the first and last are the ports, the hose leaves them along the first/last segment), diameter (0.025), sag (0.03 of span, toward -Z), clamps (0), ends ["crimp","crimp"] (first and last: crimp for hydraulics; clamp | camlock for water; strainer: the free end of a suction hose, a basket about 4 x diameter long beyond the last point). Bends never tighter than 6x diameter (error otherwise: spread the points); crimped fittings both ends. Roles hose, metal. {"kind":"hose","points":[[0,0,0],[0.4,0,0.05],[0.9,0,0.3]],"clamps":2}
- pin: hinge pin along Y centred on the origin: diameter (0.05), span (0.3, outer faces of the two bosses), boss_diameter (2.2x), boss_length (0.6x); keeper plate + bolt on +Y, snap ring on -Y. Roles pin, boss. {"kind":"pin","diameter":0.06,"span":0.34}
- tyre: wheel on axis Y centred on the origin, outer face +Y: diameter (1.0), width (0.3), rim_diameter (0.55x), tread lug|rib|drive|rock (chevron bars; grooves for steer axles and trailers; deep block rows for a truck's drive axle; an earthmover's wide staggered lugs for loaders and articulated haulers), nuts (8; 10 on trucks), holes (8), dual (false; true: a pair on one hub, disc to disc, origin midway between them, 1.16 x width apart, as on every truck drive axle). The barrel behind the disc is empty: give it an axle or hub (a cylinder on Y) that runs in from the inner side and presses into the disc, whose inner face is at y = 0.1 x width - 0.008 x diameter (dual: the discs meet at y = 0: run the axle through to there); without one the wheel floats. Roles tyre, rim, hub. {"kind":"tyre","diameter":1.2,"width":0.4,"tread":"rib"}
- track_roller: diameter (0.16), width (0.2), axis Y. Roles roller, metal. idler: diameter (0.4), width (0.22), axis Y. Roles idler, metal. sprocket: diameter (0.4 pitch), teeth (21), width (0.05 plate), hub_width (0.16), axis Y. Roles sprocket, hub, metal. For parts with spins_with. {"kind":"sprocket","diameter":0.4,"teeth":23}
- grab_rail: points (2+ feet on z=0), height (0.15), diameter (0.032); tube bends up from the end feet, posts under middle points. Roles rail, foot. {"kind":"grab_rail","points":[[0,0,0],[0.6,0,0]]}
- step: on a wall at y=0 (wall at -Y), tread at z=0 sticking out +Y, Z up: width (0.4), depth (0.2), rise (0.12, brackets above the tread). Roles tread, bracket.
- grating: size [x,y] (0.8,0.4), depth (0.03), pitch (0.033). Role grating.
- grille: size [x,y] (0.4,0.3), bars (8), along x|y, depth (0.03), bar_diameter (0.012), frame (0.025). Roles frame, bars. louvres: size, slats (6), angle_deg (35), depth (0.04), frame (0.025). Roles frame, slats.
- hinge: knuckles along Y, leaves along +-X: length (0.16), diameter (0.022), knuckles (3), leaf_width (0.05). Roles leaf, knuckle. latch: length (0.12). Roles body, handle, lock. filler_cap: diameter (0.09). Roles neck, cap.
- decal: the stickers a real machine carries, as symbols without words, its top toward +Y. It moves by itself to the part's nearest flat spot facing its way (within about 0.2 m), so an approximate position will do: sign warning (beside pinch points, on the arm) | crush | hot (by the exhaust) | no_step (on covers) | lift (at lifting eyes) | tie_down (at tie-down rings) | grease | fuel (by the filler) | hazard (diagonal bands on a counterweight's or bumper's edges) | data_plate (riveted, by the cab door or on the frame), size [w,h] (0.08,0.08; hazard e.g. [0.6,0.08], data_plate [0.12,0.08]). Roles base (yellow, white or bare metal: always map it) and ink (black). On a wall facing +Y with Z up: rotation_deg [90,0,180]; facing -Y [90,0,0]; facing +X [90,0,90]; facing -X [90,0,-90]. {"kind":"decal","sign":"warning","materials":{"base":"sign_yellow","ink":"sign_black"}}
- weld_bead: points (2+, along the joint), size (0.008). Role weld. panel_gap: points (2+, each [x, y, z], on the surface), width (0.004): a thin strip just proud of the surface, straight between points (on a curved panel give enough points to follow it); give it a dark material. Role gap.
- work_light: faces +X: width (0.12), round (false). Roles body, lens, bracket. beacon: diameter (0.12), height (0.14). Roles base, dome.
- mirror: on a wall at y=0 (side left: wall at -Y, arm out to +Y; side right: the other way round, never turned): arm out by reach (0.22) then up rise (0.22); glass faces -X: size [w,h] (0.16,0.22), rod_diameter (0.02). Roles arm, housing, glass.
- wiper: pivot at origin, arm along +X: length (0.5), blade (0.45, along Y). Roles arm, blade.
- exhaust: open pipe up +Z with a visible bore: diameter (0.08), height (0.4), tip angled|straight|rain_cap (angled bends to -X); flange, bolts, clamp and stay. Roles pipe, bracket, cap.
- seat: on a floor at z=0, faces +X: width (0.5), height (0.45 cushion top), back_height (0.55), armrests (true), belt (true: a lap belt across the cushion with its reel and buckle). Roles cushion, frame, belt (dark grey webbing; else like the cushion), buckle (else like the frame). {"kind":"seat","width":0.45}
- joystick: height (0.17). Roles body, boot, grip, button. pedal: pad rising toward +X: width (0.1), length (0.2), angle_deg (35). Roles metal, rubber.
- display: on a post up from z=0, screen faces -X: size [w,h] (0.2,0.13), post (0.12), tilt_deg (15). Roles body, screen.
- steering_wheel: column from the floor leaning to -X: diameter (0.38), column (0.55), tilt_deg (30). Roles rim, column."#;

impl Detail {
    pub fn name(&self) -> &'static str {
        match self {
            Detail::Bolts(_) => "bolts",
            Detail::Hose(_) => "hose",
            Detail::Pin(_) => "pin",
            Detail::Tyre(_) => "tyre",
            Detail::TrackRoller(_) => "track_roller",
            Detail::Idler(_) => "idler",
            Detail::Sprocket(_) => "sprocket",
            Detail::GrabRail(_) => "grab_rail",
            Detail::Step(_) => "step",
            Detail::Grating(_) => "grating",
            Detail::Grille(_) => "grille",
            Detail::Louvres(_) => "louvres",
            Detail::Hinge(_) => "hinge",
            Detail::Latch(_) => "latch",
            Detail::Decal(_) => "decal",
            Detail::FillerCap(_) => "filler_cap",
            Detail::WeldBead(_) => "weld_bead",
            Detail::PanelGap(_) => "panel_gap",
            Detail::WorkLight(_) => "work_light",
            Detail::Beacon(_) => "beacon",
            Detail::Mirror(_) => "mirror",
            Detail::Wiper(_) => "wiper",
            Detail::Exhaust(_) => "exhaust",
            Detail::Seat(_) => "seat",
            Detail::Joystick(_) => "joystick",
            Detail::Pedal(_) => "pedal",
            Detail::Display(_) => "display",
            Detail::SteeringWheel(_) => "steering_wheel",
            Detail::HouseShell(_) => "house_shell",
            Detail::Counterweight(_) => "counterweight",
            Detail::Canopy(_) => "canopy",
            Detail::CabShell(_) => "cab_shell",
            Detail::OperatorStation(_) => "operator_station",
            Detail::Hood(_) => "hood",
            Detail::Fender(_) => "fender",
            Detail::DumpBody(_) => "dump_body",
            Detail::Tailgate(_) => "tailgate",
            Detail::Boom(_) => "boom",
            Detail::Stick(_) => "stick",
            Detail::Bucket(_) => "bucket",
            Detail::BucketLink(_) => "bucket_link",
            Detail::SwingBracket(_) => "swing_bracket",
            Detail::DozerBlade(_) => "dozer_blade",
            Detail::HoseRun(_) => "hose_run",
            Detail::TrackFrame(_) => "track_frame",
            Detail::Carbody(_) => "carbody",
            Detail::LeafAxle(_) => "leaf_axle",
            Detail::TrailerCoupler(_) => "trailer_coupler",
            Detail::WaterPump(_) => "water_pump",
            Detail::Sluice(_) => "sluice",
            Detail::Trommel(_) => "trommel",
            Detail::WashHopper(_) => "wash_hopper",
            Detail::WashFrame(_) => "wash_frame",
            Detail::HaulBody(_) => "haul_body",
            Detail::HaulerFrame(_) => "hauler_frame",
            Detail::HaulerTractor(_) => "hauler_tractor",
            Detail::LoaderBucket(_) => "loader_bucket",
            Detail::LoaderLink(_) => "loader_link",
            Detail::Bellcrank(_) => "bellcrank",
            Detail::LoaderArms(_) => "loader_arms",
            Detail::LoaderRear(_) => "loader_rear",
            Detail::LoaderFront(_) => "loader_front",
            Detail::PushBlade(_) => "push_blade",
            Detail::PushArms(_) => "push_arms",
            Detail::DozerHull(_) => "dozer_hull",
        }
    }

    /// The roles this detail's pieces take materials by.
    pub fn roles(&self) -> &'static [&'static str] {
        match self {
            Detail::Bolts(_) => &["bolt", "washer"],
            Detail::Hose(_) => &["hose", "metal"],
            Detail::Pin(_) => &["pin", "boss"],
            Detail::Tyre(_) => &["tyre", "rim", "hub"],
            Detail::TrackRoller(_) => &["roller", "metal"],
            Detail::Idler(_) => &["idler", "metal"],
            Detail::Sprocket(_) => &["sprocket", "hub", "metal"],
            Detail::GrabRail(_) => &["rail", "foot"],
            Detail::Step(_) => &["tread", "bracket"],
            Detail::Grating(_) => &["grating"],
            Detail::Grille(_) => &["frame", "bars"],
            Detail::Louvres(_) => &["frame", "slats"],
            Detail::Hinge(_) => &["leaf", "knuckle"],
            Detail::Latch(_) => &["body", "handle", "lock"],
            Detail::Decal(_) => &["base", "ink"],
            Detail::FillerCap(_) => &["neck", "cap"],
            Detail::WeldBead(_) => &["weld"],
            Detail::PanelGap(_) => &["gap"],
            Detail::WorkLight(_) => &["body", "lens", "bracket"],
            Detail::Beacon(_) => &["base", "dome"],
            Detail::Mirror(_) => &["arm", "housing", "glass"],
            Detail::Wiper(_) => &["arm", "blade"],
            Detail::Exhaust(_) => &["pipe", "bracket", "cap"],
            Detail::Seat(_) => &["cushion", "frame", "belt", "buckle"],
            Detail::Joystick(_) => &["body", "boot", "grip", "button"],
            Detail::Pedal(_) => &["metal", "rubber"],
            Detail::Display(_) => &["body", "screen"],
            Detail::SteeringWheel(_) => &["rim", "column"],
            Detail::HouseShell(_) => &[
                "paint",
                "counterweight",
                "grille",
                "dark",
                "floor",
                "gap",
                "trim",
                "metal",
                "lens",
            ],
            Detail::Counterweight(_) => &["counterweight", "metal", "dark"],
            Detail::Canopy(_) => &["tube", "roof", "foot", "bolt", "lens", "glass"],
            Detail::CabShell(_) => &[
                "paint", "frame", "door", "glass", "seal", "trim", "floor", "lining",
            ],
            Detail::OperatorStation(_) => &[
                "cushion", "frame", "console", "grip", "boot", "lever", "rubber", "metal",
                "screen", "mat", "safety", "belt", "buckle",
            ],
            Detail::Hood(_) => &["paint", "grille", "dark", "lens", "trim", "gap"],
            Detail::Fender(_) => &["paint", "stay", "rubber"],
            Detail::DumpBody(_) => &["paint", "metal", "inside"],
            Detail::Tailgate(_) => &["paint", "metal", "inside"],
            Detail::Boom(_) => &["body", "pin", "keeper", "fitting", "hose", "tube", "clamp"],
            Detail::Stick(_) => &["body", "pin", "keeper", "fitting", "hose", "tube", "clamp"],
            Detail::Bucket(_) => &["body", "edge", "teeth", "pin", "keeper", "bolt"],
            Detail::BucketLink(_) => &["body", "pin", "keeper", "seal"],
            Detail::SwingBracket(_) => &["body", "pin", "keeper", "fitting", "hose", "clamp"],
            Detail::DozerBlade(_) => &["body", "edge", "bolt", "pin", "keeper"],
            Detail::HoseRun(_) => &["hose", "tube", "clamp", "metal"],
            Detail::TrackFrame(_) => crate::pieces_under::TRACK_FRAME_ROLES,
            Detail::Carbody(_) => crate::pieces_under::CARBODY_ROLES,
            Detail::LeafAxle(_) => crate::pieces_haul::LEAF_AXLE_ROLES,
            Detail::TrailerCoupler(_) => crate::pieces_haul::TRAILER_COUPLER_ROLES,
            Detail::WaterPump(_) => crate::pieces_wash::WATER_PUMP_ROLES,
            Detail::Sluice(_) => crate::pieces_wash::SLUICE_ROLES,
            Detail::Trommel(_) => crate::pieces_wash::TROMMEL_ROLES,
            Detail::WashHopper(_) => crate::pieces_wash::WASH_HOPPER_ROLES,
            Detail::WashFrame(_) => crate::pieces_wash::WASH_FRAME_ROLES,
            Detail::HaulBody(_) => crate::pieces_adt::HAUL_BODY_ROLES,
            Detail::HaulerFrame(_) => crate::pieces_adt::HAULER_FRAME_ROLES,
            Detail::HaulerTractor(_) => crate::pieces_adt::HAULER_TRACTOR_ROLES,
            Detail::LoaderBucket(_) => crate::pieces_loader::LOADER_BUCKET_ROLES,
            Detail::LoaderLink(_) => crate::pieces_loader::LOADER_LINK_ROLES,
            Detail::Bellcrank(_) => crate::pieces_loader::BELLCRANK_ROLES,
            Detail::LoaderArms(_) => crate::pieces_loader::LOADER_ARMS_ROLES,
            Detail::LoaderRear(_) => crate::pieces_loader::LOADER_REAR_ROLES,
            Detail::LoaderFront(_) => crate::pieces_loader::LOADER_FRONT_ROLES,
            Detail::PushBlade(_) => crate::pieces_dozer::PUSH_BLADE_ROLES,
            Detail::PushArms(_) => crate::pieces_dozer::PUSH_ARMS_ROLES,
            Detail::DozerHull(_) => crate::pieces_dozer::DOZER_HULL_ROLES,
        }
    }

    /// The role a left-out one follows before the part's own material (a
    /// seat belt is never the colour of the cab).
    pub fn stands_in(role: &str) -> Option<&'static str> {
        Some(match role {
            "belt" => "cushion",
            "buckle" => "frame",
            "seal" => "keeper",
            "frame" | "door" | "chassis" | "weight" | "hood" => "paint",
            "lip" => "rubber",
            "rail" => "paint",
            "worn" => "metal",
            _ => return None,
        })
    }

    /// Check the parameters (sizes in range, enough points).
    pub fn check(&self) -> Result<(), String> {
        fn within(what: &str, v: f64, lo: f64, hi: f64) -> Result<(), String> {
            if v.is_finite() && v >= lo && v <= hi {
                Ok(())
            } else {
                Err(format!("{what} must be {lo:.3} to {hi:.3} m (got {v})"))
            }
        }
        fn count(what: &str, v: usize, lo: usize, hi: usize) -> Result<(), String> {
            if (lo..=hi).contains(&v) {
                Ok(())
            } else {
                Err(format!("{what} must be {lo} to {hi} (got {v})"))
            }
        }
        fn points(p: &[[f64; 3]]) -> Result<(), String> {
            if p.len() < 2 {
                return Err("needs 2+ points".into());
            }
            if p.iter()
                .flatten()
                .any(|v| !v.is_finite() || v.abs() > 100.0)
            {
                return Err("points must be finite (metres)".into());
            }
            Ok(())
        }
        match self {
            Detail::Bolts(b) => {
                within("size", b.size, 0.004, 0.08)?;
                count("count", b.count, 1, 64)?;
                if b.count > 1 {
                    match b.pattern {
                        Pattern::Row => within("spacing", b.spacing, b.size * 2.3, 5.0)?,
                        Pattern::Circle => within("radius", b.radius, b.size * 1.5, 3.0)?,
                    }
                    if b.pattern == Pattern::Circle
                        && std::f64::consts::TAU * b.radius / (b.count as f64) < b.size * 2.3
                    {
                        return Err("too many bolts for that circle: raise radius".into());
                    }
                }
                Ok(())
            }
            Detail::Hose(h) => {
                points(&h.points)?;
                within("diameter", h.diameter, 0.006, 0.15)?;
                within("sag", h.sag, 0.0, 0.2)?;
                count("clamps", h.clamps, 0, 20)
            }
            Detail::Pin(p) => {
                within("diameter", p.diameter, 0.01, 0.3)?;
                within("span", p.span, p.diameter * 1.5, 4.0)?;
                if let Some(b) = p.boss_diameter {
                    within("boss_diameter", b, p.diameter * 1.5, p.diameter * 5.0)?;
                }
                if let Some(b) = p.boss_length {
                    within("boss_length", b, 0.005, p.span * 0.45)?;
                }
                Ok(())
            }
            Detail::Tyre(t) => {
                within("diameter", t.diameter, 0.2, 4.5)?;
                within("width", t.width, 0.05, t.diameter * 0.8)?;
                if let Some(r) = t.rim_diameter {
                    within("rim_diameter", r, t.diameter * 0.3, t.diameter * 0.75)?;
                }
                count("nuts", t.nuts, 0, 16)?;
                count("holes", t.holes, 0, 12)
            }
            Detail::TrackRoller(r) => {
                within("diameter", r.diameter, 0.05, 0.6)?;
                within("width", r.width, 0.05, 1.0)
            }
            Detail::Idler(r) => {
                within("diameter", r.diameter, 0.1, 1.5)?;
                within("width", r.width, 0.05, 1.0)?;
                count("holes", r.holes, 0, 12)
            }
            Detail::Sprocket(s) => {
                within("diameter", s.diameter, 0.1, 2.0)?;
                count("teeth", s.teeth, 8, 60)?;
                within("width", s.width, 0.01, s.diameter * 0.4)?;
                within("hub_width", s.hub_width, s.width + 0.01, 1.0)
            }
            Detail::GrabRail(g) => {
                points(&g.points)?;
                within("diameter", g.diameter, 0.01, 0.08)?;
                within("height", g.height, g.diameter * 2.0 + 0.03, 1.5)
            }
            Detail::Step(s) => {
                within("width", s.width, 0.12, 1.5)?;
                within("depth", s.depth, 0.08, 0.6)?;
                within("rise", s.rise, 0.0, 0.6)
            }
            Detail::Grating(g) => {
                within("size x", g.size[0], 0.1, 4.0)?;
                within("size y", g.size[1], 0.1, 4.0)?;
                within("depth", g.depth, 0.012, 0.1)?;
                within("pitch", g.pitch, 0.015, 0.1)
            }
            Detail::Grille(g) => {
                frame_check(g.size, g.frame, g.depth)?;
                within("bar_diameter", g.bar_diameter, 0.003, g.depth * 0.8)?;
                count("bars", g.bars, 1, 60)?;
                let across = match g.along {
                    Along::X => g.size[1],
                    Along::Y => g.size[0],
                } - 2.0 * g.frame;
                if across / (g.bars as f64) < g.bar_diameter * 1.4 {
                    return Err("too many bars for the opening".into());
                }
                Ok(())
            }
            Detail::Louvres(l) => {
                frame_check(l.size, l.frame, l.depth)?;
                count("slats", l.slats, 1, 40)?;
                within("angle_deg", l.angle_deg, 10.0, 70.0)?;
                if (l.size[1] - 2.0 * l.frame) / (l.slats as f64) < 0.015 {
                    return Err("too many slats for the opening".into());
                }
                Ok(())
            }
            Detail::Hinge(h) => {
                within("diameter", h.diameter, 0.008, 0.08)?;
                within("length", h.length, h.diameter * 2.0, 2.0)?;
                within("leaf_width", h.leaf_width, h.diameter, 0.4)?;
                count("knuckles", h.knuckles, 2, 9)
            }
            Detail::Latch(l) => within("length", l.length, 0.05, 0.4),
            Detail::Decal(d) => {
                within("size[0]", d.size[0], 0.02, 3.0)?;
                within("size[1]", d.size[1], 0.02, 1.0)
            }
            Detail::FillerCap(f) => within("diameter", f.diameter, 0.03, 0.3),
            Detail::WeldBead(w) => {
                points(&w.points)?;
                within("size", w.size, 0.003, 0.03)
            }
            Detail::PanelGap(p) => {
                points(&p.points)?;
                within("width", p.width, 0.002, 0.02)
            }
            Detail::WorkLight(w) => within("width", w.width, 0.05, 0.4),
            Detail::Beacon(b) => {
                within("diameter", b.diameter, 0.05, 0.3)?;
                within("height", b.height, 0.05, 0.4)
            }
            Detail::Mirror(m) => {
                within("rod_diameter", m.rod_diameter, 0.008, 0.05)?;
                within("reach", m.reach, m.rod_diameter * 4.0, 1.0)?;
                within("rise", m.rise, m.rod_diameter * 4.0, 1.0)?;
                within("size w", m.size[0], 0.06, 0.6)?;
                within("size h", m.size[1], 0.06, 0.6)
            }
            Detail::Wiper(w) => {
                within("length", w.length, 0.15, 1.5)?;
                within("blade", w.blade, 0.1, 1.5)
            }
            Detail::Exhaust(e) => {
                within("diameter", e.diameter, 0.03, 0.3)?;
                within("height", e.height, e.diameter * 3.0, 3.0)
            }
            Detail::Seat(s) => {
                within("width", s.width, 0.35, 0.8)?;
                within("height", s.height, 0.3, 0.8)?;
                within("back_height", s.back_height, 0.25, 1.0)
            }
            Detail::Joystick(j) => within("height", j.height, 0.08, 0.4),
            Detail::Pedal(p) => {
                within("width", p.width, 0.05, 0.4)?;
                within("length", p.length, 0.08, 0.5)?;
                within("angle_deg", p.angle_deg, 10.0, 60.0)
            }
            Detail::Display(d) => {
                within("size w", d.size[0], 0.06, 0.6)?;
                within("size h", d.size[1], 0.05, 0.5)?;
                within("post", d.post, d.size[1] * 0.5 + 0.04, 1.0)?;
                within("tilt_deg", d.tilt_deg, -30.0, 45.0)
            }
            Detail::SteeringWheel(s) => {
                within("diameter", s.diameter, 0.2, 0.7)?;
                within("column", s.column, 0.2, 1.2)?;
                within("tilt_deg", s.tilt_deg, 0.0, 60.0)
            }
            Detail::HouseShell(p) => p.check(),
            Detail::Counterweight(p) => p.check(),
            Detail::Canopy(p) => p.check(),
            Detail::CabShell(p) => p.check(),
            Detail::OperatorStation(p) => p.check(),
            Detail::Hood(p) => p.check(),
            Detail::Fender(p) => p.check(),
            Detail::DumpBody(p) => p.check(),
            Detail::Tailgate(p) => p.check(),
            Detail::Boom(b) => b.check(),
            Detail::Stick(b) => b.check(),
            Detail::Bucket(b) => b.check(),
            Detail::BucketLink(b) => b.check(),
            Detail::SwingBracket(b) => b.check(),
            Detail::DozerBlade(b) => b.check(),
            Detail::HoseRun(b) => b.check(),
            Detail::TrackFrame(t) => t.check(),
            Detail::Carbody(c) => c.check(),
            Detail::LeafAxle(c) => c.check(),
            Detail::TrailerCoupler(c) => c.check(),
            Detail::WaterPump(c) => c.check(),
            Detail::Sluice(c) => c.check(),
            Detail::Trommel(c) => c.check(),
            Detail::WashHopper(c) => c.check(),
            Detail::WashFrame(c) => c.check(),
            Detail::HaulBody(c) => c.check(),
            Detail::HaulerFrame(c) => c.check(),
            Detail::HaulerTractor(c) => c.check(),
            Detail::LoaderBucket(c) => c.check(),
            Detail::LoaderLink(c) => c.check(),
            Detail::Bellcrank(c) => c.check(),
            Detail::LoaderArms(c) => c.check(),
            Detail::LoaderRear(c) => c.check(),
            Detail::LoaderFront(c) => c.check(),
            Detail::PushBlade(c) => c.check(),
            Detail::PushArms(c) => c.check(),
            Detail::DozerHull(c) => c.check(),
        }
    }
}

fn frame_check(size: [f64; 2], frame: f64, depth: f64) -> Result<(), String> {
    for (i, v) in size.iter().enumerate() {
        if !(v.is_finite() && *v >= 0.08 && *v <= 3.0) {
            return Err(format!("size[{i}] must be 0.08 to 3 m"));
        }
    }
    if !(0.01..=0.2).contains(&frame) || size[0].min(size[1]) < frame * 2.0 + 0.04 {
        return Err("frame must be 0.01 to 0.2 m and leave an opening".into());
    }
    if !(0.01..=0.2).contains(&depth) {
        return Err("depth must be 0.01 to 0.2 m".into());
    }
    Ok(())
}

/// Build a detail's meshes in its own frame: (role, mesh) per role.
pub fn expand(d: &Detail) -> Result<Vec<(String, MeshData)>, String> {
    d.check()?;
    let mut o = Out::default();
    match d {
        Detail::Bolts(b) => bolts(b, &mut o),
        Detail::Hose(h) => hose(h, &mut o)?,
        Detail::Pin(p) => pin(p, &mut o),
        Detail::Tyre(t) => crate::pieces_under::tyre(t, &mut o),
        Detail::TrackRoller(r) => crate::pieces_under::track_roller(r, &mut o),
        Detail::Idler(r) => crate::pieces_under::idler(r, &mut o),
        Detail::Sprocket(s) => crate::pieces_under::sprocket(s, &mut o),
        Detail::TrackFrame(t) => crate::pieces_under::track_frame(t, &mut o),
        Detail::Carbody(c) => crate::pieces_under::carbody(c, &mut o),
        Detail::LeafAxle(a) => crate::pieces_haul::leaf_axle(a, &mut o),
        Detail::TrailerCoupler(c) => crate::pieces_haul::trailer_coupler(c, &mut o),
        Detail::WaterPump(c) => crate::pieces_wash::water_pump(c, &mut o),
        Detail::Sluice(c) => crate::pieces_wash::sluice(c, &mut o),
        Detail::Trommel(c) => crate::pieces_wash::trommel(c, &mut o),
        Detail::WashHopper(c) => crate::pieces_wash::wash_hopper(c, &mut o),
        Detail::WashFrame(c) => crate::pieces_wash::wash_frame(c, &mut o),
        Detail::HaulBody(c) => crate::pieces_adt::haul_body(c, &mut o),
        Detail::HaulerFrame(c) => crate::pieces_adt::hauler_frame(c, &mut o),
        Detail::HaulerTractor(c) => crate::pieces_adt::hauler_tractor(c, &mut o),
        Detail::LoaderBucket(c) => crate::pieces_loader::loader_bucket(c, &mut o),
        Detail::LoaderLink(c) => crate::pieces_loader::loader_link(c, &mut o),
        Detail::Bellcrank(c) => crate::pieces_loader::bellcrank(c, &mut o),
        Detail::LoaderArms(c) => crate::pieces_loader::loader_arms(c, &mut o),
        Detail::LoaderRear(c) => crate::pieces_loader::loader_rear(c, &mut o),
        Detail::LoaderFront(c) => crate::pieces_loader::loader_front(c, &mut o),
        Detail::PushBlade(c) => crate::pieces_dozer::push_blade(c, &mut o),
        Detail::PushArms(c) => crate::pieces_dozer::push_arms(c, &mut o),
        Detail::DozerHull(c) => crate::pieces_dozer::dozer_hull(c, &mut o),
        Detail::GrabRail(g) => grab_rail(g, &mut o)?,
        Detail::Step(s) => step(s, &mut o),
        Detail::Grating(g) => grating(g, &mut o),
        Detail::Grille(g) => grille(g, &mut o),
        Detail::Louvres(l) => louvres(l, &mut o),
        Detail::Hinge(h) => hinge(h, &mut o),
        Detail::Latch(l) => latch(l, &mut o),
        Detail::Decal(d) => crate::decal::decal(d, &mut o),
        Detail::FillerCap(f) => filler_cap(f, &mut o),
        Detail::WeldBead(w) => weld_bead(w, &mut o),
        Detail::PanelGap(p) => panel_gap(p, &mut o),
        Detail::WorkLight(w) => work_light(w, &mut o),
        Detail::Beacon(b) => beacon(b, &mut o),
        Detail::Mirror(m) => mirror(m, &mut o)?,
        Detail::Wiper(w) => wiper(w, &mut o),
        Detail::Exhaust(e) => exhaust(e, &mut o),
        Detail::Seat(s) => seat(s, &mut o),
        Detail::Joystick(j) => joystick(j, &mut o),
        Detail::Pedal(p) => pedal(p, &mut o),
        Detail::Display(d) => display(d, &mut o),
        Detail::SteeringWheel(s) => steering_wheel(s, &mut o),
        Detail::HouseShell(p) => return Ok(crate::pieces_body::house_shell(p)),
        Detail::Counterweight(p) => return Ok(crate::pieces_body::counterweight(p)),
        Detail::Canopy(p) => return Ok(crate::pieces_body::canopy(p)),
        Detail::CabShell(p) => return Ok(crate::pieces_body::cab_shell(p)),
        Detail::OperatorStation(p) => return Ok(crate::pieces_body::operator_station(p)),
        Detail::Hood(p) => return Ok(crate::pieces_body::hood(p)),
        Detail::Fender(p) => return Ok(crate::pieces_body::fender(p)),
        Detail::DumpBody(p) => return Ok(crate::pieces_body::dump_body(p)),
        Detail::Tailgate(p) => return Ok(crate::pieces_body::tailgate(p)),
        Detail::Boom(b) => crate::pieces_arm::boom(b, &mut o)?,
        Detail::Stick(b) => crate::pieces_arm::stick(b, &mut o)?,
        Detail::Bucket(b) => crate::pieces_arm::bucket(b, &mut o)?,
        Detail::BucketLink(b) => crate::pieces_arm::bucket_link(b, &mut o)?,
        Detail::SwingBracket(b) => crate::pieces_arm::swing_bracket(b, &mut o)?,
        Detail::DozerBlade(b) => crate::pieces_arm::dozer_blade(b, &mut o)?,
        Detail::HoseRun(b) => crate::pieces_arm::hose_run(b, &mut o)?,
    }
    Ok(o.0)
}

// ---------------------------------------------------------------------------
// Mesh helpers

#[derive(Default)]
pub(crate) struct Out(pub(crate) Vec<(String, MeshData)>);

impl Out {
    pub(crate) fn add(&mut self, role: &str, m: MeshData) {
        match self.0.iter_mut().find(|(r, _)| r == role) {
            Some((_, acc)) => merge(acc, m),
            None => self.0.push((role.to_string(), m)),
        }
    }
}

pub(crate) fn v3(p: [f64; 3]) -> Vec3 {
    Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32)
}

/// Turns +Z onto +Y.
pub(crate) fn q_y() -> Quat {
    Quat::from_rotation_x(-FRAC_PI_2)
}

/// Turns +Z onto +X.
pub(crate) fn q_x() -> Quat {
    Quat::from_rotation_y(FRAC_PI_2)
}

/// Profile frame (u, v, w) onto (y, z, x): outlines in the Y-Z plane,
/// thickness along X.
pub(crate) fn q_prof_x() -> Quat {
    Quat::from_axis_angle(Vec3::ONE.normalize(), TAU / 3.0)
}

pub(crate) fn at(m: MeshData, p: Vec3) -> MeshData {
    place(m, Quat::IDENTITY, p)
}

/// Turn `m` by `q` about `pivot`.
pub(crate) fn turn_about(m: MeshData, q: Quat, pivot: Vec3) -> MeshData {
    place(place(m, Quat::IDENTITY, -pivot), q, pivot)
}

/// A frame whose X is `x` and Z is (close to) `z`.
pub(crate) fn frame(x: Vec3, z: Vec3) -> Quat {
    let x = x.normalize_or(Vec3::X);
    let mut z = (z - x * z.dot(x)).normalize_or_zero();
    if z == Vec3::ZERO {
        z = x.any_orthonormal_vector();
    }
    let y = z.cross(x);
    Quat::from_mat3(&Mat3::from_cols(x, y, z))
}

pub(crate) fn signed_area(p: &[Vec2]) -> f32 {
    let n = p.len();
    (0..n).map(|i| p[i].perp_dot(p[(i + 1) % n])).sum::<f32>() * 0.5
}

/// A convex outline moved inward by `b` (counter-clockwise outline).
pub(crate) fn inset(o: &[Vec2], b: f32) -> Vec<Vec2> {
    let n = o.len();
    (0..n)
        .map(|i| {
            let (p, c, q) = (o[(i + n - 1) % n], o[i], o[(i + 1) % n]);
            let out = |d: Vec2| {
                let d = d.normalize_or_zero();
                Vec2::new(d.y, -d.x)
            };
            let (n1, n2) = (out(c - p), out(q - c));
            c - (n1 + n2) / (1.0 + n1.dot(n2)).max(0.3) * b
        })
        .collect()
}

/// A convex outline extruded from z0 to z1 with chamfered bottom (`b0`)
/// and top (`b1`) edges; flat-shaded facets.
pub(crate) fn bevel_prism(outline: &[Vec2], z0: f32, z1: f32, b0: f32, b1: f32) -> MeshData {
    let mut o = outline.to_vec();
    if signed_area(&o) < 0.0 {
        o.reverse();
    }
    let h = z1 - z0;
    let (b0, b1) = (b0.clamp(0.0, h * 0.45), b1.clamp(0.0, h * 0.45));
    let mut rings: Vec<(Vec<Vec2>, f32)> = Vec::new();
    if b0 > 0.0 {
        rings.push((inset(&o, b0), z0));
    }
    rings.push((o.clone(), z0 + b0));
    rings.push((o.clone(), z1 - b1));
    if b1 > 0.0 {
        rings.push((inset(&o, b1), z1));
    }
    let n = o.len();
    let mut m = MeshData::default();
    let quad = |m: &mut MeshData, q: [Vec3; 4]| {
        let nrm = (q[1] - q[0])
            .cross(q[3] - q[0])
            .try_normalize()
            .or_else(|| (q[2] - q[1]).cross(q[3] - q[1]).try_normalize())
            .unwrap_or(Vec3::Z);
        let base = m.positions.len() as u32;
        for p in q {
            m.positions.push(p.to_array());
            m.normals.push(nrm.to_array());
        }
        m.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    };
    for w in rings.windows(2) {
        let (r, s) = (&w[0], &w[1]);
        for i in 0..n {
            let j = (i + 1) % n;
            quad(
                &mut m,
                [
                    r.0[i].extend(r.1),
                    r.0[j].extend(r.1),
                    s.0[j].extend(s.1),
                    s.0[i].extend(s.1),
                ],
            );
        }
    }
    for (ring, up) in [(&rings[0], false), (&rings[rings.len() - 1], true)] {
        let base = m.positions.len() as u32;
        let nz = if up { 1.0 } else { -1.0 };
        for p in &ring.0 {
            m.positions.push(p.extend(ring.1).to_array());
            m.normals.push([0.0, 0.0, nz]);
        }
        for k in 1..n as u32 - 1 {
            if up {
                m.indices.extend([base, base + k, base + k + 1]);
            } else {
                m.indices.extend([base, base + k + 1, base + k]);
            }
        }
    }
    m
}

/// A rectangle (half sizes) with corners cut by `c`, counter-clockwise.
pub(crate) fn crect(hx: f32, hy: f32, c: f32) -> Vec<Vec2> {
    if c <= 0.0 {
        return vec![
            Vec2::new(-hx, -hy),
            Vec2::new(hx, -hy),
            Vec2::new(hx, hy),
            Vec2::new(-hx, hy),
        ];
    }
    let c = c.min(hx * 0.45).min(hy * 0.45);
    vec![
        Vec2::new(-hx + c, -hy),
        Vec2::new(hx - c, -hy),
        Vec2::new(hx, -hy + c),
        Vec2::new(hx, hy - c),
        Vec2::new(hx - c, hy),
        Vec2::new(-hx + c, hy),
        Vec2::new(-hx, hy - c),
        Vec2::new(-hx, -hy + c),
    ]
}

/// A box centred on the origin with every edge bevelled by `b`.
pub(crate) fn brick(size: Vec3, b: f32) -> MeshData {
    let b = b.min(size.min_element() * 0.3);
    bevel_prism(
        &crect(size.x * 0.5, size.y * 0.5, b),
        -size.z * 0.5,
        size.z * 0.5,
        b,
        b,
    )
}

/// A box centred on the origin with only its top and bottom edges
/// bevelled (bars, slats: cheap).
pub(crate) fn bar(size: Vec3, b: f32) -> MeshData {
    let b = b.min(size.min_element() * 0.3);
    bevel_prism(
        &crect(size.x * 0.5, size.y * 0.5, 0.0),
        -size.z * 0.5,
        size.z * 0.5,
        b,
        b,
    )
}

/// A regular polygon of circumradius `r`.
pub(crate) fn ngon(r: f32, n: usize, phase: f32) -> Vec<Vec2> {
    (0..n)
        .map(|k| Vec2::from_angle(phase + TAU * k as f32 / n as f32) * r)
        .collect()
}

/// A hexagon (across flats `af`) from z0 to z1, chamfered.
pub(crate) fn hex(af: f32, z0: f32, z1: f32, b0: f32, b1: f32) -> MeshData {
    bevel_prism(&ngon(af / 3f32.sqrt(), 6, PI / 6.0), z0, z1, b0, b1)
}

/// A lathe-turned solid (see [`smooth::lathe`]) without the zero-area
/// triangles at the axis (they would read as loose slivers).
pub(crate) fn lathe(profile: &[(f32, f32)], segs: usize) -> MeshData {
    clean(smooth::lathe(profile, segs))
}

/// Drop triangles with two corners in the same place.
pub(crate) fn clean(mut m: MeshData) -> MeshData {
    let key = |p: [f32; 3]| p.map(|v| (v as f64 * 1e6).round() as i64);
    let pos = &m.positions;
    let idx: Vec<u32> = m
        .indices
        .chunks_exact(3)
        .filter(|t| {
            let [a, b, c] = [0, 1, 2].map(|k| key(pos[t[k] as usize]));
            a != b && b != c && a != c
        })
        .flatten()
        .copied()
        .collect();
    m.indices = idx;
    m
}

/// Rubber bellows from radius `r0` at z = 0 to `r1` at `h`, smooth-shaded.
pub(crate) fn boot(r0: f32, r1: f32, h: f32, folds: usize, depth: f32) -> MeshData {
    let steps = folds * 4;
    let profile: Vec<(f32, f32)> = (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let fold = (t * folds as f32 * PI).sin().abs();
            (r0 + (r1 - r0) * t + depth * fold, t * h)
        })
        .collect();
    let mut m = lathe(&profile, 24);
    smooth::smooth_normals(&mut m);
    m
}

/// A cylinder about Z from z0 to z1 with ends rounded by `f`.
pub(crate) fn rcyl(r: f32, z0: f32, z1: f32, f: f32, segs: usize) -> MeshData {
    let f = f.min(r * 0.45).min((z1 - z0) * 0.45).max(1e-4);
    let mut p = vec![(0.0, z0)];
    for k in 0..=2 {
        let a = FRAC_PI_2 * k as f32 / 2.0;
        p.push((r - f + f * a.sin(), z0 + f - f * a.cos()));
    }
    for k in 0..=2 {
        let a = FRAC_PI_2 * k as f32 / 2.0;
        p.push((r - f + f * a.cos(), z1 - f + f * a.sin()));
    }
    p.push((0.0, z1));
    lathe(&p, segs)
}

/// Revolve a closed (r, z) loop about Z (rings, hollow parts): no caps.
pub(crate) fn revolve_loop(pts: &[Vec2], segs: usize) -> MeshData {
    let mut p = pts.to_vec();
    if signed_area(&p) < 0.0 {
        p.reverse();
    }
    let n = p.len();
    let mut m = MeshData::default();
    for i in 0..n {
        let d = (p[(i + 1) % n] - p[(i + n - 1) % n]).normalize_or(Vec2::Y);
        let (nr, nz) = (d.y, -d.x);
        for k in 0..segs {
            let (s, c) = (TAU * k as f32 / segs as f32).sin_cos();
            m.positions.push([p[i].x * c, p[i].x * s, p[i].y]);
            m.normals.push([nr * c, nr * s, nz]);
        }
    }
    for i in 0..n {
        let i2 = (i + 1) % n;
        for k in 0..segs {
            let k2 = (k + 1) % segs;
            let (a, b, c, d) = (
                (i * segs + k) as u32,
                (i * segs + k2) as u32,
                (i2 * segs + k2) as u32,
                (i2 * segs + k) as u32,
            );
            m.indices.extend([a, b, c, a, c, d]);
        }
    }
    m
}

/// Round every corner of a closed polygon with radius `r` (less where
/// the edges are short), `steps` segments per corner.
pub(crate) fn round_poly(p: &[Vec2], r: f32, steps: usize) -> Vec<Vec2> {
    let n = p.len();
    let mut out = Vec::new();
    for i in 0..n {
        let (a, c, b) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
        let (u, v) = ((a - c).normalize_or_zero(), (b - c).normalize_or_zero());
        let th = u.dot(v).clamp(-1.0, 1.0).acos();
        if !(1e-3..=PI - 1e-3).contains(&th) {
            out.push(c);
            continue;
        }
        let t = (r / (th * 0.5).tan())
            .min(0.45 * c.distance(a))
            .min(0.45 * c.distance(b));
        let rr = t * (th * 0.5).tan();
        let (p1, p2) = (c + u * t, c + v * t);
        let centre = c + (u + v).normalize() * (rr / (th * 0.5).sin());
        let (a1, a2) = (p1 - centre, p2 - centre);
        let ang = a1.perp_dot(a2).atan2(a1.dot(a2));
        for k in 0..=steps {
            let s = k as f32 / steps as f32;
            out.push(centre + Vec2::from_angle(ang * s).rotate(a1));
        }
    }
    out
}

/// A ring about Z (inner and outer radius, z range) with rounded edges.
pub(crate) fn ring(r0: f32, r1: f32, z0: f32, z1: f32, segs: usize) -> MeshData {
    let f = ((r1 - r0).min(z1 - z0) * 0.3).max(1e-4);
    let rect = [
        Vec2::new(r0, z0),
        Vec2::new(r1, z0),
        Vec2::new(r1, z1),
        Vec2::new(r0, z1),
    ];
    revolve_loop(&round_poly(&rect, f, 2), segs)
}

/// Parallel-transported frames (tangent, normal, binormal) along a path.
pub(crate) fn frames(path: &[Vec3]) -> Vec<(Vec3, Vec3, Vec3)> {
    let n = path.len();
    let tangent =
        |i: usize| (path[(i + 1).min(n - 1)] - path[i.saturating_sub(1)]).normalize_or(Vec3::Z);
    let mut normal = tangent(0).any_orthonormal_vector();
    (0..n)
        .map(|i| {
            let t = tangent(i);
            normal = (normal - t * normal.dot(t)).normalize_or(t.any_orthonormal_vector());
            (t, normal, t.cross(normal))
        })
        .collect()
}

/// A round section of per-point radius swept along `path`, ends capped.
pub(crate) fn sweep_r(path: &[Vec3], radii: &[f32], segs: usize) -> MeshData {
    let n = path.len();
    let fr = frames(path);
    let mut m = MeshData::default();
    for i in 0..n {
        let (_, nm, bn) = fr[i];
        for k in 0..segs {
            let (s, c) = (TAU * k as f32 / segs as f32).sin_cos();
            let d = nm * c + bn * s;
            m.positions.push((path[i] + d * radii[i]).to_array());
            m.normals.push(d.to_array());
        }
    }
    for i in 0..n - 1 {
        for k in 0..segs {
            let k2 = (k + 1) % segs;
            let (a, b, c, d) = (
                (i * segs + k) as u32,
                (i * segs + k2) as u32,
                ((i + 1) * segs + k2) as u32,
                ((i + 1) * segs + k) as u32,
            );
            m.indices.extend([a, b, c, a, c, d]);
        }
    }
    for (i, dir) in [(0usize, -fr[0].0), (n - 1, fr[n - 1].0)] {
        let centre = m.positions.len() as u32;
        m.positions.push(path[i].to_array());
        m.normals.push(dir.to_array());
        for k in 0..segs {
            let p = m.positions[i * segs + k];
            m.positions.push(p);
            m.normals.push(dir.to_array());
        }
        for k in 0..segs as u32 {
            let (a, b) = (centre + 1 + k, centre + 1 + (k + 1) % segs as u32);
            if i == 0 {
                m.indices.extend([centre, b, a]);
            } else {
                m.indices.extend([centre, a, b]);
            }
        }
    }
    m
}

/// A hollow pipe (outer and inner radius) along `path`, both ends open with
/// rounded lips so the bore shows.
pub(crate) fn hollow_sweep(path: &[Vec3], ro: f32, ri: f32, segs: usize) -> MeshData {
    let n = path.len();
    let fr = frames(path);
    let wall = ro - ri;
    let rm = (ro + ri) * 0.5;
    // Rings round the section: outer start..end, end lip, inner end..start,
    // start lip.
    let mut rings: Vec<(Vec3, usize, f32, i8)> = Vec::new();
    for (i, &p) in path.iter().enumerate() {
        rings.push((p, i, ro, 1));
    }
    rings.push((path[n - 1] + fr[n - 1].0 * wall * 0.5, n - 1, rm, 2));
    for i in (0..n).rev() {
        rings.push((path[i], i, ri, -1));
    }
    rings.push((path[0] - fr[0].0 * wall * 0.5, 0, rm, -2));
    let mut m = MeshData::default();
    for &(c, fi, r, kind) in &rings {
        let (t, nm, bn) = fr[fi];
        for k in 0..segs {
            let (s, cs) = (TAU * k as f32 / segs as f32).sin_cos();
            let d = nm * cs + bn * s;
            m.positions.push((c + d * r).to_array());
            let nrm = match kind {
                1 => d,
                -1 => -d,
                2 => t,
                _ => -t,
            };
            m.normals.push(nrm.to_array());
        }
    }
    let nr = rings.len();
    for i in 0..nr {
        let i2 = (i + 1) % nr;
        for k in 0..segs {
            let k2 = (k + 1) % segs;
            let (a, b, c, d) = (
                (i * segs + k) as u32,
                (i * segs + k2) as u32,
                (i2 * segs + k2) as u32,
                (i2 * segs + k) as u32,
            );
            m.indices.extend([a, b, c, a, c, d]);
        }
    }
    m
}

/// Why a path couldn't be rounded.
pub(crate) enum FilletErr {
    /// The first (false) or last (true) segment is shorter than what must
    /// stay straight there.
    EndTooShort(bool),
    /// The corner at this point would bend tighter than allowed; the
    /// largest radius that fits there.
    TooTight(usize, f32),
}

/// Round every corner of an open path with the largest circular arc that
/// fits (corners share each segment in proportion to how sharp they are),
/// keeping `keep` straight at each end. Fails when an arc would be tighter
/// than `r_min`.
pub(crate) fn fillet(pts: &[Vec3], r_min: f32, keep: [f32; 2]) -> Result<Vec<Vec3>, FilletErr> {
    let mut p: Vec<Vec3> = Vec::new();
    let mut origin: Vec<usize> = Vec::new();
    for (i, &q) in pts.iter().enumerate() {
        if p.last().is_none_or(|l: &Vec3| l.distance(q) > 1e-6) {
            p.push(q);
            origin.push(i);
        }
    }
    let n = p.len();
    if n < 2 {
        return Err(FilletErr::EndTooShort(false));
    }
    let len: Vec<f32> = (0..n - 1).map(|i| p[i].distance(p[i + 1])).collect();
    let avail = |j: usize| {
        let mut l = len[j];
        if j == 0 {
            l -= keep[0];
        }
        if j == n - 2 {
            l -= keep[1];
        }
        l
    };
    if avail(0) < 0.0 {
        return Err(FilletErr::EndTooShort(false));
    }
    if avail(n - 2) < 0.0 {
        return Err(FilletErr::EndTooShort(true));
    }
    let tans: Vec<f32> = (0..n)
        .map(|i| {
            if i == 0 || i == n - 1 {
                return 0.0;
            }
            let a = (p[i] - p[i - 1]).normalize();
            let b = (p[i + 1] - p[i]).normalize();
            let th = a.dot(b).clamp(-1.0, 1.0).acos();
            if th > PI - 0.02 {
                f32::INFINITY
            } else {
                (th * 0.5).tan()
            }
        })
        .collect();
    let seg_r: Vec<f32> = (0..n - 1)
        .map(|j| {
            let t = tans[j] + tans[j + 1];
            if t < 1e-7 {
                f32::INFINITY
            } else {
                avail(j).max(0.0) / t
            }
        })
        .collect();
    let mut out = vec![p[0]];
    for i in 1..n - 1 {
        // Straighter than f32 can tell from noise.
        if tans[i] < 1e-3 {
            out.push(p[i]);
            continue;
        }
        let r = seg_r[i - 1].min(seg_r[i]);
        if r < r_min {
            return Err(FilletErr::TooTight(origin[i], r));
        }
        let a = (p[i] - p[i - 1]).normalize();
        let b = (p[i + 1] - p[i]).normalize();
        let th = 2.0 * tans[i].atan();
        let t = r * tans[i];
        let c = p[i] + (b - a).normalize() * (r / (th * 0.5).cos());
        let (u1, u2) = ((p[i] - a * t - c) / r, (p[i] + b * t - c) / r);
        let steps = ((th / 0.14).ceil() as usize).clamp(2, 24);
        for k in 0..=steps {
            let s = k as f32 / steps as f32;
            let d = (u1 * ((1.0 - s) * th).sin() + u2 * (s * th).sin()) / th.sin();
            out.push(c + d * r);
        }
    }
    out.push(p[n - 1]);
    out.dedup_by(|a, b| a.distance(*b) < 1e-5);
    Ok(out)
}

/// Point and tangent at arc length `s` along a polyline.
pub(crate) fn at_length(path: &[Vec3], s: f32) -> (Vec3, Vec3) {
    let mut acc = 0.0;
    for w in path.windows(2) {
        let l = w[0].distance(w[1]);
        if acc + l >= s && l > 1e-9 {
            let t = (s - acc) / l;
            return (w[0].lerp(w[1], t), (w[1] - w[0]) / l);
        }
        acc += l;
    }
    let n = path.len();
    (
        path[n - 1],
        (path[n - 1] - path[n - 2]).normalize_or(Vec3::Z),
    )
}

pub(crate) fn path_len(path: &[Vec3]) -> f32 {
    path.windows(2).map(|w| w[0].distance(w[1])).sum()
}

/// Extra pieces for a hydraulic cylinder's barrel, in its frame (X along
/// the barrel from the base pin, pins along Y, ports on +Z): a stepped
/// gland nose at the head with a wiper seal, a hex fitting on the base
/// port and a grease nipple on the base eye. Returns (barrel-coloured,
/// fittings).
pub(crate) fn cylinder_barrel_extras(
    r: f32,
    rr: f32,
    barrel_len: f32,
    port_x: f32,
    top: f32,
    eye: bool,
) -> (MeshData, MeshData) {
    let qx = q_x();
    let b = barrel_len;
    let nose = b + 0.12 * r;
    let gland = lathe(
        &[
            (0.0, b - 0.15 * r),
            (0.95 * r, b - 0.15 * r),
            (0.95 * r, b + 0.03 * r),
            (1.45 * rr, b + 0.07 * r),
            (1.45 * rr, nose - 0.02 * r),
            (1.35 * rr, nose),
            (0.0, nose),
        ],
        16,
    );
    let paint = place(gland, qx, Vec3::ZERO);
    let mut fit = place(
        ring(rr + 0.002, 1.25 * rr, nose - 0.006, nose + 0.004, 12),
        qx,
        Vec3::ZERO,
    );
    merge(
        &mut fit,
        at(
            hex(0.62 * r, 1.3 * r, top - 0.01 * r, 0.0, 0.03 * r),
            Vec3::new(port_x, 0.0, 0.0),
        ),
    );
    if eye {
        merge(&mut fit, grease_nipple(0.3 * r, 0.98 * r));
    }
    (paint, fit)
}

/// Extra pieces for a cylinder's rod end, in its frame (X along the rod
/// from the eye's pin): a tapered neck from the eye into the rod and a
/// grease nipple on the eye. Returns (eye-coloured, fittings).
pub(crate) fn cylinder_rod_extras(rr: f32) -> (MeshData, MeshData) {
    let neck = lathe(
        &[
            (0.0, 0.9 * rr),
            (1.2 * rr, 0.9 * rr),
            (1.2 * rr, 1.45 * rr),
            (1.05 * rr, 1.8 * rr),
            (0.0, 1.8 * rr),
        ],
        16,
    );
    (
        place(neck, q_x(), Vec3::ZERO),
        grease_nipple(0.4 * rr, 1.5 * rr),
    )
}

/// A grease nipple standing on +Z from `z0`: hex body and ball tip.
pub(crate) fn grease_nipple(af: f32, z0: f32) -> MeshData {
    let mut m = hex(af, z0, z0 + 0.45 * af, 0.0, 0.06 * af);
    merge(
        &mut m,
        lathe(
            &[
                (0.23 * af, z0 + 0.4 * af),
                (0.23 * af, z0 + 0.8 * af),
                (0.33 * af, z0 + 0.86 * af),
                (0.33 * af, z0 + 1.0 * af),
                (0.0, z0 + 1.12 * af),
            ],
            8,
        ),
    );
    m
}

// ---------------------------------------------------------------------------
// Generators

/// One fastener at the origin, protruding along +Z: (role, mesh).
pub(crate) fn fastener(d: f32, style: BoltStyle, washer: bool) -> Vec<(&'static str, MeshData)> {
    let seat = (0.15 * d).clamp(0.002, 0.006);
    let mut out = Vec::new();
    let mut base = -seat;
    if washer {
        let top = 0.16 * d;
        out.push((
            "washer",
            lathe(
                &[
                    (1.05 * d, -seat),
                    (1.05 * d, top - 0.05 * d),
                    (1.0 * d, top),
                ],
                10,
            ),
        ));
        base = top - 0.04 * d;
    }
    let b0 = if washer { 0.0 } else { 0.05 * d };
    match style {
        BoltStyle::Hex => out.push(("bolt", hex(1.5 * d, base, base + 0.65 * d, b0, 0.12 * d))),
        BoltStyle::Nut => {
            let top = base + 0.8 * d;
            out.push(("bolt", hex(1.5 * d, base, top, b0, 0.1 * d)));
            out.push((
                "bolt",
                lathe(
                    &[
                        (0.45 * d, top - 0.1 * d),
                        (0.45 * d, top + 0.3 * d),
                        (0.0, top + 0.42 * d),
                    ],
                    8,
                ),
            ));
        }
        BoltStyle::Rivet => {
            let mut p = vec![(0.9 * d, base), (0.9 * d, 0.04 * d)];
            for k in 1..=4 {
                let a = FRAC_PI_2 * k as f32 / 4.0;
                p.push((0.9 * d * a.cos(), 0.04 * d + 0.46 * d * a.sin()));
            }
            out.push(("bolt", lathe(&p, 12)));
        }
    }
    out
}

fn bolts(b: &Bolts, o: &mut Out) {
    let d = b.size as f32;
    let washer = b.washer.unwrap_or(b.style != BoltStyle::Rivet);
    let one = fastener(d, b.style, washer);
    let n = b.count;
    for k in 0..n {
        let p = match b.pattern {
            Pattern::Row => {
                let s = (k as f32 - (n as f32 - 1.0) * 0.5) * b.spacing as f32;
                match b.along {
                    Along::X => Vec3::new(s, 0.0, 0.0),
                    Along::Y => Vec3::new(0.0, s, 0.0),
                }
            }
            Pattern::Circle => {
                (Vec2::from_angle(TAU * k as f32 / n as f32) * b.radius as f32).extend(0.0)
            }
        };
        for (role, m) in &one {
            o.add(role, at(m.clone(), p));
        }
    }
}

/// A crimped hose fitting at the origin along +Z: hex nut seated into the
/// port, then the ferrule. Returns the mesh and where the hose may start.
pub(crate) fn hose_fitting(d: f32) -> MeshData {
    let mut m = hex(1.5 * d, -0.004, 0.75 * d, 0.0, 0.1 * d);
    let (z0, z1) = (0.6 * d, 2.45 * d);
    let mut p = vec![(0.0, z0), (0.6 * d, z0), (0.66 * d, z0 + 0.06 * d)];
    for k in 0..3 {
        let zc = z0 + 0.45 * d + k as f32 * 0.45 * d;
        p.extend([
            (0.66 * d, zc - 0.1 * d),
            (0.615 * d, zc),
            (0.66 * d, zc + 0.1 * d),
        ]);
    }
    p.extend([(0.66 * d, z1 - 0.08 * d), (0.57 * d, z1), (0.0, z1)]);
    merge(&mut m, lathe(&p, 12));
    m
}

/// A hose's crimped end: hex nut on the fitting, ridged ferrule round the
/// hose, from `p` along `dir`.
pub(crate) fn crimp(p: [f32; 3], dir: [f32; 3], d: f32) -> MeshData {
    let mut o = Out::default();
    let (p, n) = (Vec3::from(p), Vec3::from(dir));
    let hex: Vec<glam::Vec2> = (0..6)
        .map(|k| glam::Vec2::from_angle(std::f32::consts::TAU * k as f32 / 6.0) * 0.86 * d)
        .collect();
    let q = Quat::from_rotation_arc(Vec3::Z, n);
    let nut = crate::profile::prism(&hex, &[], 0.75 * d, 0.06 * d);
    let lo = nut.positions.iter().map(|v| v[2]).fold(f32::MAX, f32::min);
    o.add("m", place(nut, q, p - n * (lo + 0.003)));
    let r = 0.68 * d;
    crate::kit::turned(
        &mut o,
        "m",
        p + n * 0.7 * d,
        n,
        &[
            (0.0, 0.0),
            (r, 0.0),
            (r, 0.45 * d),
            (0.92 * r, 0.52 * d),
            (0.92 * r, 0.62 * d),
            (r, 0.69 * d),
            (r, 1.1 * d),
            (0.92 * r, 1.17 * d),
            (0.92 * r, 1.27 * d),
            (r, 1.34 * d),
            (r, 1.6 * d),
            (0.8 * r, 1.7 * d),
            (0.0, 1.7 * d),
        ],
    );
    let mut all = MeshData::default();
    for (_, m) in o.0 {
        merge(&mut all, m);
    }
    all
}

/// A water hose's end from its port at the origin up +Z.
fn water_end(d: f32, kind: HoseEndKind) -> MeshData {
    let mut m = MeshData::default();
    let band = |z: f32| {
        let mut b = ring(0.485 * d, 0.545 * d, z, z + 0.16 * d, 28);
        // The worm's housing with its screw head.
        merge(
            &mut b,
            at(
                brick(Vec3::new(0.16 * d, 0.34 * d, 0.2 * d), 0.02 * d),
                Vec3::new(0.6 * d, 0.0, z + 0.08 * d),
            ),
        );
        merge(
            &mut b,
            place(
                rcyl(0.07 * d, 0.0, 0.3 * d, 0.01 * d, 10),
                q_y(),
                Vec3::new(0.6 * d, 0.0, z + 0.08 * d),
            ),
        );
        b
    };
    let clamps = |m: &mut MeshData| {
        merge(m, band(1.5 * d));
        merge(m, band(1.95 * d));
    };
    match kind {
        HoseEndKind::Strainer => {
            // Basket: end plate, bars, a collar round the hose.
            merge(&mut m, rcyl(0.85 * d, -0.9 * d, -0.78 * d, 0.03 * d, 28));
            for k in 0..20 {
                let a = TAU * k as f32 / 20.0;
                merge(
                    &mut m,
                    place(
                        brick(Vec3::new(0.05 * d, 0.13 * d, 2.1 * d), 0.01 * d),
                        Quat::from_rotation_z(a),
                        Quat::from_rotation_z(a) * Vec3::new(0.765 * d, 0.0, 0.2 * d),
                    ),
                );
            }
            for z in [-0.2 * d, 0.45 * d] {
                merge(&mut m, ring(0.79 * d, 0.86 * d, z, z + 0.1 * d, 28));
            }
            merge(&mut m, ring(0.44 * d, 0.86 * d, 1.2 * d, 1.32 * d, 28));
            merge(&mut m, ring(0.46 * d, 0.56 * d, 1.25 * d, 2.2 * d, 28));
        }
        HoseEndKind::Camlock => {
            merge(
                &mut m,
                lathe(
                    &[
                        (0.0, -0.003),
                        (0.6 * d, -0.003),
                        (0.6 * d, 0.12 * d),
                        (0.72 * d, 0.16 * d),
                        (0.74 * d, 0.8 * d),
                        (0.66 * d, 0.95 * d),
                        (0.5 * d, 1.1 * d),
                        (0.47 * d, 1.45 * d),
                        (0.0, 1.45 * d),
                    ],
                    32,
                ),
            );
            for s in [-1.0f32, 1.0] {
                // Ears and the cam arm folded down along the body.
                merge(
                    &mut m,
                    at(
                        brick(Vec3::new(0.34 * d, 0.22 * d, 0.3 * d), 0.03 * d),
                        Vec3::new(0.0, s * 0.78 * d, 0.45 * d),
                    ),
                );
                merge(
                    &mut m,
                    at(
                        brick(Vec3::new(0.18 * d, 0.07 * d, 1.1 * d), 0.02 * d),
                        Vec3::new(0.0, s * 0.92 * d, 0.95 * d),
                    ),
                );
            }
            clamps(&mut m);
        }
        _ => {
            merge(
                &mut m,
                lathe(
                    &[
                        (0.0, -0.003),
                        (0.6 * d, -0.003),
                        (0.6 * d, 0.3 * d),
                        (0.45 * d, 0.34 * d),
                        (0.45 * d, 1.45 * d),
                        (0.0, 1.45 * d),
                    ],
                    32,
                ),
            );
            clamps(&mut m);
        }
    }
    m
}

fn hose(h: &Hose, o: &mut Out) -> Result<(), String> {
    let d = h.diameter as f32;
    let pts: Vec<Vec3> = h.points.iter().map(|p| v3(*p)).collect();
    // Sag: a lowered midpoint on every longer span.
    let mut ctrl = vec![pts[0]];
    let mut origin = vec![0usize];
    for i in 0..pts.len() - 1 {
        let (a, b) = (pts[i], pts[i + 1]);
        let l = a.distance(b);
        if h.sag > 0.0 && l > 12.0 * d {
            ctrl.push((a + b) * 0.5 - Vec3::Z * (h.sag as f32 * l));
            origin.push(i);
        }
        ctrl.push(b);
        origin.push(i + 1);
    }
    let fit = 2.45 * d;
    let keep = fit + 0.6 * d;
    let r_min = 6.0 * d;
    let path = fillet(&ctrl, r_min, [keep, keep]).map_err(|e| match e {
        FilletErr::EndTooShort(end) => format!(
            "the {} segment is shorter than its end fitting needs straight ({keep:.3} m)",
            if end { "last" } else { "first" }
        ),
        FilletErr::TooTight(i, r) => format!(
            "bends tighter than 6x its diameter ({r_min:.3} m radius) at point {} (the first is 0): only {r:.3} m fits. A corner needs about 6 x diameter x tan(half its turn) of straight on both sides: move the points apart or soften the corner",
            origin[i.min(origin.len() - 1)]
        ),
    })?;
    let n = path.len();
    let d0 = (path[1] - path[0]).normalize();
    let d1 = (path[n - 2] - path[n - 1]).normalize();
    let mut tube = path.clone();
    tube[0] = path[0] + d0 * 1.4 * d;
    tube[n - 1] = path[n - 1] + d1 * 1.4 * d;
    o.add("hose", smooth::sweep(&tube, false, d * 0.5, 12));
    for (k, (p, dir)) in [(path[0], d0), (path[n - 1], d1)].into_iter().enumerate() {
        let q = Quat::from_rotation_arc(Vec3::Z, dir);
        let end = match h.ends[k] {
            HoseEndKind::Crimp => hose_fitting(d),
            e => water_end(d, e),
        };
        o.add("metal", place(end, q, p));
    }
    // Band clamps spread along the hose.
    let total = path_len(&tube);
    for k in 1..=h.clamps {
        let (p, t) = at_length(&tube, total * k as f32 / (h.clamps + 1) as f32);
        let mut c = place(
            ring(0.46 * d, 0.6 * d, -0.22 * d, 0.22 * d, 14),
            Quat::from_rotation_arc(Vec3::Z, t),
            p,
        );
        let q = frame(t, Vec3::Z);
        merge(
            &mut c,
            place(
                brick(Vec3::new(0.5 * d, 0.45 * d, 0.32 * d), 0.06 * d),
                q,
                p + q * Vec3::new(0.0, 0.0, 0.7 * d),
            ),
        );
        o.add("metal", c);
    }
    Ok(())
}

fn pin(p: &Pin, o: &mut Out) {
    let d = p.diameter as f32;
    let half = p.span as f32 * 0.5;
    let rb = p.boss_diameter.map(|v| v as f32 * 0.5).unwrap_or(1.1 * d);
    let bl = p.boss_length.map(|v| v as f32).unwrap_or(0.6 * d);
    let q = q_y();
    let pin = lathe(
        &[
            (0.0, -half - 0.35 * d),
            (0.4 * d, -half - 0.35 * d),
            (0.5 * d, -half - 0.27 * d),
            (0.5 * d, half + 0.12 * d),
            (0.0, half + 0.12 * d),
        ],
        16,
    );
    o.add("pin", place(pin, q, Vec3::ZERO));
    // Snap ring in its groove on the free end.
    let circle: Vec<Vec3> = (0..20)
        .map(|k| (Vec2::from_angle(TAU * k as f32 / 20.0) * 0.5 * d).extend(-half - 0.15 * d))
        .collect();
    o.add(
        "pin",
        place(smooth::sweep(&circle, true, 0.06 * d, 6), q, Vec3::ZERO),
    );
    for s in [-1.0f32, 1.0] {
        let (z0, z1) = if s > 0.0 {
            (half - bl, half)
        } else {
            (-half, -half + bl)
        };
        o.add(
            "boss",
            place(rcyl(rb, z0, z1, 0.12 * bl, 24), q, Vec3::ZERO),
        );
    }
    // Keeper plate welded to the pin head, bolted below it (hangs to -Z).
    let mut stadium: Vec<Vec2> = (0..=6)
        .map(|k| Vec2::from_angle(PI * k as f32 / 6.0) * 0.6 * d + Vec2::new(0.0, 0.75 * d))
        .collect();
    stadium.extend((0..=6).map(|k| Vec2::from_angle(PI + PI * k as f32 / 6.0) * 0.6 * d));
    let (k0, k1) = (half - 0.03 * d, half + 0.22 * d);
    o.add(
        "boss",
        place(bevel_prism(&stadium, k0, k1, 0.0, 0.05 * d), q, Vec3::ZERO),
    );
    for (role, m) in fastener(0.35 * d, BoltStyle::Hex, true) {
        let m = at(m, Vec3::new(0.0, 0.75 * d, k1));
        o.add(
            if role == "washer" { "boss" } else { "pin" },
            place(m, q, Vec3::ZERO),
        );
    }
}

/// Bend a block built flat (x along the circumference, y across, z out)
/// onto a cylinder of radius `rc` about Z, starting at angle `phi0`.
pub(crate) fn wrap(mut m: MeshData, rc: f32, phi0: f32) -> MeshData {
    for (p, n) in m.positions.iter_mut().zip(m.normals.iter_mut()) {
        let phi = phi0 + p[0] / rc;
        let (s, c) = phi.sin_cos();
        let (er, ep) = (Vec3::new(c, s, 0.0), Vec3::new(-s, c, 0.0));
        let rad = rc + p[2];
        let q = er * rad + Vec3::Z * p[1];
        let nn = (ep * n[0] + Vec3::Z * n[1] + er * n[2]).normalize_or(er);
        *p = q.to_array();
        *n = nn.to_array();
    }
    m
}

/// Mirror a right-half (r, z >= 0) lathe profile into a full one.
pub(crate) fn mirrored(half: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut p: Vec<(f32, f32)> = half.iter().rev().map(|&(r, z)| (r, -z)).collect();
    if half[0].1.abs() < 1e-6 {
        p.pop();
    }
    p.extend_from_slice(half);
    p
}

fn grab_rail(g: &GrabRail, o: &mut Out) -> Result<(), String> {
    let d = g.diameter as f32;
    let h = g.height as f32;
    let feet: Vec<Vec3> = g.points.iter().map(|p| v3(*p)).collect();
    let n = feet.len();
    let mut ctrl = vec![feet[0] + Vec3::Z * 0.003];
    ctrl.extend(feet.iter().map(|p| *p + Vec3::Z * h));
    ctrl.push(feet[n - 1] + Vec3::Z * 0.003);
    let rail = fillet(&ctrl, 1.5 * d, [0.012, 0.012]).map_err(|e| match e {
        FilletErr::EndTooShort(_) => "height too low for the rail's bends".to_string(),
        FilletErr::TooTight(i, r) => format!(
            "the rail bends tighter than 1.5x its diameter near foot {} (only {r:.3} m fits): raise height or spread the feet",
            i.saturating_sub(1).min(n - 1)
        ),
    })?;
    o.add("rail", smooth::sweep(&rail, false, d * 0.5, 12));
    for (i, p) in feet.iter().enumerate() {
        let mut f = rcyl(0.9 * d, -0.003, 0.008, 0.003, 20);
        if i > 0 && i < n - 1 {
            merge(&mut f, rcyl(0.3 * d, 0.004, h, 0.002, 12));
        }
        o.add("foot", at(f, *p));
    }
    Ok(())
}

fn step(s: &Step, o: &mut Out) {
    let (w, dp, rise) = (s.width as f32, s.depth as f32, s.rise as f32);
    let tb = 0.008;
    let tt = 0.008;
    let bracket = [
        Vec2::new(-0.006, -0.035),
        Vec2::new(dp, -0.035),
        Vec2::new(dp, 0.0),
        Vec2::new(0.03, rise.max(0.0) + 0.02),
        Vec2::new(-0.006, rise.max(0.0) + 0.02),
    ];
    let qp = q_prof_x();
    for side in [1.0f32, -1.0] {
        let m = profile::prism(&bracket, &[], tb, 0.003);
        o.add(
            "bracket",
            place(m, qp, Vec3::new(side * (w * 0.5 - tb * 0.5), 0.0, 0.0)),
        );
    }
    let hx = w * 0.5 - tb + 0.002;
    let (y0, y1) = (0.005, dp - 0.005);
    let plate = bevel_prism(&crect(hx, (y1 - y0) * 0.5, 0.003), -tt, 0.0, 0.001, 0.002);
    o.add("tread", at(plate, Vec3::new(0.0, (y0 + y1) * 0.5, 0.0)));
    // Raised anti-slip pattern.
    let pitch = 0.035;
    let nx = ((2.0 * hx - 0.03) / pitch).floor().max(1.0) as usize;
    let ny = ((y1 - y0 - 0.03) / pitch).floor().max(1.0) as usize;
    let mut bars = MeshData::default();
    for i in 0..nx {
        for j in 0..ny {
            let x = (i as f32 - (nx as f32 - 1.0) * 0.5) * pitch;
            let y = (y0 + y1) * 0.5 + (j as f32 - (ny as f32 - 1.0) * 0.5) * pitch;
            let a = if (i + j) % 2 == 0 { 0.6 } else { -0.6 };
            let outline: Vec<Vec2> = crect(0.011, 0.0025, 0.0)
                .iter()
                .map(|p| Vec2::from_angle(a).rotate(*p) + Vec2::new(x, y))
                .collect();
            merge(
                &mut bars,
                bevel_prism(&outline, -0.0008, 0.002, 0.0, 0.0008),
            );
        }
    }
    o.add("tread", bars);
}

fn grating(g: &Grating, o: &mut Out) {
    let (sx, sy) = (g.size[0] as f32, g.size[1] as f32);
    let h = g.depth as f32;
    let p = g.pitch as f32;
    let (zb, zt) = (-0.003, h - 0.003);
    let zc = (zb + zt) * 0.5;
    let fw = 0.006;
    let mut m = MeshData::default();
    for s in [1.0f32, -1.0] {
        merge(
            &mut m,
            at(
                bar(Vec3::new(fw, sy, h), 0.001),
                Vec3::new(s * (sx - fw) * 0.5, 0.0, zc),
            ),
        );
        merge(
            &mut m,
            at(
                bar(Vec3::new(sx - 2.0 * fw + 0.004, fw, h), 0.001),
                Vec3::new(0.0, s * (sy - fw) * 0.5, zc),
            ),
        );
    }
    let lx = sx - 2.0 * fw + 0.004;
    let mut y = -sy * 0.5 + fw + p;
    let bt = zt - 0.002;
    while y < sy * 0.5 - fw - p * 0.5 {
        merge(
            &mut m,
            at(
                bar(Vec3::new(lx, 0.004, h - 0.004), 0.0008),
                Vec3::new(0.0, y, (bt + zb + 0.002) * 0.5),
            ),
        );
        y += p;
    }
    let ly = sy - 2.0 * fw + 0.004;
    let cross = ((sx - 2.0 * fw) / 0.1).floor().max(1.0) as usize;
    for k in 0..cross {
        let x = (k as f32 - (cross as f32 - 1.0) * 0.5) * (sx - 2.0 * fw) / cross as f32;
        merge(
            &mut m,
            at(
                bar(Vec3::new(0.005, ly, 0.005), 0.001),
                Vec3::new(x, 0.0, bt + 0.0005),
            ),
        );
    }
    o.add("grating", m);
}

/// A frame (outer size, rail width) around an opening, from just below
/// z = 0 to `depth`.
fn frame_ring(sx: f32, sy: f32, fw: f32, depth: f32) -> MeshData {
    let rr = |hx: f32, hy: f32, r: f32| -> Vec<Vec2> {
        smooth::rounded_rect(hx, hy, r, 0.0, 3)
            .iter()
            .map(|p| Vec2::new(p.x, p.y))
            .collect()
    };
    let outer = rr(sx * 0.5, sy * 0.5, 0.35 * fw);
    let hole = rr(sx * 0.5 - fw, sy * 0.5 - fw, 0.15 * fw);
    let m = profile::prism(&outer, &[hole], depth, (0.15 * depth).min(0.004));
    at(m, Vec3::new(0.0, 0.0, depth * 0.5 - 0.003))
}

fn grille(g: &Grille, o: &mut Out) {
    let (sx, sy) = (g.size[0] as f32, g.size[1] as f32);
    let fw = g.frame as f32;
    let dz = g.depth as f32;
    o.add("frame", frame_ring(sx, sy, fw, dz));
    let r = g.bar_diameter as f32 * 0.5;
    let (len, across) = match g.along {
        Along::X => (sx - 2.0 * fw, sy - 2.0 * fw),
        Along::Y => (sy - 2.0 * fw, sx - 2.0 * fw),
    };
    let l = len + 0.008;
    let n = g.bars;
    let mut m = MeshData::default();
    for k in 0..n {
        let c = -across * 0.5 + across * (k as f32 + 0.5) / n as f32;
        let rod = rcyl(r, -l * 0.5, l * 0.5, r * 0.3, 10);
        let zc = dz * 0.5 - 0.003;
        merge(
            &mut m,
            match g.along {
                Along::X => place(rod, q_x(), Vec3::new(0.0, c, zc)),
                Along::Y => place(rod, q_y(), Vec3::new(c, 0.0, zc)),
            },
        );
    }
    o.add("bars", m);
}

fn louvres(l: &Louvres, o: &mut Out) {
    let (sx, sy) = (l.size[0] as f32, l.size[1] as f32);
    let fw = l.frame as f32;
    let dz = l.depth as f32;
    o.add("frame", frame_ring(sx, sy, fw, dz));
    let a = (l.angle_deg as f32).to_radians();
    let n = l.slats;
    let open = sy - 2.0 * fw;
    let s = open / n as f32;
    let t = 0.004f32.min(s * a.sin() * 0.5);
    let c = (1.25 * s / a.cos()).min(0.85 * dz / a.sin());
    let len = sx - 2.0 * fw + 0.008;
    let zc = dz * 0.5 - 0.003;
    let mut m = MeshData::default();
    for k in 0..n {
        let y = -open * 0.5 + s * (k as f32 + 0.5);
        let outline: Vec<Vec2> = crect(c * 0.5, t * 0.5, 0.0)
            .iter()
            .map(|p| Vec2::from_angle(a).rotate(*p) + Vec2::new(y, zc))
            .collect();
        let slat = profile::prism(&outline, &[], len, t * 0.4);
        merge(&mut m, place(slat, q_prof_x(), Vec3::ZERO));
    }
    o.add("slats", m);
}

fn hinge(h: &Hinge, o: &mut Out) {
    let dk = h.diameter as f32;
    let l = h.length as f32;
    let n = h.knuckles;
    let lw = h.leaf_width as f32;
    let seat = 0.002;
    let zc = dk * 0.5 - seat;
    let gap = 0.0015;
    let kl = (l - gap * (n as f32 - 1.0)) / n as f32;
    let q = q_y();
    let mut k = MeshData::default();
    for i in 0..n {
        let y0 = -l * 0.5 + i as f32 * (kl + gap);
        merge(
            &mut k,
            place(
                rcyl(dk * 0.5, y0, y0 + kl, 0.12 * dk, 16),
                q,
                Vec3::new(0.0, 0.0, zc),
            ),
        );
    }
    // Domed pin ends, seated into the end knuckles.
    for s in [1.0f32, -1.0] {
        let cap = lathe(
            &[
                (0.0, l * 0.5 - 0.002),
                (0.42 * dk, l * 0.5 - 0.002),
                (0.42 * dk, l * 0.5 + 0.04 * dk),
                (0.0, l * 0.5 + 0.16 * dk),
            ],
            12,
        );
        let flip = if s > 0.0 {
            Quat::IDENTITY
        } else {
            Quat::from_rotation_x(PI)
        };
        merge(
            &mut k,
            place(place(cap, flip, Vec3::ZERO), q, Vec3::new(0.0, 0.0, zc)),
        );
    }
    o.add("knuckle", k);
    let mut leaves = MeshData::default();
    for s in [1.0f32, -1.0] {
        let x_in = 0.15 * dk;
        let cx = s * (x_in + lw) * 0.5;
        let leaf = bevel_prism(
            &crect((lw - x_in) * 0.5, l * 0.5, 0.004),
            -seat,
            0.003,
            0.0,
            0.0012,
        );
        merge(&mut leaves, at(leaf, Vec3::new(cx, 0.0, 0.0)));
        for y in [-l / 3.0, l / 3.0] {
            for (_, m) in fastener(0.006, BoltStyle::Rivet, false) {
                merge(
                    &mut leaves,
                    at(m, Vec3::new(s * (x_in + (lw - x_in) * 0.6), y, 0.003)),
                );
            }
        }
    }
    o.add("leaf", leaves);
}

fn latch(l: &Latch, o: &mut Out) {
    let l = l.length as f32;
    let zp = 0.04 * l - 0.003;
    o.add(
        "body",
        bevel_prism(
            &crect(0.5 * l, 0.2 * l, 0.06 * l),
            -0.003,
            zp,
            0.0,
            0.01 * l,
        ),
    );
    let mut handle = MeshData::default();
    for x in [-0.3 * l, 0.1 * l] {
        merge(
            &mut handle,
            at(
                rcyl(0.04 * l, zp - 0.002, zp + 0.1 * l, 0.01 * l, 12),
                Vec3::new(x, 0.0, 0.0),
            ),
        );
    }
    merge(
        &mut handle,
        at(
            brick(Vec3::new(0.55 * l, 0.18 * l, 0.07 * l), 0.02 * l),
            Vec3::new(-0.1 * l, 0.0, zp + 0.13 * l),
        ),
    );
    o.add("handle", handle);
    o.add(
        "lock",
        at(
            rcyl(0.075 * l, zp - 0.002, zp + 0.05 * l, 0.015 * l, 20),
            Vec3::new(0.33 * l, 0.0, 0.0),
        ),
    );
}

fn filler_cap(f: &FillerCap, o: &mut Out) {
    let d = f.diameter as f32;
    let mut neck = rcyl(0.62 * d, -0.003, 0.006, 0.002, 28);
    merge(&mut neck, rcyl(0.42 * d, 0.003, 0.18 * d, 0.01 * d, 28));
    o.add("neck", neck);
    let mut cap = lathe(
        &[
            (0.0, 0.15 * d),
            (0.5 * d, 0.15 * d),
            (0.52 * d, 0.17 * d),
            (0.52 * d, 0.3 * d),
            (0.48 * d, 0.34 * d),
            (0.3 * d, 0.36 * d),
            (0.0, 0.365 * d),
        ],
        36,
    );
    // Grip notches round the rim.
    for p in &mut cap.positions {
        let r = Vec2::new(p[0], p[1]).length();
        if r > 0.505 * d {
            let th = p[1].atan2(p[0]);
            let k = 1.0 - 0.05 * (12.0 * th).cos().max(0.0).powi(2);
            p[0] *= k;
            p[1] *= k;
        }
    }
    smooth::smooth_normals(&mut cap);
    o.add("cap", cap);
}

pub(crate) fn weld_bead(wb: &WeldBead, o: &mut Out) {
    let w = wb.size as f32;
    let pts: Vec<Vec3> = wb.points.iter().map(|p| v3(*p)).collect();
    let total = path_len(&pts);
    let step = w * 0.667;
    let n = ((total / step).ceil() as usize).max(2);
    let mut path = Vec::new();
    let mut radii = Vec::new();
    for k in 0..=n {
        let s = total * k as f32 / n as f32;
        path.push(at_length(&pts, s).0);
        let ripple = 0.85 + 0.15 * (0.5 + 0.5 * (TAU * s / (2.0 * w)).cos());
        let taper = (s / (1.5 * w))
            .min((total - s) / (1.5 * w))
            .clamp(0.35, 1.0);
        radii.push(w * 0.5 * ripple * taper);
    }
    o.add("weld", sweep_r(&path, &radii, 6));
}

fn panel_gap(p: &PanelGap, o: &mut Out) {
    let r = p.width as f32 * 0.5;
    let sink = r - 0.0006;
    let path: Vec<Vec3> = p.points.iter().map(|q| v3(*q) - Vec3::Z * sink).collect();
    o.add("gap", smooth::sweep(&path, false, r, 6));
}

/// One bright optic of a lamp, facing +z from z = 0: a stepped dish with a
/// bead in the middle, so it catches light in rings.
pub(crate) fn optic(r: f32) -> MeshData {
    lathe(
        &[
            (0.0, -0.001),
            (r, -0.001),
            (r, 0.0035),
            (0.7 * r, 0.0022),
            (0.5 * r, 0.0024),
            (0.2 * r, 0.0065),
            (0.0, 0.007),
        ],
        14,
    )
}

fn work_light(wl: &WorkLight, o: &mut Out) {
    let s = wl.width as f32;
    let mut bracket = rcyl(0.28 * s, -0.003, 0.012, 0.004, 24);
    let zk = 0.3 * s;
    merge(&mut bracket, rcyl(0.08 * s, 0.008, zk, 0.01 * s, 14));
    merge(
        &mut bracket,
        place(
            rcyl(0.12 * s, -0.22 * s, 0.22 * s, 0.03 * s, 16),
            q_y(),
            Vec3::new(0.0, 0.0, zk),
        ),
    );
    o.add("bracket", bracket);
    let (hx, hy, hz) = (0.19 * s, 0.55 * s, 0.425 * s);
    let zc = zk + 0.06 * s + hz;
    let mut body = at(
        smooth::rounded([2.0 * hx, 2.0 * hy, 2.0 * hz], Soft::round(0.1 * s)),
        Vec3::new(0.0, 0.0, zc),
    );
    // (Cooling fins on the back.)
    for dz in [-0.3 * s, -0.18 * s, -0.06 * s, 0.06 * s, 0.18 * s, 0.3 * s] {
        merge(
            &mut body,
            at(
                brick(Vec3::new(0.18 * s, 0.86 * s, 0.03 * s), 0.008 * s),
                Vec3::new(-hx - 0.05 * s, 0.0, zc + dz),
            ),
        );
    }
    // Bezel ring round the lens, standing proud of it.
    let qp = q_prof_x();
    let (lw, lh) = if wl.round {
        (0.36 * s, 0.36 * s)
    } else {
        (0.45 * s, 0.33 * s)
    };
    let shape = |hx: f32, hy: f32| -> Vec<Vec2> {
        if wl.round {
            ngon(hx, 32, 0.0)
        } else {
            smooth::rounded_rect(hx, hy, 0.06 * s, 0.0, 3)
                .iter()
                .map(|p| Vec2::new(p.x, p.y))
                .collect()
        }
    };
    let bezel = profile::prism(
        &shape(lw + 0.06 * s, lh + 0.06 * s),
        &[shape(lw + 0.001, lh + 0.001)],
        0.014,
        0.003,
    );
    merge(&mut body, place(bezel, qp, Vec3::new(hx - 0.001, 0.0, zc)));
    o.add("body", body);
    // Behind the front: a dark tray with a row (or two) of bright optics,
    // each a small dome, as on a real lamp; not one white sheet.
    let across = if wl.round { 2 } else { 3 };
    let pitch = 2.0 * lw / across as f32 * if wl.round { 0.78 } else { 0.98 };
    let r = (0.4 * pitch).min(0.42 * lh);
    let mut lens = MeshData::default();
    let mut tray = profile::prism(&shape(lw, lh), &[], 0.004, 0.0);
    tray = at(tray, Vec3::new(0.0, 0.0, hx + 0.0015));
    for iy in 0..2 {
        for ix in 0..across {
            let p = Vec3::new(
                (ix as f32 - 0.5 * (across - 1) as f32) * pitch,
                (iy as f32 - 0.5) * 2.25 * r,
                hx + 0.003,
            );
            merge(&mut lens, at(optic(r), p));
            merge(
                &mut tray,
                at(ring(0.99 * r, 1.12 * r, -0.001, 0.0045, 14), p),
            );
        }
    }
    o.add("body", place(tray, qp, Vec3::new(0.0, 0.0, zc)));
    o.add("lens", place(lens, qp, Vec3::new(0.0, 0.0, zc)));
}

fn beacon(b: &Beacon, o: &mut Out) {
    let (d, h) = (b.diameter as f32, b.height as f32);
    o.add(
        "base",
        lathe(
            &[
                (0.0, -0.003),
                (0.5 * d, -0.003),
                (0.5 * d, 0.12 * h),
                (0.44 * d, 0.2 * h),
                (0.0, 0.2 * h),
            ],
            28,
        ),
    );
    let mut p = vec![(0.0, 0.17 * h), (0.4 * d, 0.17 * h), (0.4 * d, 0.6 * h)];
    for k in 1..=4 {
        let a = FRAC_PI_2 * k as f32 / 4.0;
        p.push((0.4 * d * a.cos(), 0.6 * h + 0.4 * h * a.sin()));
    }
    let mut dome = lathe(&p, 28);
    smooth::smooth_normals(&mut dome);
    o.add("dome", dome);
}

fn mirror(m: &Mirror, o: &mut Out) -> Result<(), String> {
    let d = m.rod_diameter as f32;
    let (reach, rise) = (m.reach as f32, m.rise as f32);
    let (gw, gh) = (m.size[0] as f32, m.size[1] as f32);
    let mut arm = place(rcyl(1.1 * d, -0.003, 0.01, 0.003, 20), q_y(), Vec3::ZERO);
    let path = fillet(
        &[
            Vec3::new(0.0, 0.004, 0.0),
            Vec3::new(0.0, reach, 0.0),
            Vec3::new(0.0, reach, rise),
        ],
        2.0 * d,
        [0.01, 0.01],
    )
    .map_err(|_| "reach and rise too short for the arm's bend".to_string())?;
    merge(&mut arm, smooth::sweep(&path, false, d * 0.5, 12));
    o.add("arm", arm);
    let (hw, hh) = (gw + 0.03, gh + 0.03);
    let c = Vec3::new(0.005, reach, rise + hh * 0.5 - 0.012);
    o.add(
        "housing",
        at(smooth::rounded([0.05, hw, hh], Soft::round(0.02)), c),
    );
    let glass = bevel_prism(
        &crect(gw * 0.5, gh * 0.5, 0.008),
        -0.02 - 0.0015,
        -0.02 + 0.004,
        0.0005,
        0.0,
    );
    o.add("glass", place(glass, q_prof_x(), Vec3::new(c.x, c.y, c.z)));
    if m.side == MirrorSide::Right {
        for (_, mesh) in o.0.iter_mut() {
            for v in mesh.positions.iter_mut().chain(mesh.normals.iter_mut()) {
                v[1] = -v[1];
            }
            for t in mesh.indices.chunks_exact_mut(3) {
                t.swap(1, 2);
            }
        }
    }
    Ok(())
}

fn wiper(w: &Wiper, o: &mut Out) {
    let (l, b) = (w.length as f32, w.blade as f32);
    let mut arm = rcyl(0.018, -0.003, 0.026, 0.004, 20);
    for (_, m) in fastener(0.012, BoltStyle::Nut, false) {
        merge(&mut arm, at(m, Vec3::new(0.0, 0.0, 0.026)));
    }
    merge(
        &mut arm,
        at(
            brick(Vec3::new(l, 0.014, 0.006), 0.0015),
            Vec3::new(l * 0.5, 0.0, 0.017),
        ),
    );
    merge(
        &mut arm,
        at(
            brick(Vec3::new(0.012, b, 0.01), 0.002),
            Vec3::new(l - 0.006, 0.0, 0.0105),
        ),
    );
    o.add("arm", arm);
    let blade = bevel_prism(
        &crect(0.003, b * 0.5 - 0.005, 0.0),
        0.001,
        0.0075,
        0.0008,
        0.0,
    );
    o.add("blade", at(blade, Vec3::new(l - 0.006, 0.0, 0.0)));
}

fn exhaust(e: &Exhaust, o: &mut Out) {
    let d = e.diameter as f32;
    let h = e.height as f32;
    let ro = d * 0.5;
    let wall = (0.06 * d).max(0.002);
    let ri = ro - wall;
    let mut path = vec![Vec3::new(0.0, 0.0, -0.002)];
    let zb = match e.tip {
        Tip::Angled => {
            let (rb, a) = (1.5 * d, 40f32.to_radians());
            let zb = h - rb * a.sin() - 0.6 * d * a.cos();
            path.push(Vec3::new(0.0, 0.0, zb));
            for k in 1..=6 {
                let th = a * k as f32 / 6.0;
                path.push(Vec3::new(-rb + rb * th.cos(), 0.0, zb + rb * th.sin()));
            }
            let end = *path.last().unwrap();
            path.push(end + Vec3::new(-a.sin(), 0.0, a.cos()) * 0.6 * d);
            zb
        }
        _ => {
            path.push(Vec3::new(0.0, 0.0, h));
            h
        }
    };
    o.add("pipe", hollow_sweep(&path, ro, ri, 24));
    // Base flange with four bolts, a band clamp and a stay to the surface.
    let mut br = bevel_prism(&crect(1.3 * d, 1.3 * d, 0.4 * d), -0.004, 0.006, 0.0, 0.002);
    let bd = 0.12 * d + 0.004;
    for (sx, sy) in [(1.0f32, 1.0f32), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
        for (_, m) in fastener(bd, BoltStyle::Hex, true) {
            merge(
                &mut br,
                at(m, Vec3::new(sx * 0.95 * d, sy * 0.95 * d, 0.006)),
            );
        }
    }
    let zc = 0.45 * zb;
    merge(
        &mut br,
        at(
            ring(ro - 0.001, ro + 0.005, -0.012, 0.012, 24),
            Vec3::new(0.0, 0.0, zc),
        ),
    );
    let foot = Vec3::new(1.3 * d + 0.03, 0.0, 0.0);
    merge(
        &mut br,
        smooth::sweep(
            &[Vec3::new(ro + 0.003, 0.0, zc), foot + Vec3::Z * 0.004],
            false,
            0.005,
            10,
        ),
    );
    merge(&mut br, at(rcyl(0.012, -0.003, 0.006, 0.002, 16), foot));
    o.add("bracket", br);
    if e.tip == Tip::RainCap {
        let tf = (0.04 * d).max(0.003);
        let rf = ro + 0.004;
        let hz = h + wall * 0.5 + 0.003;
        let hinge_at = Vec3::new(-ro - 0.004, 0.0, hz);
        let flap = at(
            rcyl(rf, 0.0, tf, tf * 0.4, 24),
            Vec3::new(hinge_at.x + rf, 0.0, hz),
        );
        let mut cap = turn_about(flap, Quat::from_rotation_y(-25f32.to_radians()), hinge_at);
        let lug_top = hz + 0.004;
        let lug_bot = h - 0.025;
        merge(
            &mut cap,
            at(
                brick(Vec3::new(0.014, 0.02, lug_top - lug_bot), 0.002),
                Vec3::new(-ro - 0.006, 0.0, (lug_top + lug_bot) * 0.5),
            ),
        );
        o.add("cap", cap);
    }
}

fn seat(s: &Seat, o: &mut Out) {
    let w = s.width as f32;
    let hs = s.height as f32;
    let hb = s.back_height as f32;
    let ct = 0.1;
    let mut fr = MeshData::default();
    for y in [-0.3 * w, 0.3 * w] {
        merge(
            &mut fr,
            at(
                brick(Vec3::new(0.42, 0.035, 0.03), 0.004),
                Vec3::new(0.0, y, 0.012),
            ),
        );
    }
    merge(
        &mut fr,
        at(
            brick(Vec3::new(0.46, 0.75 * w, 0.05), 0.008),
            Vec3::new(0.0, 0.0, 0.047),
        ),
    );
    let pan_top = hs - ct + 0.006;
    let pan_bot = pan_top - 0.035;
    let bh = (pan_bot + 0.004) - 0.068;
    merge(
        &mut fr,
        at(
            boot(0.3 * w, 0.27 * w, bh, 4, 0.008),
            Vec3::new(0.0, 0.0, 0.068),
        ),
    );
    merge(
        &mut fr,
        at(
            brick(Vec3::new(0.9 * w, w + 0.08, 0.035), 0.008),
            Vec3::new(0.0, 0.0, pan_top - 0.0175),
        ),
    );
    let mut cu = at(
        crate::pieces_body::cushion_pad(0.92 * w + 0.02, 0.98 * w, ct, 5, 0.1),
        Vec3::new(0.02, 0.0, hs - ct * 0.5 + 0.004),
    );
    // Backrest leaning back, seated into the cushion's rear; shell behind.
    let q = Quat::from_rotation_y(-10f32.to_radians());
    let bottom = Vec3::new(0.02 - 0.46 * w + 0.07, 0.0, hs - 0.03);
    let c = bottom + q * Vec3::new(0.0, 0.0, hb * 0.5);
    let stand = q * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2) * Quat::from_rotation_z(PI);
    merge(
        &mut cu,
        place(
            crate::pieces_body::cushion_pad(hb, 0.95 * w, 0.105, 7, 0.16),
            stand,
            c,
        ),
    );
    if s.belt {
        crate::pieces_body::lap_belt(o, 0.98 * w, hs + 0.004, -0.02, Some(pan_top));
    }
    merge(
        &mut fr,
        place(
            smooth::rounded([0.022, 0.86 * w, 0.78 * hb], Soft::round(0.009)),
            q,
            c + q * Vec3::new(-0.057, 0.0, 0.03 * hb),
        ),
    );
    if s.armrests {
        let za = hs + 0.2;
        for side in [1.0f32, -1.0] {
            let y = side * (w * 0.5 + 0.025);
            merge(
                &mut fr,
                at(
                    rcyl(0.012, pan_top - 0.004, za + 0.004, 0.003, 12),
                    Vec3::new(0.0, y, 0.0),
                ),
            );
            merge(
                &mut cu,
                at(
                    smooth::rounded([0.28, 0.065, 0.05], Soft::round(0.012)),
                    Vec3::new(0.05, y, za + 0.025),
                ),
            );
        }
    }
    o.add("frame", fr);
    o.add("cushion", cu);
}

fn joystick(j: &Joystick, o: &mut Out) {
    let s = j.height as f32 / 0.17;
    let mut body = rcyl(0.045 * s, -0.003, 0.008, 0.003, 24);
    merge(&mut body, rcyl(0.007 * s, 0.04 * s, 0.1 * s, 0.002, 10));
    o.add("body", body);
    o.add(
        "boot",
        at(
            boot(0.036 * s, 0.014 * s, 0.05 * s, 4, 0.004 * s),
            Vec3::new(0.0, 0.0, 0.004),
        ),
    );
    let prof: Vec<(f32, f32)> = [
        (0.0, 0.085),
        (0.017, 0.085),
        (0.021, 0.1),
        (0.022, 0.13),
        (0.02, 0.155),
        (0.014, 0.168),
        (0.0, 0.172),
    ]
    .iter()
    .map(|&(r, z)| (r * s, z * s))
    .collect();
    let mut grip = lathe(&prof, 20);
    for p in &mut grip.positions {
        p[0] *= 1.12;
    }
    smooth::smooth_normals(&mut grip);
    o.add("grip", grip);
    let mut btn = at(
        lathe(
            &[
                (0.006 * s, 0.164 * s),
                (0.006 * s, 0.172 * s),
                (0.0, 0.177 * s),
            ],
            12,
        ),
        Vec3::new(0.004 * s, 0.0, 0.0),
    );
    let trig = lathe(
        &[
            (0.005 * s, -0.006 * s),
            (0.005 * s, 0.002 * s),
            (0.0, 0.0045 * s),
        ],
        12,
    );
    merge(
        &mut btn,
        place(trig, q_x(), Vec3::new(0.022 * 1.12 * s, 0.0, 0.125 * s)),
    );
    o.add("button", btn);
}

fn pedal(p: &Pedal, o: &mut Out) {
    let (w, l) = (p.width as f32, p.length as f32);
    let a = (p.angle_deg as f32).to_radians();
    let hinge_at = Vec3::new(0.0, 0.0, 0.03);
    let q = Quat::from_rotation_y(-a);
    let mut metal = at(
        brick(Vec3::new(0.05, 0.8 * w, 0.03), 0.005),
        Vec3::new(0.0, 0.0, 0.012),
    );
    merge(
        &mut metal,
        place(rcyl(0.012, -0.4 * w, 0.4 * w, 0.003, 14), q_y(), hinge_at),
    );
    let pad = at(
        brick(Vec3::new(l + 0.005, w, 0.012), 0.003),
        Vec3::new((l - 0.005) * 0.5, 0.0, 0.002),
    );
    merge(&mut metal, place(pad, q, hinge_at));
    let under = hinge_at + q * Vec3::new(0.65 * l, 0.0, -0.004);
    merge(
        &mut metal,
        at(
            rcyl(0.008, -0.003, under.z + 0.006, 0.002, 12),
            Vec3::new(under.x, 0.0, 0.0),
        ),
    );
    merge(
        &mut metal,
        at(
            rcyl(0.02, -0.003, 0.004, 0.0015, 16),
            Vec3::new(under.x, 0.0, 0.0),
        ),
    );
    o.add("metal", metal);
    let mut rubber = MeshData::default();
    for k in 0..4 {
        let x = l * (0.2 + 0.65 * k as f32 / 3.0);
        let rib = at(
            brick(Vec3::new(0.012, w - 0.016, 0.006), 0.002),
            Vec3::new(x, 0.0, 0.01),
        );
        merge(&mut rubber, place(rib, q, hinge_at));
    }
    o.add("rubber", rubber);
}

fn display(d: &Display, o: &mut Out) {
    let (sw, sh) = (d.size[0] as f32, d.size[1] as f32);
    let ph = d.post as f32;
    let q = Quat::from_rotation_y((d.tilt_deg as f32).to_radians());
    let mut body = rcyl(0.03, -0.003, 0.008, 0.003, 20);
    merge(&mut body, rcyl(0.01, 0.004, ph, 0.002, 12));
    let ball: Vec<(f32, f32)> = (0..=6)
        .map(|k| {
            let a = -FRAC_PI_2 + PI * k as f32 / 6.0;
            (0.018 * a.cos(), ph + 0.018 * a.sin())
        })
        .collect();
    merge(&mut body, lathe(&ball, 16));
    let ball_at = Vec3::new(0.0, 0.0, ph);
    let c = ball_at - q * Vec3::new(0.03, 0.0, 0.0);
    merge(
        &mut body,
        place(
            smooth::rounded([0.03, sw + 0.036, sh + 0.036], Soft::round(0.006)),
            q,
            c,
        ),
    );
    let rr = |hx: f32, hy: f32, r: f32| -> Vec<Vec2> {
        smooth::rounded_rect(hx, hy, r, 0.0, 3)
            .iter()
            .map(|p| Vec2::new(p.x, p.y))
            .collect()
    };
    let ring = profile::prism(
        &rr(sw * 0.5 + 0.008, sh * 0.5 + 0.008, 0.005),
        &[rr(sw * 0.5 + 0.001, sh * 0.5 + 0.001, 0.003)],
        0.006,
        0.0012,
    );
    let ring = place(ring, q_prof_x(), Vec3::new(-0.0165, 0.0, 0.0));
    merge(&mut body, place(ring, q, c));
    o.add("body", body);
    let screen = bevel_prism(
        &crect(sw * 0.5, sh * 0.5, 0.004),
        -0.016,
        -0.012,
        0.0005,
        0.0,
    );
    o.add("screen", place(place(screen, q_prof_x(), Vec3::ZERO), q, c));
}

fn steering_wheel(s: &SteeringWheel, o: &mut Out) {
    let t = (s.tilt_deg as f32).to_radians();
    let lc = s.column as f32;
    let a = Vec3::new(-t.sin(), 0.0, t.cos());
    let q = Quat::from_rotation_arc(Vec3::Z, a);
    let mut col = rcyl(0.05, -0.003, 0.008, 0.002, 20);
    merge(
        &mut col,
        place(rcyl(0.022, 0.002, lc, 0.004, 16), q, Vec3::ZERO),
    );
    merge(
        &mut col,
        place(rcyl(0.035, lc - 0.01, lc + 0.03, 0.008, 20), q, Vec3::ZERO),
    );
    let r = s.diameter as f32 * 0.5 - 0.015;
    let c = a * (lc + 0.045);
    let (u, v) = (q * Vec3::X, q * Vec3::Y);
    let rim: Vec<Vec3> = (0..40)
        .map(|k| {
            let th = TAU * k as f32 / 40.0;
            c + (u * th.cos() + v * th.sin()) * r
        })
        .collect();
    o.add("rim", smooth::sweep(&rim, true, 0.015, 10));
    for k in 0..3 {
        let th = FRAC_PI_2 + TAU * k as f32 / 3.0;
        let dir = u * th.cos() + v * th.sin();
        let start = a * (lc + 0.02) + dir * 0.02;
        merge(
            &mut col,
            smooth::sweep(&[start, c + dir * r], false, 0.007, 8),
        );
    }
    o.add("column", col);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::custom::{build, CustomMachine};
    use vs_kernel::preview::PreviewKernel;

    fn tris(d: &Detail) -> usize {
        expand(d)
            .unwrap()
            .iter()
            .map(|(_, m)| m.indices.len() / 3)
            .sum()
    }

    /// Each detail kind with its defaults and with a second size set, and
    /// how it is seated on the base box (top face at z = 0): position and
    /// rotation.
    fn cases() -> Vec<(String, [f64; 3], [f64; 3])> {
        let c = |j: &str, p: [f64; 3], r: [f64; 3]| (j.to_string(), p, r);
        let up = [0.0; 3];
        // Things built round Y on the origin sit on the box at their radius.
        vec![
            c(r#"{"kind":"bolts"}"#, up, up),
            c(
                r#"{"kind":"bolts","size":0.03,"style":"nut","count":4,"pattern":"circle","radius":0.12}"#,
                up,
                up,
            ),
            c(
                r#"{"kind":"bolts","style":"rivet","count":5,"spacing":0.04,"along":"y"}"#,
                up,
                up,
            ),
            c(
                r#"{"kind":"hose","points":[[0,0,0],[0,0,0.4],[0.6,0,0.6],[1.0,0,0]]}"#,
                up,
                up,
            ),
            c(
                r#"{"kind":"hose","points":[[-0.6,0,0],[-0.6,0,0.5],[0.6,0.2,0.55],[0.6,0.2,0]],"diameter":0.04,"clamps":3,"sag":0.05}"#,
                up,
                up,
            ),
            c(r#"{"kind":"pin"}"#, [0.0, 0.0, 0.03], up),
            c(
                r#"{"kind":"pin","diameter":0.09,"span":0.6,"boss_diameter":0.25,"boss_length":0.07}"#,
                [0.0, 0.0, 0.1],
                up,
            ),
            c(r#"{"kind":"tyre"}"#, [0.0, 0.0, 0.49], up),
            c(
                r#"{"kind":"tyre","diameter":1.6,"width":0.5,"tread":"rib","nuts":10,"rim_diameter":0.9}"#,
                [0.0, 0.0, 0.79],
                up,
            ),
            c(
                r#"{"kind":"tyre","tread":"drive","diameter":1.05,"width":0.28,"nuts":10}"#,
                [0.0, 0.0, 0.52],
                up,
            ),
            c(
                r#"{"kind":"tyre","tread":"rock","diameter":1.62,"width":0.6,"nuts":16}"#,
                [0.0, 0.0, 0.8],
                up,
            ),
            c(r#"{"kind":"leaf_axle"}"#, [0.0, 0.0, 0.145], up),
            c(
                r#"{"kind":"leaf_axle","underslung":true,"frame_z":0.16,"arch":0.05}"#,
                [0.0, 0.0, 0.145],
                up,
            ),
            c(
                r#"{"kind":"leaf_axle","style":"drive","spring_length":1.3,"leaves":9,"leaf_width":0.09,"leaf_thickness":0.013,"arch":0.11,"beam":0.13,"drum":0.42,"frame_z":0.46,"spring_spacing":0.86,"track":1.7,"shocks":true}"#,
                [0.0, 0.0, 0.205],
                up,
            ),
            c(
                r#"{"kind":"leaf_axle","style":"steer","spring_length":1.4,"leaves":4,"leaf_width":0.09,"leaf_thickness":0.016,"arch":0.09,"beam":0.12,"drum":0.4,"frame_z":0.41,"spring_spacing":0.86,"track":1.8,"shocks":true}"#,
                [0.0, 0.0, 0.195],
                up,
            ),
            c(r#"{"kind":"trailer_coupler"}"#, [0.0, 0.0, 0.449], up),
            c(r#"{"kind":"track_roller"}"#, [0.0, 0.0, 0.075], up),
            c(
                r#"{"kind":"track_roller","diameter":0.25,"width":0.35}"#,
                [0.0, 0.0, 0.12],
                up,
            ),
            c(r#"{"kind":"idler"}"#, [0.0, 0.0, 0.19], up),
            c(
                r#"{"kind":"idler","diameter":0.7,"width":0.4}"#,
                [0.0, 0.0, 0.34],
                up,
            ),
            c(r#"{"kind":"sprocket"}"#, [0.0, 0.0, 0.2], up),
            c(
                r#"{"kind":"sprocket","diameter":0.7,"teeth":25,"width":0.08,"hub_width":0.3}"#,
                [0.0, 0.0, 0.35],
                up,
            ),
            c(
                r#"{"kind":"grab_rail","points":[[0,0,0],[0.6,0,0]]}"#,
                up,
                up,
            ),
            c(
                r#"{"kind":"grab_rail","points":[[0,0,0],[0.5,0,0],[0.8,0.4,0],[0.8,1.0,0]],"height":0.4,"diameter":0.04}"#,
                up,
                up,
            ),
            c(r#"{"kind":"step"}"#, up, [90.0, 0.0, 0.0]),
            c(
                r#"{"kind":"step","width":0.7,"depth":0.3,"rise":0.3}"#,
                up,
                [90.0, 0.0, 0.0],
            ),
            c(r#"{"kind":"grating"}"#, up, up),
            c(
                r#"{"kind":"grating","size":[1.5,0.6],"depth":0.05,"pitch":0.04}"#,
                up,
                up,
            ),
            c(r#"{"kind":"grille"}"#, up, up),
            c(
                r#"{"kind":"grille","size":[0.8,0.5],"bars":5,"along":"y","depth":0.05,"bar_diameter":0.02,"frame":0.04}"#,
                up,
                up,
            ),
            c(r#"{"kind":"louvres"}"#, up, up),
            c(
                r#"{"kind":"louvres","size":[0.9,0.6],"slats":10,"angle_deg":50,"depth":0.06,"frame":0.05}"#,
                up,
                up,
            ),
            c(r#"{"kind":"hinge"}"#, up, up),
            c(
                r#"{"kind":"hinge","length":0.4,"diameter":0.035,"knuckles":5,"leaf_width":0.08}"#,
                up,
                up,
            ),
            c(r#"{"kind":"latch"}"#, up, up),
            c(r#"{"kind":"latch","length":0.25}"#, up, up),
            c(r#"{"kind":"decal","sign":"warning"}"#, up, up),
            c(r#"{"kind":"decal","sign":"crush"}"#, up, up),
            c(r#"{"kind":"decal","sign":"hot"}"#, up, up),
            c(r#"{"kind":"decal","sign":"no_step"}"#, up, up),
            c(r#"{"kind":"decal","sign":"lift"}"#, up, up),
            c(r#"{"kind":"decal","sign":"tie_down"}"#, up, up),
            c(r#"{"kind":"decal","sign":"grease"}"#, up, up),
            c(r#"{"kind":"decal","sign":"fuel"}"#, up, up),
            c(
                r#"{"kind":"decal","sign":"hazard","size":[0.6,0.08]}"#,
                up,
                up,
            ),
            c(
                r#"{"kind":"decal","sign":"data_plate","size":[0.12,0.08]}"#,
                up,
                up,
            ),
            c(r#"{"kind":"filler_cap"}"#, up, up),
            c(r#"{"kind":"filler_cap","diameter":0.18}"#, up, up),
            c(
                r#"{"kind":"weld_bead","points":[[0,0,0],[0.3,0,0]]}"#,
                up,
                up,
            ),
            c(
                r#"{"kind":"weld_bead","points":[[0,0,0],[0.2,0,0],[0.3,0.2,0]],"size":0.014}"#,
                up,
                up,
            ),
            c(
                r#"{"kind":"panel_gap","points":[[0,0,0],[0.5,0,0]]}"#,
                up,
                up,
            ),
            c(
                r#"{"kind":"panel_gap","points":[[0,0,0],[0.3,0.1,0],[0.3,0.6,0]],"width":0.008}"#,
                up,
                up,
            ),
            c(r#"{"kind":"work_light"}"#, up, up),
            c(r#"{"kind":"work_light","width":0.2,"round":true}"#, up, up),
            c(r#"{"kind":"beacon"}"#, up, up),
            c(r#"{"kind":"beacon","diameter":0.2,"height":0.25}"#, up, up),
            c(r#"{"kind":"mirror"}"#, up, [90.0, 0.0, 0.0]),
            c(
                r#"{"kind":"mirror","reach":0.4,"rise":0.3,"size":[0.25,0.35],"rod_diameter":0.03}"#,
                up,
                [90.0, 0.0, 0.0],
            ),
            c(r#"{"kind":"wiper"}"#, up, up),
            c(r#"{"kind":"wiper","length":0.8,"blade":0.7}"#, up, up),
            c(r#"{"kind":"exhaust"}"#, up, up),
            c(
                r#"{"kind":"exhaust","diameter":0.15,"height":0.8,"tip":"rain_cap"}"#,
                up,
                up,
            ),
            c(r#"{"kind":"exhaust","tip":"straight"}"#, up, up),
            c(r#"{"kind":"seat"}"#, up, up),
            c(
                r#"{"kind":"seat","width":0.42,"height":0.38,"back_height":0.45,"armrests":false}"#,
                up,
                up,
            ),
            c(r#"{"kind":"joystick"}"#, up, up),
            c(r#"{"kind":"joystick","height":0.25}"#, up, up),
            c(r#"{"kind":"pedal"}"#, up, up),
            c(
                r#"{"kind":"pedal","width":0.2,"length":0.3,"angle_deg":25}"#,
                up,
                up,
            ),
            c(r#"{"kind":"display"}"#, up, up),
            c(
                r#"{"kind":"display","size":[0.3,0.2],"post":0.2,"tilt_deg":25}"#,
                up,
                up,
            ),
            c(r#"{"kind":"steering_wheel"}"#, up, up),
            c(
                r#"{"kind":"steering_wheel","diameter":0.45,"column":0.8,"tilt_deg":40}"#,
                up,
                up,
            ),
        ]
    }

    fn machine_with(json: &str, pos: [f64; 3], rot: [f64; 3]) -> CustomMachine {
        let mut d: serde_json::Value = serde_json::from_str(json).unwrap();
        let kind: Detail = serde_json::from_value(d.clone()).unwrap();
        // Every role in its own (opaque) material, so flicker between roles
        // is caught.
        let roles = kind.roles();
        let mut mats = vec![serde_json::json!({"name": "base", "color": [0.3, 0.3, 0.3]})];
        let mut map = serde_json::Map::new();
        for (i, r) in roles.iter().enumerate() {
            mats.push(
                serde_json::json!({"name": format!("m_{r}"), "color": [0.1 * i as f32, 0.5, 0.5]}),
            );
            map.insert(r.to_string(), serde_json::json!(format!("m_{r}")));
        }
        d["position"] = serde_json::json!(pos);
        d["rotation_deg"] = serde_json::json!(rot);
        d["materials"] = serde_json::Value::Object(map);
        serde_json::from_value(serde_json::json!({
            "materials": mats,
            "parts": [
                {"name": "base", "shape": {"type": "box", "size": [3.0, 3.0, 0.4]}, "position": [0, 0, -0.2], "material": "base"},
                {"name": "detail", "parent": "base", "position": [0, 0, 0.2], "material": "base", "details": [d]}
            ]
        }))
        .unwrap()
    }

    #[test]
    fn every_detail_passes_the_rules_on_its_own() {
        let mut bad = Vec::new();
        for (json, pos, rot) in cases() {
            let m = machine_with(&json, pos, rot);
            let s = build(&mut PreviewKernel::new(), &m).unwrap_or_else(|e| panic!("{json}: {e}"));
            let v = vs_scene::rules::check(&s, &Default::default());
            if !v.is_empty() {
                bad.push(format!("{json}:\n{}", vs_scene::rules::report(&v)));
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    #[test]
    fn triangle_budgets() {
        for json in [
            r#"{"kind":"bolts"}"#,
            r#"{"kind":"bolts","style":"nut"}"#,
            r#"{"kind":"bolts","style":"rivet"}"#,
        ] {
            let d: Detail = serde_json::from_str(json).unwrap();
            assert!(tris(&d) < 150, "{json}: {} tris", tris(&d));
        }
        for json in [
            r#"{"kind":"tyre"}"#,
            r#"{"kind":"tyre","tread":"rib"}"#,
            r#"{"kind":"tyre","diameter":2.5,"width":0.8,"nuts":12}"#,
        ] {
            let d: Detail = serde_json::from_str(json).unwrap();
            assert!(tris(&d) < 7000, "{json}: {} tris", tris(&d));
        }
        for (json, _, _) in cases() {
            let d: Detail = serde_json::from_str(&json).unwrap();
            let most = if matches!(
                d,
                Detail::LeafAxle(_) | Detail::TrailerCoupler(_) | Detail::Seat(_)
            ) {
                31_000
            } else {
                12_000
            };
            assert!(tris(&d) < most, "{json}: {} tris", tris(&d));
        }
    }

    #[test]
    fn hose_refuses_bends_tighter_than_six_diameters() {
        let d: Detail = serde_json::from_str(
            r#"{"kind":"hose","points":[[0,0,0],[0.3,0,0],[0.3,0.12,0],[0.6,0.12,0]],"diameter":0.03,"sag":0}"#,
        )
        .unwrap();
        let e = expand(&d).unwrap_err();
        assert!(e.contains("6x its diameter"), "{e}");
        // Spread out, the same route fits.
        let d: Detail = serde_json::from_str(
            r#"{"kind":"hose","points":[[0,0,0],[0.6,0,0],[0.6,0.6,0],[1.2,0.6,0]],"diameter":0.03,"sag":0}"#,
        )
        .unwrap();
        expand(&d).unwrap();
        // Ends too short for their fittings.
        let d: Detail =
            serde_json::from_str(r#"{"kind":"hose","points":[[0,0,0],[0.05,0,0],[0.05,0.5,0]]}"#)
                .unwrap();
        assert!(expand(&d).unwrap_err().contains("fitting"));
    }

    #[test]
    fn hose_bends_stay_within_the_radius() {
        let h = Hose {
            points: vec![
                [0.0, 0.0, 0.0],
                [0.5, 0.0, 0.0],
                [0.5, 0.5, 0.3],
                [1.2, 0.6, 0.0],
            ],
            diameter: 0.02,
            sag: 0.05,
            clamps: 2,
            ends: [HoseEndKind::Crimp; 2],
        };
        let mut o = Out::default();
        hose(&h, &mut o).unwrap();
        // Recompute the centre line and check every three points' circle.
        let pts: Vec<Vec3> = h.points.iter().map(|p| v3(*p)).collect();
        let mut ctrl = vec![pts[0]];
        for w in pts.windows(2) {
            let l = w[0].distance(w[1]);
            if l > 12.0 * 0.02 {
                ctrl.push((w[0] + w[1]) * 0.5 - Vec3::Z * 0.05 * l);
            }
            ctrl.push(w[1]);
        }
        let keep = 3.05 * 0.02;
        let Ok(path) = fillet(&ctrl, 0.12, [keep, keep]) else {
            panic!()
        };
        for w in path.windows(3) {
            let (a, b, c) = (w[0], w[1], w[2]);
            let area2 = (b - a).cross(c - a).length();
            if area2 < 1e-9 {
                continue;
            }
            let r = a.distance(b) * b.distance(c) * c.distance(a) / (2.0 * area2);
            assert!(r > 0.12 * 0.97, "radius {r}");
        }
    }

    #[test]
    fn bad_params_and_roles_are_refused_with_the_part_and_detail() {
        let mut m = machine_with(r#"{"kind":"bolts","size":0.5}"#, [0.0; 3], [0.0; 3]);
        let e = build(&mut PreviewKernel::new(), &m)
            .unwrap_err()
            .to_string();
        assert!(
            e.contains("part `detail`") && e.contains("detail 0") && e.contains("size"),
            "{e}"
        );
        m = machine_with(r#"{"kind":"bolts"}"#, [0.0; 3], [0.0; 3]);
        m.parts[1].details[0]
            .materials
            .insert("lens".into(), "base".into());
        let e = build(&mut PreviewKernel::new(), &m)
            .unwrap_err()
            .to_string();
        assert!(e.contains("role `lens`"), "{e}");
        m.parts[1].details[0].materials.clear();
        m.parts[1].details[0]
            .materials
            .insert("bolt".into(), "nope".into());
        let e = build(&mut PreviewKernel::new(), &m)
            .unwrap_err()
            .to_string();
        assert!(e.contains("unknown material `nope`"), "{e}");
    }

    #[test]
    fn doc_names_every_kind() {
        for (json, _, _) in cases() {
            let d: Detail = serde_json::from_str(&json).unwrap();
            assert!(
                crate::pieces::pieces_doc().contains(&format!("- {}:", d.name()))
                    || DOC.contains(&format!("{}:", d.name())),
                "{} missing from DOC",
                d.name()
            );
        }
    }
}
