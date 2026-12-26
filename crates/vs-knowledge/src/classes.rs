//! Machine classes: kinematic chains (what hinges on what and what drives
//! it) and typical proportions by operating weight.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum JointType {
    /// Hinge about a pin.
    Revolute,
    /// Slewing ring: unlimited rotation about vertical.
    Slew,
    /// Sliding (telescopic boom sections, cylinder rods).
    Prismatic,
    /// Track or belt travel.
    Track,
    /// Wheel spin / steer.
    Wheel,
}

#[derive(Debug, Clone, Serialize)]
pub struct JointDef {
    pub name: &'static str,
    pub parent: &'static str,
    pub child: &'static str,
    pub kind: JointType,
    /// What moves it ("passive" for joints in closed linkage loops).
    pub driven_by: &'static str,
    /// Typical range, degrees (or metres for prismatic), approximate.
    pub range: (f64, f64),
}

#[derive(Debug, Clone, Serialize)]
pub struct ClassDef {
    pub id: &'static str,
    pub name: &'static str,
    pub joints: Vec<JointDef>,
    /// Assemblies a realistic model must include.
    pub assemblies: &'static [&'static str],
    /// Articles to read first (ids in the article library).
    pub articles: &'static [&'static str],
}

fn j(
    name: &'static str,
    parent: &'static str,
    child: &'static str,
    kind: JointType,
    driven_by: &'static str,
    range: (f64, f64),
) -> JointDef {
    JointDef {
        name,
        parent,
        child,
        kind,
        driven_by,
        range,
    }
}

use JointType::*;

pub fn all() -> Vec<ClassDef> {
    vec![
        ClassDef {
            id: "excavator",
            name: "Crawler excavator",
            joints: vec![
                j(
                    "track_l",
                    "car_body",
                    "track_l",
                    Track,
                    "left travel motor + final drive",
                    (0.0, 0.0),
                ),
                j(
                    "track_r",
                    "car_body",
                    "track_r",
                    Track,
                    "right travel motor + final drive",
                    (0.0, 0.0),
                ),
                j(
                    "swing",
                    "car_body",
                    "upper",
                    Slew,
                    "swing motor + planetary on slewing ring",
                    (-180.0, 180.0),
                ),
                j(
                    "boom",
                    "upper",
                    "boom",
                    Revolute,
                    "2 boom cylinders",
                    (-60.0, 25.0),
                ),
                j(
                    "stick",
                    "boom",
                    "stick",
                    Revolute,
                    "stick (arm) cylinder",
                    (30.0, 155.0),
                ),
                j(
                    "bucket",
                    "stick",
                    "bucket",
                    Revolute,
                    "bucket cylinder via four-bar linkage",
                    (-35.0, 135.0),
                ),
                j(
                    "side_links",
                    "stick",
                    "side_links",
                    Revolute,
                    "passive (four-bar)",
                    (0.0, 0.0),
                ),
                j(
                    "h_link",
                    "bucket",
                    "h_link",
                    Revolute,
                    "passive (four-bar)",
                    (0.0, 0.0),
                ),
            ],
            assemblies: &[
                "car body",
                "track frames",
                "track chains and shoes",
                "idlers",
                "sprockets with final drives",
                "bottom rollers",
                "carrier rollers",
                "track guards",
                "slewing ring",
                "revolving frame",
                "counterweight",
                "engine compartment and hood",
                "cooling package grille",
                "exhaust stack",
                "hydraulic tank",
                "fuel tank",
                "toolbox",
                "steps and handrails",
                "mirrors",
                "work lights",
                "cab (ROPS) with glass and interior",
                "boom with lugs and steel lines",
                "stick",
                "bucket with teeth",
                "side links and H-link",
                "boom, stick and bucket cylinders",
                "hoses across every moving joint",
            ],
            articles: &[
                "machines/crawler-excavator",
                "hydraulics/cylinders",
                "kinematics/linkages",
                "drivetrains/undercarriage-tracks",
            ],
        },
        ClassDef {
            id: "dozer",
            name: "Crawler dozer",
            joints: vec![
                j(
                    "track_l",
                    "main_frame",
                    "track_l",
                    Track,
                    "left final drive",
                    (0.0, 0.0),
                ),
                j(
                    "track_r",
                    "main_frame",
                    "track_r",
                    Track,
                    "right final drive",
                    (0.0, 0.0),
                ),
                j(
                    "blade_lift",
                    "main_frame",
                    "push_arms",
                    Revolute,
                    "2 lift cylinders",
                    (-15.0, 20.0),
                ),
                j(
                    "blade_tilt",
                    "push_arms",
                    "blade",
                    Revolute,
                    "tilt cylinder",
                    (-8.0, 8.0),
                ),
                j(
                    "blade_pitch",
                    "push_arms",
                    "blade",
                    Revolute,
                    "pitch/tilt brace",
                    (-5.0, 5.0),
                ),
                j(
                    "ripper_lift",
                    "main_frame",
                    "ripper",
                    Revolute,
                    "ripper lift cylinders (parallelogram)",
                    (-20.0, 15.0),
                ),
            ],
            assemblies: &[
                "main frame",
                "track roller frames",
                "elevated or oval track",
                "sprockets",
                "push arms/C-frame",
                "blade with cutting edge and end bits",
                "lift and tilt cylinders",
                "ripper",
                "engine hood",
                "radiator guard grille",
                "cab with ROPS",
                "exhaust stack",
                "steps and handrails",
            ],
            articles: &[
                "machines/crawler-dozer",
                "kinematics/linkages",
                "drivetrains/undercarriage-tracks",
            ],
        },
        ClassDef {
            id: "wheel_loader",
            name: "Wheel loader",
            joints: vec![
                j(
                    "articulation",
                    "rear_frame",
                    "front_frame",
                    Revolute,
                    "2 steering cylinders",
                    (-40.0, 40.0),
                ),
                j(
                    "rear_axle_oscillation",
                    "rear_frame",
                    "rear_axle",
                    Revolute,
                    "passive",
                    (-12.0, 12.0),
                ),
                j(
                    "lift_arm",
                    "front_frame",
                    "lift_arms",
                    Revolute,
                    "2 lift cylinders",
                    (-45.0, 45.0),
                ),
                j(
                    "bucket",
                    "lift_arms",
                    "bucket",
                    Revolute,
                    "tilt cylinder via Z-bar or parallel linkage",
                    (-50.0, 45.0),
                ),
                j(
                    "bell_crank",
                    "front_frame",
                    "bell_crank",
                    Revolute,
                    "passive (Z-bar)",
                    (0.0, 0.0),
                ),
                j("wheels", "axles", "wheels", Wheel, "driveline", (0.0, 0.0)),
            ],
            assemblies: &[
                "front and rear frames with articulation hitch",
                "axles with planetary hubs",
                "OTR tyres",
                "lift arms",
                "bell crank/Z-bar",
                "bucket",
                "engine enclosure",
                "counterweight/grille",
                "cab",
                "steps/ladder",
                "fenders",
                "lights",
                "exhaust stack",
            ],
            articles: &[
                "machines/wheel-loader",
                "kinematics/linkages",
                "drivetrains/transmissions-and-axles",
                "drivetrains/tyres-and-wheels",
            ],
        },
        ClassDef {
            id: "motor_grader",
            name: "Motor grader",
            joints: vec![
                j(
                    "articulation",
                    "rear_frame",
                    "front_frame",
                    Revolute,
                    "articulation cylinders",
                    (-25.0, 25.0),
                ),
                j(
                    "drawbar_lift_l",
                    "front_frame",
                    "drawbar",
                    Revolute,
                    "left blade-lift cylinder",
                    (-10.0, 10.0),
                ),
                j(
                    "drawbar_lift_r",
                    "front_frame",
                    "drawbar",
                    Revolute,
                    "right blade-lift cylinder",
                    (-10.0, 10.0),
                ),
                j(
                    "circle",
                    "drawbar",
                    "circle",
                    Slew,
                    "circle drive motor",
                    (-180.0, 180.0),
                ),
                j(
                    "moldboard_side_shift",
                    "circle",
                    "moldboard",
                    Prismatic,
                    "side-shift cylinder",
                    (-0.6, 0.6),
                ),
                j(
                    "moldboard_pitch",
                    "circle",
                    "moldboard",
                    Revolute,
                    "pitch cylinder",
                    (-40.0, 5.0),
                ),
                j(
                    "wheel_lean",
                    "front_axle",
                    "front_wheels",
                    Revolute,
                    "lean cylinder",
                    (-18.0, 18.0),
                ),
                j(
                    "steer",
                    "front_axle",
                    "front_wheels",
                    Revolute,
                    "steering cylinders",
                    (-45.0, 45.0),
                ),
                j(
                    "tandem",
                    "rear_frame",
                    "tandems",
                    Revolute,
                    "passive (oscillating tandems)",
                    (-15.0, 15.0),
                ),
            ],
            assemblies: &[
                "front frame (gooseneck)",
                "drawbar",
                "circle",
                "moldboard with cutting edge",
                "front axle with lean",
                "rear tandem boxes",
                "six wheels",
                "cab",
                "engine enclosure",
                "ripper/scarifier",
                "push plate",
            ],
            articles: &["machines/motor-grader", "kinematics/linkages"],
        },
        ClassDef {
            id: "articulated_hauler",
            name: "Articulated dump truck",
            joints: vec![
                j(
                    "articulation",
                    "front_unit",
                    "rear_unit",
                    Revolute,
                    "steering cylinders",
                    (-45.0, 45.0),
                ),
                j(
                    "oscillation",
                    "front_unit",
                    "rear_unit",
                    Revolute,
                    "passive (turntable)",
                    (-15.0, 15.0),
                ),
                j(
                    "body_tip",
                    "rear_unit",
                    "dump_body",
                    Revolute,
                    "2 hoist cylinders",
                    (0.0, 70.0),
                ),
                j(
                    "bogie",
                    "rear_unit",
                    "bogie",
                    Revolute,
                    "passive (tandem bogie)",
                    (-10.0, 10.0),
                ),
            ],
            assemblies: &[
                "front unit with cab and engine",
                "articulation/oscillation hitch",
                "rear unit with bogie",
                "dump body",
                "hoist cylinders",
                "six OTR tyres",
            ],
            articles: &[
                "machines/articulated-dump-truck",
                "drivetrains/tyres-and-wheels",
            ],
        },
        ClassDef {
            id: "haul_truck",
            name: "Rigid haul truck",
            joints: vec![
                j(
                    "steer",
                    "frame",
                    "front_wheels",
                    Revolute,
                    "steering cylinders",
                    (-40.0, 40.0),
                ),
                j(
                    "body_tip",
                    "frame",
                    "dump_body",
                    Revolute,
                    "2 hoist cylinders",
                    (0.0, 55.0),
                ),
                j(
                    "suspension",
                    "frame",
                    "axles",
                    Prismatic,
                    "passive (gas-oil struts)",
                    (-0.15, 0.15),
                ),
            ],
            assemblies: &[
                "ladder frame",
                "dump body with canopy",
                "deck with cab and stairway",
                "front grille/radiator",
                "struts",
                "dual rear tyres",
                "hoist cylinders",
            ],
            articles: &["machines/rigid-haul-truck", "drivetrains/tyres-and-wheels"],
        },
        ClassDef {
            id: "backhoe_loader",
            name: "Backhoe loader",
            joints: vec![
                j(
                    "loader_arm",
                    "frame",
                    "loader_arms",
                    Revolute,
                    "2 lift cylinders",
                    (-20.0, 50.0),
                ),
                j(
                    "loader_bucket",
                    "loader_arms",
                    "loader_bucket",
                    Revolute,
                    "tilt cylinders",
                    (-45.0, 40.0),
                ),
                j(
                    "swing",
                    "frame",
                    "swing_post",
                    Revolute,
                    "swing cylinders",
                    (-90.0, 90.0),
                ),
                j(
                    "boom",
                    "swing_post",
                    "boom",
                    Revolute,
                    "boom cylinder",
                    (-40.0, 70.0),
                ),
                j(
                    "dipper",
                    "boom",
                    "dipper",
                    Revolute,
                    "dipper cylinder",
                    (30.0, 160.0),
                ),
                j(
                    "bucket",
                    "dipper",
                    "bucket",
                    Revolute,
                    "bucket cylinder via linkage",
                    (-30.0, 150.0),
                ),
                j(
                    "stabilisers",
                    "frame",
                    "stabiliser_legs",
                    Revolute,
                    "stabiliser cylinders",
                    (0.0, 90.0),
                ),
            ],
            assemblies: &[
                "tractor frame",
                "front loader",
                "rear backhoe",
                "stabilisers",
                "cab",
                "large rear and small front tyres",
            ],
            articles: &["machines/backhoe-loader", "kinematics/linkages"],
        },
        ClassDef {
            id: "scraper",
            name: "Wheel tractor-scraper",
            joints: vec![
                j(
                    "hitch_steer",
                    "tractor",
                    "gooseneck",
                    Revolute,
                    "steering cylinders",
                    (-90.0, 90.0),
                ),
                j(
                    "bowl",
                    "gooseneck",
                    "bowl",
                    Revolute,
                    "bowl lift cylinders",
                    (-10.0, 15.0),
                ),
                j(
                    "apron",
                    "bowl",
                    "apron",
                    Revolute,
                    "apron cylinders",
                    (0.0, 70.0),
                ),
                j(
                    "ejector",
                    "bowl",
                    "ejector",
                    Prismatic,
                    "ejector cylinder",
                    (0.0, 2.5),
                ),
            ],
            assemblies: &[
                "two-axle or single-axle tractor",
                "gooseneck and draft arms",
                "bowl with cutting edge",
                "apron",
                "ejector",
                "rear engine (twin-engine)",
                "push block",
            ],
            articles: &["machines/wheel-tractor-scraper"],
        },
    ]
}

pub fn get(id: &str) -> Option<ClassDef> {
    all().into_iter().find(|c| c.id == id)
}

/// Typical crawler-excavator dimensions at an operating weight (t),
/// interpolated log-log between reference classes. Approximate starting
/// points for a spec; photos and spec sheets override them.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct ExcavatorTypical {
    pub operating_weight_t: f64,
    pub boom_m: f64,
    pub stick_m: f64,
    pub bucket_m3: f64,
    pub track_length_m: f64,
    pub track_gauge_m: f64,
    pub shoe_width_m: f64,
    pub tail_radius_m: f64,
    pub engine_kw: f64,
}

const EXCAVATOR_REFS: &[[f64; 9]] = &[
    // weight, boom, stick, bucket, track len, gauge, shoe, tail, kW
    [1.7, 1.8, 0.95, 0.04, 1.55, 0.76, 0.23, 0.65, 11.0],
    [3.5, 2.45, 1.35, 0.11, 2.1, 1.25, 0.3, 0.87, 18.0],
    [5.5, 2.9, 1.6, 0.17, 2.5, 1.55, 0.4, 1.1, 30.0],
    [8.0, 3.7, 1.9, 0.3, 2.9, 1.75, 0.45, 1.25, 45.0],
    [20.0, 5.7, 2.9, 1.0, 4.45, 2.38, 0.6, 2.75, 110.0],
    [36.0, 6.5, 3.2, 1.7, 4.95, 2.6, 0.6, 3.5, 200.0],
    [75.0, 7.8, 3.4, 3.2, 6.0, 3.35, 0.65, 4.2, 360.0],
    [100.0, 8.4, 3.9, 5.2, 6.8, 3.55, 0.75, 4.85, 450.0],
];

pub fn excavator_typical(weight_t: f64) -> ExcavatorTypical {
    let w = weight_t.clamp(
        EXCAVATOR_REFS[0][0],
        EXCAVATOR_REFS[EXCAVATOR_REFS.len() - 1][0],
    );
    let i = EXCAVATOR_REFS
        .windows(2)
        .position(|p| w <= p[1][0])
        .unwrap_or(0);
    let (a, b) = (EXCAVATOR_REFS[i], EXCAVATOR_REFS[i + 1]);
    let t = (w.ln() - a[0].ln()) / (b[0].ln() - a[0].ln());
    let v = |k: usize| (a[k].ln() + (b[k].ln() - a[k].ln()) * t).exp();
    ExcavatorTypical {
        operating_weight_t: w,
        boom_m: v(1),
        stick_m: v(2),
        bucket_m3: v(3),
        track_length_m: v(4),
        track_gauge_m: v(5),
        shoe_width_m: v(6),
        tail_radius_m: v(7),
        engine_kw: v(8),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classes_are_well_formed() {
        let all = all();
        assert!(all.len() >= 8);
        for c in &all {
            assert!(!c.joints.is_empty() && !c.assemblies.is_empty(), "{}", c.id);
            for jd in &c.joints {
                assert!(jd.range.0 <= jd.range.1, "{} {}", c.id, jd.name);
            }
        }
        assert!(get("excavator")
            .unwrap()
            .joints
            .iter()
            .any(|j| j.driven_by.contains("passive")));
    }

    #[test]
    fn excavator_reference_points_and_interpolation() {
        let t = excavator_typical(20.0);
        assert!((t.boom_m - 5.7).abs() < 1e-9 && (t.stick_m - 2.9).abs() < 1e-9);
        let mini = excavator_typical(3.5);
        assert!(mini.operating_weight_t == 3.5 && mini.boom_m < 2.6 && mini.track_length_m < 2.2);
        let mid = excavator_typical(28.0);
        assert!(mid.boom_m > 5.7 && mid.boom_m < 6.5);
        assert!(mid.engine_kw > 110.0 && mid.engine_kw < 200.0);
    }
}
