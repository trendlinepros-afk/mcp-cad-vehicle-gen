//! Tracked hydraulic excavator, v0.
//!
//! Defaults are a 20 t class machine. All lengths are metres, angles radians.
//! The machine is a tree: undercarriage (root) → upper (swing) → boom →
//! stick → bucket, each hinge sitting exactly on its pin. Hydraulic cylinders
//! need closed-loop kinematics and arrive with the parametric engine.

use std::f64::consts::PI;

use serde::{Deserialize, Serialize};
use vs_kernel::{Kernel, TessellationParams};
use vs_scene::{Joint, Material, Node, Scene};

use crate::builder::{
    arc, block, pin_y, post_z, rod_x, side_prism, soften, srgb_to_linear, thick_path, top_prism,
    BuildError, BuildResult, NodeBuilder,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Params {
    /// Overall track length, idler to sprocket.
    pub track_length: f64,
    pub track_height: f64,
    pub shoe_width: f64,
    /// Track centre-to-centre distance.
    pub track_gauge: f64,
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
    /// sRGB colours (0-1).
    pub paint: [f32; 3],
    pub undercarriage: [f32; 3],
}

impl Default for Params {
    fn default() -> Self {
        Self {
            track_length: 4.45,
            track_height: 0.92,
            shoe_width: 0.79,
            track_gauge: 2.38,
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
            paint: [0.949, 0.635, 0.047],
            undercarriage: [0.08, 0.08, 0.085],
        }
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
        for (name, c) in [("paint", self.paint), ("undercarriage", self.undercarriage)] {
            if c.iter().any(|v| !(0.0..=1.0).contains(v)) {
                return Err(BuildError::Param(format!("{name} must be sRGB 0..1")));
            }
        }
        Ok(())
    }
}

// Material slots.
const PAINT: usize = 0;
const TRACK: usize = 1;
const GLASS: usize = 2;
const STEEL: usize = 3;
const PIN: usize = 4;
const DARK: usize = 5;

fn materials(p: &Params) -> Vec<Material> {
    let m = |name: &str, c: [f32; 3], roughness: f32, metallic: f32| Material {
        name: name.into(),
        base_color: srgb_to_linear(c),
        roughness,
        metallic,
    };
    vec![
        m("M_Paint", p.paint, 0.45, 0.0),
        m("M_Undercarriage", p.undercarriage, 0.8, 0.2),
        m("M_Glass", [0.08, 0.11, 0.13], 0.05, 0.0),
        m("M_Steel_Worn", [0.32, 0.31, 0.3], 0.55, 0.8),
        m("M_Chrome", [0.8, 0.8, 0.8], 0.2, 1.0),
        m("M_Plastic_Black", [0.04, 0.04, 0.04], 0.6, 0.0),
    ]
}

/// Swing-joint height above ground.
fn swing_height(p: &Params) -> f64 {
    p.track_height + 0.18
}

/// Build the excavator scene.
pub fn build<K: Kernel>(k: &mut K, p: &Params) -> BuildResult<Scene> {
    p.validate()?;
    let tess = TessellationParams {
        linear_deflection: 0.004,
        angular_deflection: 0.3,
    };
    let mut nodes = Vec::new();

    // ---- Undercarriage (root) -------------------------------------------
    let mut under = NodeBuilder::new("undercarriage", None, [0.0; 3], Joint::Fixed);
    let r = p.track_height / 2.0;
    let half_len = p.track_length / 2.0;
    for side in [-1.0, 1.0] {
        let y_min = side * p.track_gauge / 2.0 - p.shoe_width / 2.0;
        // Track belt: stadium outline from the side.
        let mut outline = arc([half_len - r, r], r, -PI / 2.0, PI / 2.0, 16);
        outline.extend(arc([-half_len + r, r], r, PI / 2.0, 3.0 * PI / 2.0, 16));
        let shape = side_prism(k, &outline, y_min, p.shoe_width)?;
        under.add(TRACK, soften(k, shape, 0.04));
        // Track frame visible inside the belt loop, on the outer face.
        let frame_w = 0.025;
        let y_face = if side > 0.0 {
            y_min + p.shoe_width
        } else {
            y_min - frame_w
        };
        let fr = r * 0.62;
        let mut inner = arc([half_len - r, r], fr, -PI / 2.0, PI / 2.0, 12);
        inner.extend(arc([-half_len + r, r], fr, PI / 2.0, 3.0 * PI / 2.0, 12));
        under.add(TRACK, side_prism(k, &inner, y_face, frame_w)?);
        // Idler (front) and sprocket (rear) hubs, bottom rollers.
        let hub_w = 0.025;
        let y_hub = if side > 0.0 {
            y_face + frame_w
        } else {
            y_face - hub_w
        };
        for x in [half_len - r, -half_len + r] {
            under.add(DARK, pin_y(k, x, r, y_hub, hub_w, r * 0.45)?);
        }
        let rollers = ((p.track_length - 2.0 * r) / 0.45).floor().max(2.0) as usize;
        for i in 0..rollers {
            let x = -half_len + r + (p.track_length - 2.0 * r) * (i as f64 + 0.5) / rollers as f64;
            under.add(DARK, pin_y(k, x, r * 0.35, y_hub, hub_w, r * 0.17)?);
        }
        // Grousers across the bottom run.
        let pitch = 0.19;
        let count = ((p.track_length - 2.0 * r) / pitch).floor() as usize;
        for i in 0..=count {
            let x = -half_len + r + i as f64 * pitch;
            under.add(
                TRACK,
                block(k, [x - 0.02, y_min, -0.03], [0.04, p.shoe_width, 0.035])?,
            );
        }
    }
    // Car body between the tracks and the swing bearing on top.
    let body_w = p.track_gauge - p.shoe_width;
    let shape = block(
        k,
        [-1.0, -body_w / 2.0, p.track_height * 0.35],
        [2.0, body_w, p.track_height * 0.65],
    )?;
    under.add(TRACK, soften(k, shape, 0.03));
    under.add(
        DARK,
        post_z(
            k,
            0.0,
            0.0,
            p.track_height,
            swing_height(p) - p.track_height,
            1.0,
        )?,
    );
    nodes.push(under.finish(k, &tess)?);

    // ---- Upper structure (swing) ------------------------------------------
    let mut upper = NodeBuilder::new(
        "swing",
        Some(0),
        [0.0, 0.0, swing_height(p)],
        Joint::Revolute {
            axis: [0.0, 0.0, 1.0],
            min: -PI as f32,
            max: PI as f32,
            default: 0.0,
        },
    );
    let hw = p.upper_width / 2.0;
    let deck_h = 0.28;
    // Deck plate.
    let shape = block(
        k,
        [-p.tail_radius + 0.6, -hw, 0.0],
        [p.tail_radius - 0.6 + p.upper_front, p.upper_width, deck_h],
    )?;
    upper.add(PAINT, soften(k, shape, 0.02));
    // Counterweight: rounded rear seen from above.
    let cw_depth = 0.75;
    let x_cw = -p.tail_radius + cw_depth;
    let half_angle = (hw / p.tail_radius).min(1.0).asin();
    let mut cw = vec![[x_cw, -hw]];
    cw.extend(
        arc(
            [0.0, 0.0],
            p.tail_radius,
            PI + half_angle,
            PI - half_angle,
            20,
        )
        .into_iter()
        .rev(),
    );
    cw.push([x_cw, hw]);
    // Arc above runs from -hw to +hw on the rear; keep CCW orientation via extrude.
    let shape = top_prism(k, &cw, 0.0, 1.15)?;
    upper.add(PAINT, soften(k, shape, 0.06));
    // Engine hood.
    let hood_len = 1.75;
    let shape = block(
        k,
        [x_cw - 0.01, -hw, deck_h],
        [hood_len, p.upper_width, 0.85],
    )?;
    upper.add(PAINT, soften(k, shape, 0.05));
    upper.add(
        PIN,
        post_z(k, x_cw + 0.5, -hw * 0.45, deck_h + 0.85, 0.4, 0.06)?,
    );
    // Cab on the left front, with a raked windscreen.
    let cab_x0 = p.upper_front - p.cab_length;
    let cab_y0 = hw - p.cab_width;
    let (cl, ch) = (p.cab_length, p.cab_height);
    let cab_side = [
        [cab_x0, deck_h],
        [cab_x0 + cl, deck_h],
        [cab_x0 + cl, deck_h + ch * 0.42],
        [cab_x0 + cl * 0.88, deck_h + ch],
        [cab_x0 + 0.05, deck_h + ch],
        [cab_x0, deck_h + ch * 0.95],
    ];
    let shape = side_prism(k, &cab_side, cab_y0, p.cab_width)?;
    upper.add(PAINT, soften(k, shape, 0.04));
    // Side windows, proud of the cab sides by 5 mm.
    let win = [
        [cab_x0 + 0.12, deck_h + ch * 0.45],
        [cab_x0 + cl - 0.08, deck_h + ch * 0.45],
        [cab_x0 + cl * 0.86, deck_h + ch - 0.08],
        [cab_x0 + 0.12, deck_h + ch - 0.08],
    ];
    upper.add(GLASS, side_prism(k, &win, hw, 0.005)?);
    upper.add(GLASS, side_prism(k, &win, cab_y0 - 0.005, 0.005)?);
    // Windscreen: a thin slab on the raked front face.
    let (fx0, fz0) = (cab_x0 + cl, deck_h + ch * 0.45);
    let (fx1, fz1) = (cab_x0 + cl * 0.885, deck_h + ch - 0.06);
    let (dx, dz) = (fx1 - fx0, fz1 - fz0);
    let len = (dx * dx + dz * dz).sqrt();
    let (nx, nz) = (dz / len * 0.006, -dx / len * 0.006);
    let screen = [
        [fx0, fz0],
        [fx0 + nx, fz0 + nz],
        [fx1 + nx, fz1 + nz],
        [fx1, fz1],
    ];
    upper.add(
        GLASS,
        side_prism(k, &screen, cab_y0 + 0.06, p.cab_width - 0.12)?,
    );
    // Tank / toolbox on the right front.
    let tank_w = (p.upper_width - p.cab_width) / 2.0 - 0.2;
    let shape = block(
        k,
        [cab_x0 + 0.1, -hw, deck_h],
        [p.upper_front - cab_x0 - 0.1, tank_w, 0.95],
    )?;
    upper.add(PAINT, soften(k, shape, 0.04));
    // Boom foot bracket between cab and tank.
    let gap_y0 = -hw + tank_w;
    let gap_w = cab_y0 - gap_y0;
    let foot = [p.upper_front - 1.25, gap_y0 + gap_w / 2.0, deck_h + 0.62];
    let bracket = [
        [foot[0] - 0.6, deck_h],
        [foot[0] + 0.9, deck_h],
        [foot[0] + 0.25, foot[2] + 0.2],
        [foot[0] - 0.25, foot[2] + 0.2],
    ];
    upper.add(PAINT, side_prism(k, &bracket, gap_y0 + 0.05, gap_w - 0.1)?);
    upper.add(
        PIN,
        pin_y(k, foot[0], foot[2], gap_y0 + 0.02, gap_w - 0.04, 0.07)?,
    );
    nodes.push(upper.finish(k, &tess)?);

    // ---- Boom -------------------------------------------------------------
    // The boom and its two lift cylinders share the gap between tank and cab.
    let boom_w = (gap_w * 0.5).clamp(0.3, 0.7);
    let lift_offset = boom_w / 2.0 + 0.11;
    let mut boom = NodeBuilder::new(
        "boom",
        Some(1),
        foot,
        Joint::Revolute {
            axis: [0.0, 1.0, 0.0],
            min: -1.05,
            max: 0.45,
            default: -0.55,
        },
    );
    let bl = p.boom_length;
    let path = [[0.0, 0.0], [bl * 0.48, bl * 0.16], [bl, 0.0]];
    let shape = side_prism(
        k,
        &thick_path(&path, [0.36, 0.22], 10),
        -boom_w / 2.0,
        boom_w,
    )?;
    boom.add(PAINT, soften(k, shape, 0.03));
    boom.add(
        PIN,
        pin_y(k, bl, 0.0, -boom_w / 2.0 - 0.06, boom_w + 0.12, 0.06)?,
    );
    nodes.push(boom.finish(k, &tess)?);

    // ---- Stick --------------------------------------------------------------
    let stick_w = boom_w * 0.8;
    let mut stick = NodeBuilder::new(
        "stick",
        Some(2),
        [bl, 0.0, 0.0],
        Joint::Revolute {
            axis: [0.0, 1.0, 0.0],
            min: 0.55,
            max: 2.65,
            default: 1.75,
        },
    );
    let sl = p.stick_length;
    let path = [[-0.6, -0.28], [0.0, 0.0], [sl, 0.0]];
    let shape = side_prism(
        k,
        &thick_path(&path, [0.2, 0.15], 10),
        -stick_w / 2.0,
        stick_w,
    )?;
    stick.add(PAINT, soften(k, shape, 0.025));
    stick.add(
        PIN,
        pin_y(k, sl, 0.0, -stick_w / 2.0 - 0.05, stick_w + 0.1, 0.05)?,
    );
    nodes.push(stick.finish(k, &tess)?);

    // ---- Bucket ---------------------------------------------------------------
    let mut bucket = NodeBuilder::new(
        "bucket",
        Some(3),
        [sl, 0.0, 0.0],
        Joint::Revolute {
            axis: [0.0, 1.0, 0.0],
            min: -0.6,
            max: 2.3,
            default: 0.75,
        },
    );
    let br = p.bucket_radius;
    let bw = p.bucket_width;
    // Wrap plate curve, from the pin bosses round to the cutting edge.
    let wrap: Vec<[f64; 2]> = [
        [0.05, 0.12],
        [0.32, 0.36],
        [0.66, 0.44],
        [0.95, 0.36],
        [1.08, 0.12],
        [1.0, -0.08],
    ]
    .iter()
    .map(|&[u, v]| [u * br, v * br])
    .collect();
    bucket.add(
        STEEL,
        side_prism(k, &thick_path(&wrap, [0.03, 0.03], 4), -bw / 2.0, bw)?,
    );
    // Side plates: the region between the wrap and the mouth chord.
    for y in [-bw / 2.0 - 0.025, bw / 2.0] {
        bucket.add(STEEL, side_prism(k, &wrap, y, 0.025)?);
    }
    // Pin bosses and teeth.
    bucket.add(PIN, pin_y(k, 0.0, 0.0, -bw * 0.3, bw * 0.6, 0.11)?);
    let edge = wrap[wrap.len() - 1];
    let prev = wrap[wrap.len() - 2];
    let (tx, tz) = (edge[0] - prev[0], edge[1] - prev[1]);
    let tl = (tx * tx + tz * tz).sqrt();
    let (tx, tz) = (tx / tl, tz / tl);
    let teeth = (bw / 0.25).round().max(3.0) as usize;
    for i in 0..teeth {
        let y = -bw / 2.0 + bw * (i as f64 + 0.5) / teeth as f64;
        let tooth_len = 0.16;
        let (nx, nz) = (-tz * 0.035, tx * 0.035);
        let tooth = [
            [edge[0] - nx, edge[1] - nz],
            [edge[0] + tx * tooth_len, edge[1] + tz * tooth_len],
            [edge[0] + nx, edge[1] + nz],
        ];
        bucket.add(DARK, side_prism(k, &tooth, y - 0.04, 0.08)?);
    }
    nodes.push(bucket.finish(k, &tess)?);

    // ---- Hydraulic cylinders ------------------------------------------------
    // Each cylinder is a barrel on one body and a rod on the other, both aimed
    // at the opposite pin, so they stay attached through the whole stroke.
    let cylinders = [
        Cylinder {
            name: "boom_cylinder_r",
            a: (1, [foot[0] + 0.75, foot[1] - lift_offset, deck_h + 0.2]),
            b: (2, [bl * 0.36, -lift_offset, -0.05 + bl * 0.07]),
            joint: 2,
            radius: 0.085,
        },
        Cylinder {
            name: "boom_cylinder_l",
            a: (1, [foot[0] + 0.75, foot[1] + lift_offset, deck_h + 0.2]),
            b: (2, [bl * 0.36, lift_offset, -0.05 + bl * 0.07]),
            joint: 2,
            radius: 0.085,
        },
        Cylinder {
            name: "stick_cylinder",
            a: (2, [bl * 0.36, 0.0, bl * 0.16 * 0.36 / 0.48 + 0.42]),
            b: (3, [-0.6, 0.0, -0.28]),
            joint: 3,
            radius: 0.08,
        },
        Cylinder {
            name: "bucket_cylinder",
            a: (3, [0.3, 0.0, 0.3]),
            b: (4, [0.12 * br, 0.0, 0.4 * br]),
            joint: 4,
            radius: 0.07,
        },
    ];
    for c in &cylinders {
        add_cylinder(k, &mut nodes, c, &tess)?;
    }

    let scene = Scene {
        nodes,
        materials: materials(p),
    };
    scene.validate().map_err(BuildError::Param)?;
    Ok(scene)
}

struct Cylinder {
    name: &'static str,
    /// (node, pin in that node's frame) for the barrel end and the rod end.
    a: (usize, [f64; 3]),
    b: (usize, [f64; 3]),
    /// The revolute joint that changes this cylinder's length.
    joint: usize,
    radius: f64,
}

/// Distance between the two pins over the driving joint's range.
fn stroke_range(nodes: &[Node], c: &Cylinder) -> (f64, f64) {
    let scene = Scene {
        nodes: nodes.to_vec(),
        materials: Vec::new(),
    };
    let (min, max) = match nodes[c.joint].joint {
        Joint::Revolute { min, max, .. } => (min, max),
        _ => (0.0, 0.0),
    };
    let mut pose = scene.default_pose();
    let mut lo = f64::MAX;
    let mut hi = 0.0f64;
    for i in 0..=24 {
        pose[c.joint] = min + (max - min) * i as f32 / 24.0;
        let w = scene.world_transforms(&pose);
        let pa = w[c.a.0].transform_point3(c.a.1.map(|v| v as f32).into());
        let pb = w[c.b.0].transform_point3(c.b.1.map(|v| v as f32).into());
        let d = pa.distance(pb) as f64;
        lo = lo.min(d);
        hi = hi.max(d);
    }
    (lo, hi)
}

fn add_cylinder<K: Kernel>(
    k: &mut K,
    nodes: &mut Vec<Node>,
    c: &Cylinder,
    tess: &TessellationParams,
) -> BuildResult<()> {
    let (d_min, d_max) = stroke_range(nodes, c);
    // Barrel and rod each cover just over half the longest stroke, but never
    // more than the shortest pin distance (or they'd poke through the pins).
    let len = (d_max * 0.52).min(d_min * 0.97).max(0.1);
    let to_f32 = |v: [f64; 3]| v.map(|x| x as f32);
    let mut barrel = NodeBuilder::new(
        &format!("{}_barrel", c.name),
        Some(c.a.0),
        c.a.1,
        Joint::AimY {
            target: c.b.0,
            point: to_f32(c.b.1),
        },
    );
    barrel.add(PAINT, rod_x(k, 0.0, 0.0, len, c.radius)?);
    barrel.add(
        PIN,
        pin_y(
            k,
            0.0,
            0.0,
            -c.radius * 1.2,
            c.radius * 2.4,
            c.radius * 0.45,
        )?,
    );
    let mut rod = NodeBuilder::new(
        &format!("{}_rod", c.name),
        Some(c.b.0),
        c.b.1,
        Joint::AimY {
            target: c.a.0,
            point: to_f32(c.a.1),
        },
    );
    rod.add(PIN, rod_x(k, 0.0, 0.0, len, c.radius * 0.55)?);
    rod.add(
        PIN,
        pin_y(
            k,
            0.0,
            0.0,
            -c.radius * 1.2,
            c.radius * 2.4,
            c.radius * 0.45,
        )?,
    );
    let barrel = barrel.finish(k, tess)?;
    let rod = rod.finish(k, tess)?;
    nodes.push(barrel);
    nodes.push(rod);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use vs_kernel::preview::PreviewKernel;

    fn default_scene() -> Scene {
        build(&mut PreviewKernel::new(), &Params::default()).unwrap()
    }

    #[test]
    fn builds_a_valid_jointed_tree() {
        let s = default_scene();
        s.validate().unwrap();
        let names: Vec<_> = s.joints().into_iter().map(|j| j.name).collect();
        assert_eq!(names, ["swing", "boom", "stick", "bucket"]);
        assert_eq!(
            s.nodes.iter().filter(|n| n.name.ends_with("_rod")).count(),
            4
        );
        let tris = s.triangle_count();
        assert!((3_000..100_000).contains(&tris), "{tris} triangles");
    }

    #[test]
    fn proportions_match_parameters() {
        let p = Params::default();
        let s = default_scene();
        // Undercarriage alone: track length and overall width.
        let under = &s.nodes[0];
        let (mut min, mut max) = ([f32::MAX; 3], [f32::MIN; 3]);
        for surf in &under.surfaces {
            for v in &surf.mesh.positions {
                for i in 0..3 {
                    min[i] = min[i].min(v[i]);
                    max[i] = max[i].max(v[i]);
                }
            }
        }
        assert!(((max[0] - min[0]) as f64 - p.track_length).abs() < 0.01);
        let width = (max[1] - min[1]) as f64;
        assert!(
            width >= p.track_gauge + p.shoe_width - 0.01
                && width < p.track_gauge + p.shoe_width + 0.12
        );
    }

    #[test]
    fn pivots_sit_on_pins() {
        // The stick joint is at the boom tip, boom_length from the foot pin,
        // whatever the boom angle.
        let p = Params::default();
        let s = default_scene();
        for boom in [-1.0f32, -0.3, 0.4] {
            let mut pose = s.default_pose();
            pose[2] = boom;
            let w = s.world_transforms(&pose);
            let foot = w[2].w_axis.truncate();
            let tip = w[3].w_axis.truncate();
            assert!(((tip - foot).length() as f64 - p.boom_length).abs() < 1e-4);
        }
    }

    #[test]
    fn cylinders_stay_on_both_pins_through_full_travel() {
        let s = default_scene();
        let index = |name: &str| s.nodes.iter().position(|n| n.name == name).unwrap();
        for joint in s.joints() {
            for t in [0.0f32, 0.5, 1.0] {
                let mut pose = s.default_pose();
                pose[joint.node] = joint.min + (joint.max - joint.min) * t;
                let w = s.world_transforms(&pose);
                for cyl in [
                    "boom_cylinder_r",
                    "boom_cylinder_l",
                    "stick_cylinder",
                    "bucket_cylinder",
                ] {
                    let b = index(&format!("{cyl}_barrel"));
                    let r = index(&format!("{cyl}_rod"));
                    let (pb, pr) = (w[b].w_axis.truncate(), w[r].w_axis.truncate());
                    // Barrel and rod lie on one line, pointing at each other.
                    let along = (pr - pb).normalize();
                    assert!(
                        (w[b].transform_vector3(glam::Vec3::X) - along).length() < 1e-3,
                        "{cyl}"
                    );
                    assert!(
                        (w[r].transform_vector3(glam::Vec3::X) + along).length() < 1e-3,
                        "{cyl}"
                    );
                }
            }
        }
    }

    #[test]
    fn longer_boom_reaches_further() {
        let mut p = Params::default();
        let pose_reach = |s: &Scene| {
            let mut pose = s.default_pose();
            pose[2] = 0.0;
            pose[3] = 0.0;
            pose[4] = 0.0;
            s.bounds(&pose).unwrap().1.x
        };
        let base = pose_reach(&build(&mut PreviewKernel::new(), &p).unwrap());
        p.boom_length *= 1.1;
        let longer = pose_reach(&build(&mut PreviewKernel::new(), &p).unwrap());
        assert!((longer - base - 0.57).abs() < 0.01, "{base} -> {longer}");
    }

    #[test]
    fn rejects_out_of_range_parameters() {
        let p = Params {
            boom_length: 40.0,
            ..Params::default()
        };
        let e = build(&mut PreviewKernel::new(), &p).unwrap_err();
        assert!(e.to_string().contains("boom_length"));
        let p = Params {
            shoe_width: 1.1,
            track_gauge: 1.2,
            ..Params::default()
        };
        assert!(build(&mut PreviewKernel::new(), &p).is_err());
    }

    #[test]
    fn every_field_has_a_getter_and_valid_default() {
        let p = Params::default();
        for f in FIELDS {
            let v = p.get(f.key).unwrap();
            assert!((f.min..=f.max).contains(&v), "{}", f.key);
        }
        assert_eq!(FIELDS.len(), 14);
    }

    #[test]
    fn params_deserialize_with_defaults() {
        let p: Params = serde_json::from_str(r#"{ "boom_length": 6.0 }"#).unwrap();
        assert_eq!(p.boom_length, 6.0);
        assert_eq!(p.stick_length, Params::default().stick_length);
    }
}
