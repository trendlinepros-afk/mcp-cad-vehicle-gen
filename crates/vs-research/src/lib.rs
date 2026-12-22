//! Spec research: given a make and model, Claude searches the web for the
//! manufacturer's spec sheet (and dealer/rental sheets when needed), and
//! reports each dimension with its source and a verbatim quote. The values
//! then set the generator's parameters before the photo fit.
//!
//! The make and model are used only for research. They're kept in the
//! project's metadata and never written into geometry, materials or exports.

pub mod apply;
pub mod budget;
pub mod claude;
pub mod cost;
pub mod images;
pub mod memory;

use serde::{Deserialize, Serialize};

/// What to look up.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ResearchRequest {
    pub make: String,
    pub model: String,
    /// Year, series or configuration (e.g. "long reach", "2018").
    #[serde(default)]
    pub variant: Option<String>,
    /// Machine class if known (excavator, dozer, ...).
    #[serde(default)]
    pub class: Option<String>,
}

/// One researched value, always in SI-style units given by [`SpecKey::unit`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpecValue {
    pub key: String,
    pub value: f64,
    pub unit: String,
    pub source_url: String,
    /// The sentence or table cell it came from, verbatim.
    pub quote: String,
    /// 0-1: 1 = official spec sheet, lower for dealer pages or derived values.
    pub confidence: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MachineSpec {
    pub make: String,
    pub model: String,
    #[serde(default)]
    pub variant: Option<String>,
    pub class: String,
    pub values: Vec<SpecValue>,
    /// Anything else worth modelling that has no standard key (flange
    /// sizes, radiator dimensions, hose diameters...), free-form.
    #[serde(default)]
    pub extras: Vec<SpecValue>,
    /// Configuration chosen (boom/stick/shoe options) and anything uncertain.
    pub notes: String,
    /// Photos of this exact model found during research, to build from.
    #[serde(default)]
    pub reference_images: Vec<ReferenceImage>,
}

/// A photo of the machine found on the web.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReferenceImage {
    /// Direct link to the image file.
    pub image_url: String,
    /// The page it appears on.
    pub page_url: String,
    /// Viewing angle: "front-left 3/4", "left side", "rear", "top", "bucket close-up"...
    pub view: String,
    #[serde(default)]
    pub caption: String,
}

impl MachineSpec {
    pub fn get(&self, key: &str) -> Option<f64> {
        self.values
            .iter()
            .filter(|v| v.key == key)
            .max_by(|a, b| a.confidence.total_cmp(&b.confidence))
            .map(|v| v.value)
    }
}

/// Keys Claude may report, with units. Lengths in metres.
pub const SPEC_KEYS: &[(&str, &str, &str)] = &[
    // Any equipment.
    ("overall_length", "m", "Overall length"),
    ("overall_width", "m", "Overall width"),
    (
        "overall_height",
        "m",
        "Overall height (transport height for machines with booms)",
    ),
    ("dry_weight", "t", "Dry / shipping weight"),
    ("wet_weight", "t", "Weight with fluids"),
    ("engine_power", "kW", "Net engine power"),
    ("fuel_tank_capacity", "L", "Fuel tank capacity"),
    (
        "wheel_count",
        "count",
        "Number of road wheels (trailer-mounted equipment)",
    ),
    (
        "rated_power_kva",
        "kVA",
        "Generator rated output (prime or standby; say which in notes)",
    ),
    ("rated_power_kwe", "kWe", "Generator electrical output"),
    ("pump_flow", "m3/h", "Pump rated flow"),
    ("pump_head", "m", "Pump rated head"),
    ("suction_size", "mm", "Suction connection size"),
    ("discharge_size", "mm", "Discharge connection size"),
    ("air_delivery", "m3/min", "Compressor free air delivery"),
    ("mast_height", "m", "Mast height, extended (light towers)"),
    // Machines.
    ("operating_weight", "t", "Operating weight"),
    ("engine_power", "kW", "Net engine power"),
    ("boom_length", "m", "Boom length, pin to pin"),
    ("stick_length", "m", "Stick/arm length, pin to pin"),
    ("bucket_capacity", "m3", "Bucket capacity (heaped, SAE/ISO)"),
    ("bucket_width", "m", "Bucket width"),
    (
        "track_length",
        "m",
        "Overall track length (idler to sprocket outer)",
    ),
    (
        "track_contact_length",
        "m",
        "Track length on ground / tumbler centres",
    ),
    ("track_gauge", "m", "Track gauge (centre to centre)"),
    ("shoe_width", "m", "Track shoe width"),
    ("track_height", "m", "Height of track (crawler height)"),
    ("shoes_per_side", "count", "Number of shoes per side"),
    ("bottom_rollers_per_side", "count", "Track rollers per side"),
    (
        "carrier_rollers_per_side",
        "count",
        "Carrier rollers per side",
    ),
    ("tail_swing_radius", "m", "Tail swing radius"),
    ("upper_width", "m", "Width of upper structure"),
    ("cab_height", "m", "Height to top of cab from ground"),
    ("ground_clearance", "m", "Minimum ground clearance"),
    (
        "counterweight_clearance",
        "m",
        "Counterweight ground clearance",
    ),
    ("max_dig_depth", "m", "Maximum digging depth"),
    ("max_reach", "m", "Maximum reach at ground level"),
    ("system_pressure", "MPa", "Main relief / system pressure"),
    ("hydraulic_flow", "L/min", "Total hydraulic pump flow"),
    ("boom_cylinder_bore", "mm", "Boom cylinder bore"),
    ("stick_cylinder_bore", "mm", "Stick cylinder bore"),
    ("bucket_cylinder_bore", "mm", "Bucket cylinder bore"),
];

pub fn unit_of(key: &str) -> Option<&'static str> {
    SPEC_KEYS.iter().find(|k| k.0 == key).map(|k| k.1)
}
