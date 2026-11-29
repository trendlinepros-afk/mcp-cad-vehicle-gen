//! Map a researched spec onto excavator generator parameters. Anything the
//! spec lacks comes from typical proportions for the operating weight.

use std::f64::consts::PI;

use vs_knowledge::classes::excavator_typical;
use vs_parts::excavator::{Params, FIELDS};

use crate::MachineSpec;

/// What happened to each parameter.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Applied {
    pub param: String,
    pub value: f64,
    /// "spec", "derived" or "typical".
    pub from: String,
    pub detail: String,
}

fn clamp_to_field(key: &str, v: f64) -> f64 {
    FIELDS
        .iter()
        .find(|f| f.key == key)
        .map(|f| v.clamp(f.min, f.max))
        .unwrap_or(v)
}

fn set(p: &mut Params, key: &str, v: f64) {
    let v = clamp_to_field(key, v);
    match key {
        "track_length" => p.track_length = v,
        "track_height" => p.track_height = v,
        "shoe_width" => p.shoe_width = v,
        "track_gauge" => p.track_gauge = v,
        "shoe_pitch" => p.shoe_pitch = v,
        "tail_radius" => p.tail_radius = v,
        "upper_width" => p.upper_width = v,
        "cab_height" => p.cab_height = v,
        "boom_length" => p.boom_length = v,
        "stick_length" => p.stick_length = v,
        "bucket_width" => p.bucket_width = v,
        "bucket_radius" => p.bucket_radius = v,
        _ => {}
    }
}

/// Excavator parameters for a spec, starting from `base` (keeps colours and
/// options). Returns the parameters and a line per parameter set.
pub fn excavator_params(spec: &MachineSpec, base: &Params) -> (Params, Vec<Applied>) {
    let mut p = base.clone();
    let mut log = Vec::new();
    let mut put = |p: &mut Params, key: &str, v: f64, from: &str, detail: String| {
        set(p, key, v);
        log.push(Applied {
            param: key.into(),
            value: clamp_to_field(key, v),
            from: from.into(),
            detail,
        });
    };

    // Typical proportions for the weight fill whatever the spec lacks.
    let typical = spec.get("operating_weight").map(excavator_typical);
    let pick = |key: &str, typical_value: Option<f64>| -> Option<(f64, &'static str)> {
        spec.get(key)
            .map(|v| (v, "spec"))
            .or(typical_value.map(|v| (v, "typical")))
    };

    for (param, key, tv) in [
        ("boom_length", "boom_length", typical.map(|t| t.boom_m)),
        ("stick_length", "stick_length", typical.map(|t| t.stick_m)),
        (
            "track_length",
            "track_length",
            typical.map(|t| t.track_length_m),
        ),
        (
            "track_gauge",
            "track_gauge",
            typical.map(|t| t.track_gauge_m),
        ),
        ("shoe_width", "shoe_width", typical.map(|t| t.shoe_width_m)),
        (
            "tail_radius",
            "tail_swing_radius",
            typical.map(|t| t.tail_radius_m),
        ),
        ("track_height", "track_height", None),
        ("upper_width", "upper_width", None),
        ("bucket_width", "bucket_width", None),
    ] {
        if let Some((v, from)) = pick(key, tv) {
            put(&mut p, param, v, from, format!("{key} = {v:.3}"));
        }
    }

    // Bucket tip radius from capacity and width (inverse of the knowledge
    // base's capacity estimate).
    let width = spec.get("bucket_width").unwrap_or(p.bucket_width);
    if let Some(cap) = spec.get("bucket_capacity").or(typical.map(|t| t.bucket_m3)) {
        let r = (cap / (0.5 * width * 0.85)).sqrt();
        put(
            &mut p,
            "bucket_radius",
            r,
            "derived",
            format!("from {cap:.2} m3 over {width:.2} m width"),
        );
    }

    // Shoe pitch from the shoe count and the chain length round the loop.
    if let Some(n) = spec.get("shoes_per_side") {
        let r = p.track_height / 2.0;
        let s = p.track_length / 4.45;
        let r_p = r - 0.105 * s;
        let centres = p.track_length - 2.0 * r;
        let chain = 2.0 * centres + 2.0 * PI * r_p;
        put(
            &mut p,
            "shoe_pitch",
            chain / n,
            "derived",
            format!("{n} shoes round a {chain:.2} m chain"),
        );
    }

    // Cab height: ground-to-cab-top minus what sits under the cab.
    if let Some(h) = spec.get("cab_height") {
        let s = p.track_length / 4.45;
        let riser = ((s - 1.0) * 0.9).clamp(0.0, 1.0);
        let below = p.track_height + 0.2 * s + 0.3 * s + riser;
        put(
            &mut p,
            "cab_height",
            h - below,
            "derived",
            format!("{h:.2} m to cab top, {below:.2} m below the cab"),
        );
    }

    // Keep the generator's own constraints satisfied.
    if p.track_gauge <= p.shoe_width + 0.2 {
        p.track_gauge = p.shoe_width + 0.25;
    }
    if p.cab_width > p.upper_width / 2.0 {
        p.cab_width = p.upper_width / 2.0;
    }
    (p, log)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SpecValue;

    fn v(key: &str, value: f64) -> SpecValue {
        SpecValue {
            key: key.into(),
            value,
            unit: crate::unit_of(key).unwrap().into(),
            source_url: "https://example.com/spec.pdf".into(),
            quote: String::new(),
            confidence: 1.0,
        }
    }

    #[test]
    fn spec_sheet_values_drive_the_model() {
        // The catalog's 20 t machine.
        let spec = MachineSpec {
            class: "excavator".into(),
            values: vec![
                v("operating_weight", 20.1),
                v("boom_length", 5.7),
                v("stick_length", 2.9),
                v("bucket_capacity", 1.04),
                v("bucket_width", 1.22),
                v("track_gauge", 2.38),
                v("track_length", 4.45),
                v("shoe_width", 0.6),
                v("tail_swing_radius", 2.75),
                v("shoes_per_side", 49.0),
            ],
            ..Default::default()
        };
        let (p, log) = excavator_params(&spec, &Params::default());
        assert_eq!(p.boom_length, 5.7);
        assert_eq!(p.shoe_width, 0.6);
        assert!((p.bucket_radius - 1.4).abs() < 0.15, "{}", p.bucket_radius);
        assert!((0.17..0.21).contains(&p.shoe_pitch), "{}", p.shoe_pitch);
        assert!(log.iter().all(|a| a.from != "typical"));
        p.validate().unwrap();
        vs_parts::excavator::build(&mut vs_kernel_preview(), &p).unwrap();
    }

    #[test]
    fn weight_alone_gives_a_buildable_machine() {
        let spec = MachineSpec {
            class: "excavator".into(),
            values: vec![v("operating_weight", 75.0)],
            ..Default::default()
        };
        let (p, log) = excavator_params(&spec, &Params::default());
        assert!((p.boom_length - 7.8).abs() < 0.01);
        assert!(log.iter().any(|a| a.from == "typical"));
        p.validate().unwrap();
    }

    fn vs_kernel_preview() -> vs_kernel::preview::PreviewKernel {
        vs_kernel::preview::PreviewKernel::new()
    }
}
