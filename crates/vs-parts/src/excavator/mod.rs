//! Tracked hydraulic excavator.
//!
//! Built from typed parameters (defaults: 20 t class; see [`preset`] for
//! others). All lengths are metres, angles radians. Machine axes: X forward,
//! Y left, Z up, origin on the ground under the swing axis.
//!
//! Everything that moves on the real machine moves here, driven by joints
//! the game can animate:
//! - `swing`, `boom`, `stick`, `bucket`: revolute joints on the pins;
//! - `track_l`, `track_r`: track travel in metres. Shoes ride the track
//!   loop; sprockets, idlers and rollers turn with it;
//! - hydraulic cylinders aim at their pins and extend with the joints;
//! - the bucket linkage (side links + H-link) closes as the bucket turns;
//! - hoses flex between the parts they connect.

mod front;
mod undercarriage;
mod upper;

use serde::{Deserialize, Serialize};
use vs_kernel::{Kernel, TessellationParams};
use vs_scene::{Material, Scene};

use crate::builder::{srgb_to_linear, BuildError, BuildResult, Ctx};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Params {
    /// Overall track length, idler to sprocket.
    pub track_length: f64,
    pub track_height: f64,
    pub shoe_width: f64,
    /// Track centre-to-centre distance.
    pub track_gauge: f64,
    /// Track chain pitch (shoe length).
    pub shoe_pitch: f64,
    /// Upper structure: rear (tail swing radius) and front extent from the swing axis.
    pub tail_radius: f64,
    pub upper_front: f64,
    pub upper_width: f64,
    pub cab_length: f64,
    pub cab_width: f64,
    pub cab_height: f64,
    /// Pin-to-pin lengths.
    pub boom_length: f64,
    pub stick_length: f64,
    pub bucket_width: f64,
    /// Tip radius: bucket pin to tooth tip.
    pub bucket_radius: f64,
    /// Bars in front of the windscreen (falling object guard).
    pub front_guard: bool,
    /// sRGB colours (0-1).
    pub paint: [f32; 3],
    pub undercarriage: [f32; 3],
    pub cylinder_paint: [f32; 3],
    pub bucket_paint: [f32; 3],
    /// 0 = brand new, 0.35 = working machine, 0.7 = worn, 1 = derelict.
    pub condition: f32,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            track_length: 4.45,
            track_height: 0.92,
            shoe_width: 0.79,
            track_gauge: 2.38,
            shoe_pitch: 0.19,
            tail_radius: 2.75,
            upper_front: 1.85,
            upper_width: 2.54,
            cab_length: 1.65,
            cab_width: 1.0,
            cab_height: 1.8,
            boom_length: 5.7,
            stick_length: 2.9,
            bucket_width: 1.2,
            bucket_radius: 1.45,
            front_guard: false,
            paint: [0.949, 0.635, 0.047],
            undercarriage: [0.07, 0.07, 0.075],
            cylinder_paint: [0.949, 0.635, 0.047],
            bucket_paint: [0.24, 0.24, 0.25],
            condition: 0.35,
        }
    }
}

/// Named starting points for common machine classes.
pub const PRESETS: &[&str] = &["20 t class", "100 t class"];

pub fn preset(name: &str) -> Option<Params> {
    match name {
        "20 t class" => Some(Params::default()),
        "100 t class" => Some(Params {
            track_length: 6.8,
            track_height: 1.55,
            shoe_width: 0.75,
            track_gauge: 3.6,
            shoe_pitch: 0.26,
            tail_radius: 4.85,
            upper_front: 2.7,
            upper_width: 4.3,
            cab_length: 1.95,
            cab_width: 1.15,
            cab_height: 1.95,
            boom_length: 8.5,
            stick_length: 3.9,
            bucket_width: 2.6,
            bucket_radius: 2.45,
            front_guard: true,
            paint: [0.93, 0.40, 0.10],
            undercarriage: [0.06, 0.06, 0.065],
            cylinder_paint: [0.05, 0.05, 0.055],
            bucket_paint: [0.22, 0.22, 0.23],
            condition: 0.25,
        }),
        _ => None,
    }
}

/// A numeric parameter: its key, label and allowed range (metres).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Field {
    pub key: &'static str,
    pub label: &'static str,
    pub group: &'static str,
    pub min: f64,
    pub max: f64,
}

const fn field(
    key: &'static str,
    label: &'static str,
    group: &'static str,
    min: f64,
    max: f64,
) -> Field {
    Field {
        key,
        label,
        group,
        min,
        max,
    }
}

/// Every numeric parameter, in display order. Validation, the properties
/// panel and the MCP tools all read limits from here.
pub const FIELDS: &[Field] = &[
    field("track_length", "Track length", "Undercarriage", 1.5, 9.0),
    field("track_height", "Track height", "Undercarriage", 0.4, 2.0),
    field("shoe_width", "Shoe width", "Undercarriage", 0.25, 1.2),
    field("track_gauge", "Track gauge", "Undercarriage", 0.8, 4.5),
    field("shoe_pitch", "Shoe pitch", "Undercarriage", 0.1, 0.4),
    field("tail_radius", "Tail swing radius", "Upper", 0.8, 5.0),
    field("upper_front", "Upper front", "Upper", 0.8, 4.0),
    field("upper_width", "Upper width", "Upper", 1.0, 4.5),
    field("cab_length", "Cab length", "Cab", 0.8, 2.5),
    field("cab_width", "Cab width", "Cab", 0.6, 1.5),
    field("cab_height", "Cab height", "Cab", 1.0, 2.6),
    field("boom_length", "Boom length", "Front", 1.5, 12.0),
    field("stick_length", "Stick length", "Front", 0.8, 6.0),
    field("bucket_width", "Bucket width", "Front", 0.3, 3.0),
    field("bucket_radius", "Bucket tip radius", "Front", 0.4, 2.8),
];

impl Params {
    pub fn get(&self, key: &str) -> Option<f64> {
        Some(match key {
            "track_length" => self.track_length,
            "track_height" => self.track_height,
            "shoe_width" => self.shoe_width,
            "track_gauge" => self.track_gauge,
            "shoe_pitch" => self.shoe_pitch,
            "tail_radius" => self.tail_radius,
            "upper_front" => self.upper_front,
            "upper_width" => self.upper_width,
            "cab_length" => self.cab_length,
            "cab_width" => self.cab_width,
            "cab_height" => self.cab_height,
            "boom_length" => self.boom_length,
            "stick_length" => self.stick_length,
            "bucket_width" => self.bucket_width,
            "bucket_radius" => self.bucket_radius,
            _ => return None,
        })
    }

    pub fn validate(&self) -> BuildResult<()> {
        for f in FIELDS {
            let v = self.get(f.key).expect("every field has a getter");
            if !(v.is_finite() && (f.min..=f.max).contains(&v)) {
                return Err(BuildError::Param(format!(
                    "{} = {v} is outside {}..{} m",
                    f.key, f.min, f.max
                )));
            }
        }
        if self.track_gauge <= self.shoe_width + 0.2 {
            return Err(BuildError::Param(
                "track_gauge must exceed shoe_width by at least 0.2 m".into(),
            ));
        }
        if self.cab_width > self.upper_width / 2.0 {
            return Err(BuildError::Param(
                "cab_width must be at most half of upper_width".into(),
            ));
        }
        if self.cab_length > self.upper_front + 0.5 {
            return Err(BuildError::Param(
                "cab_length must fit on the upper (at most upper_front + 0.5 m)".into(),
            ));
        }
        if !(0.0..=1.0).contains(&self.condition) {
            return Err(BuildError::Param(
                "condition must be 0 (new) to 1 (derelict)".into(),
            ));
        }
        if self.track_length < self.track_height * 2.5 {
            return Err(BuildError::Param(
                "track_length must be at least 2.5 x track_height".into(),
            ));
        }
        for (name, c) in [
            ("paint", self.paint),
            ("undercarriage", self.undercarriage),
            ("cylinder_paint", self.cylinder_paint),
            ("bucket_paint", self.bucket_paint),
        ] {
            if c.iter().any(|v| !(0.0..=1.0).contains(v)) {
                return Err(BuildError::Param(format!("{name} must be sRGB 0..1")));
            }
        }
        Ok(())
    }
}

// Material slots.
pub(crate) const PAINT: usize = 0;
pub(crate) const TRACK: usize = 1;
pub(crate) const GLASS: usize = 2;
pub(crate) const STEEL: usize = 3;
pub(crate) const CHROME: usize = 4;
pub(crate) const DARK: usize = 5;
pub(crate) const FRAME: usize = 6;
pub(crate) const HOSE: usize = 7;
pub(crate) const LENS: usize = 8;
pub(crate) const MIRROR: usize = 9;
pub(crate) const CYLINDER: usize = 10;
pub(crate) const BUCKET: usize = 11;
pub(crate) const SEAT: usize = 12;
pub(crate) const TRIM: usize = 13;
pub(crate) const FLOOR: usize = 14;
pub(crate) const SCREEN: usize = 15;
pub(crate) const TREAD: usize = 16;

fn materials(p: &Params) -> Vec<Material> {
    use vs_scene::Finish;
    let m = |name: &str, c: [f32; 3], roughness: f32, metallic: f32, wear: f32| Material {
        name: name.into(),
        base_color: srgb_to_linear(c),
        roughness,
        metallic,
        wear,
        opacity: 1.0,
        finish: Finish::Paint,
        layers: Default::default(),
        emissive: 0.0,
    };
    let mut list = vec![
        m("M_Paint", p.paint, 0.42, 0.0, 0.3),
        m("M_Track_Steel", p.undercarriage, 0.75, 0.35, 0.75),
        m("M_Glass", [0.1, 0.13, 0.15], 0.03, 0.0, 0.0),
        m("M_Steel_Worn", [0.42, 0.4, 0.38], 0.5, 0.85, 0.4),
        m("M_Chrome", [0.85, 0.85, 0.86], 0.12, 1.0, 0.0),
        m("M_Rubber_Black", [0.035, 0.035, 0.035], 0.75, 0.0, 0.3),
        m("M_Paint_Black", [0.045, 0.045, 0.05], 0.5, 0.0, 0.5),
        m("M_Hose", [0.03, 0.03, 0.03], 0.55, 0.0, 0.1),
        m("M_Lens", [0.95, 0.95, 0.9], 0.05, 0.0, 0.0),
        m("M_Mirror", [0.9, 0.9, 0.92], 0.03, 1.0, 0.0),
        m("M_Cylinder_Paint", p.cylinder_paint, 0.38, 0.0, 0.25),
        m("M_Bucket_Paint", p.bucket_paint, 0.6, 0.1, 0.85),
        m("M_Seat", [0.075, 0.075, 0.08], 0.5, 0.0, 0.2),
        m("M_Interior_Plastic", [0.1, 0.1, 0.105], 0.6, 0.0, 0.2),
        m("M_Floor_Mat", [0.06, 0.06, 0.06], 0.85, 0.0, 0.6),
        m("M_Screen", [0.03, 0.03, 0.035], 0.1, 0.0, 0.0),
        m("M_Tread_Plate", [0.42, 0.42, 0.43], 0.45, 0.8, 0.6),
    ];
    list[SCREEN].emissive = 1.0;
    list[GLASS].opacity = 0.32;
    for (i, f) in [
        (TRACK, Finish::BareSteel),
        (STEEL, Finish::BareSteel),
        (GLASS, Finish::Glass),
        (CHROME, Finish::Chrome),
        (DARK, Finish::Rubber),
        (HOSE, Finish::Rubber),
        (LENS, Finish::Glass),
        (MIRROR, Finish::Chrome),
        (SEAT, Finish::Leather),
        (TRIM, Finish::Plastic),
        (FLOOR, Finish::FloorMat),
        (SCREEN, Finish::Screen),
        (TREAD, Finish::TreadPlate),
    ] {
        list[i].finish = f;
    }
    list
}

/// Dimensions derived from the parameters, shared by the sub-builders.
pub(crate) struct Layout {
    /// Size scale relative to the 20 t class (structural parts scale with it;
    /// rails, steps and mirrors stay human-sized).
    pub s: f64,
    pub swing_z: f64,
    pub hw: f64,
    pub deck_h: f64,
    pub house_h: f64,
    pub cab_x0: f64,
    pub cab_y0: f64,
    pub cab_z0: f64,
    pub tank_w: f64,
    pub x_cw: f64,
    /// Front face of the engine compartment: behind the cab, and clear of
    /// the boom foot's rounded back end (radius ~0.38 s) at full raise.
    pub x_eng: f64,
    pub foot: [f64; 3],
    pub boom_w: f64,
    pub lift_offset: f64,
}

impl Layout {
    fn new(p: &Params) -> Self {
        let s = p.track_length / 4.45;
        let hw = p.upper_width / 2.0;
        let deck_h = 0.3 * s;
        let cab_x0 = p.upper_front - p.cab_length;
        let cab_y0 = hw - p.cab_width;
        // Big machines raise the cab on a riser so the operator sees over the boom.
        let riser = ((s - 1.0) * 0.9).clamp(0.0, 1.0);
        let tank_w = (p.upper_width - p.cab_width) / 2.0 - 0.15 * s;
        let gap_y0 = -hw + tank_w;
        let gap_w = cab_y0 - gap_y0;
        let boom_w = (gap_w * 0.48).clamp(0.3, 1.2);
        let foot = [
            p.upper_front - 1.2 * s,
            gap_y0 + gap_w / 2.0,
            deck_h + 0.62 * s,
        ];
        let x_eng = (cab_x0 - 0.05 * s).min(foot[0] - 0.38 * s - 0.12 * s);
        Self {
            s,
            swing_z: p.track_height + 0.2 * s,
            hw,
            deck_h,
            house_h: 0.95 * s,
            cab_x0,
            cab_y0,
            cab_z0: deck_h + riser,
            tank_w,
            x_cw: -p.tail_radius + 0.8 * s,
            x_eng,
            foot,
            boom_w,
            lift_offset: boom_w / 2.0 + 0.12 * s,
        }
    }
}

/// Build the excavator scene.
pub fn build<K: Kernel>(k: &mut K, p: &Params) -> BuildResult<Scene> {
    p.validate()?;
    let l = Layout::new(p);
    let mut ctx = Ctx::new(
        k,
        TessellationParams {
            linear_deflection: 0.003 * l.s,
            angular_deflection: 0.3,
        },
    );
    undercarriage::build(&mut ctx, p, &l)?;
    let swing = upper::build(&mut ctx, p, &l)?;
    front::build(&mut ctx, p, &l, swing)?;
    // Real-life contacts the no-clipping rule allows: the chain's links
    // interlock and roll on the wheels; the sprocket bolts to the final
    // drive hub; the upper turns on the swing bearing.
    {
        use vs_scene::rules::ContactKind::{Meshes, Pin};
        for w in ["shoe", "roller", "carrier_roller", "idler", "sprocket"] {
            ctx.contact("shoe", w, Meshes);
        }
        let r_p = p.track_height / 2.0 - 0.105 * l.s;
        ctx.contact(
            "sprocket",
            "undercarriage",
            Pin {
                point: [0.0; 3],
                radius: (r_p * 0.62) as f32,
            },
        );
        ctx.contact(
            "swing",
            "undercarriage",
            Pin {
                point: [0.0; 3],
                radius: (0.8 * l.s) as f32,
            },
        );
    }
    let mut scene = ctx.finish(materials(p))?;
    scene.condition = p.condition;
    // Joint travel stops before parts meet, as on the real machine.
    vs_scene::rules::fit_joint_limits(&mut scene, &Default::default());
    Ok(scene)
}

#[cfg(test)]
mod tests;
