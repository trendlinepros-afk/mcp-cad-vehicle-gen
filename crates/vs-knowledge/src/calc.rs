//! Engineering calculators. SI-ish units as named in each argument.

use std::f64::consts::PI;

use serde::Serialize;

/// Push (extend) and pull (retract) force of a hydraulic cylinder.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct CylinderForce {
    pub push_kn: f64,
    pub pull_kn: f64,
}

fn area_m2(diameter_mm: f64) -> f64 {
    PI * (diameter_mm / 1000.0).powi(2) / 4.0
}

/// F = p·A on the piston (push) and on the annulus around the rod (pull).
pub fn cylinder_force(bore_mm: f64, rod_mm: f64, pressure_mpa: f64) -> CylinderForce {
    let p = pressure_mpa * 1e6;
    CylinderForce {
        push_kn: p * area_m2(bore_mm) / 1000.0,
        pull_kn: p * (area_m2(bore_mm) - area_m2(rod_mm)) / 1000.0,
    }
}

/// Bore needed to push `force_kn` at `pressure_mpa`.
pub fn bore_for_force(force_kn: f64, pressure_mpa: f64) -> f64 {
    let a = force_kn * 1000.0 / (pressure_mpa * 1e6);
    (4.0 * a / PI).sqrt() * 1000.0
}

/// Extend and retract speeds (m/s) for a pump flow (L/min) into one cylinder.
pub fn cylinder_speed(flow_lpm: f64, bore_mm: f64, rod_mm: f64) -> (f64, f64) {
    let q = flow_lpm / 1000.0 / 60.0;
    (
        q / area_m2(bore_mm),
        q / (area_m2(bore_mm) - area_m2(rod_mm)),
    )
}

/// Hydraulic power (kW) = pressure (MPa) x flow (L/min) / 60.
pub fn hydraulic_power_kw(pressure_mpa: f64, flow_lpm: f64) -> f64 {
    pressure_mpa * flow_lpm / 60.0
}

/// Engine torque (N·m) from power (kW) and speed (rpm): T = 9549 P / n.
pub fn engine_torque_nm(power_kw: f64, rpm: f64) -> f64 {
    9549.3 * power_kw / rpm
}

/// Mean track ground pressure (kPa): weight over two track contact patches.
/// Contact length is roughly the idler-to-sprocket centre distance.
pub fn track_ground_pressure_kpa(
    operating_weight_t: f64,
    shoe_width_m: f64,
    contact_length_m: f64,
) -> f64 {
    operating_weight_t * 9.81 / (2.0 * shoe_width_m * contact_length_m)
}

/// Travel speed (km/h) from sprocket speed and pitch radius.
pub fn travel_speed_kmh(sprocket_rpm: f64, pitch_radius_m: f64) -> f64 {
    sprocket_rpm * 2.0 * PI * pitch_radius_m * 60.0 / 1000.0
}

/// Sprocket speed (rpm) needed for a travel speed.
pub fn sprocket_rpm_for(speed_kmh: f64, pitch_radius_m: f64) -> f64 {
    speed_kmh * 1000.0 / 60.0 / (2.0 * PI * pitch_radius_m)
}

/// Length of a closed track chain (m) round two wheels of pitch radius `r`
/// whose centres are `centre_distance` apart: 2d + 2πr.
pub fn track_chain_length(centre_distance_m: f64, pitch_radius_m: f64) -> f64 {
    2.0 * centre_distance_m + 2.0 * PI * pitch_radius_m
}

/// Moment (kN·m) a cylinder force produces about a pin, given the
/// perpendicular distance from the pin to the cylinder's line of action.
pub fn moment_knm(force_kn: f64, lever_arm_m: f64) -> f64 {
    force_kn * lever_arm_m
}

/// Rough struck bucket capacity (m³) of an excavator bucket from its inside
/// width and tip radius: the swept profile area (≈ 0.5 x r²) times width.
/// A sanity check, not a rating method.
pub fn bucket_capacity_estimate_m3(inside_width_m: f64, tip_radius_m: f64) -> f64 {
    0.5 * tip_radius_m.powi(2) * inside_width_m * 0.85
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_catalog_spec_sheet() {
        // 20 t excavator: 2 x 120 mm boom cylinders at 35 MPa, 396 kN each.
        let f = cylinder_force(120.0, 85.0, 35.0);
        assert!((f.push_kn - 396.0).abs() < 1.0, "{f:?}");
        assert!(f.pull_kn < f.push_kn);
        assert!((bore_for_force(396.0, 35.0) - 120.0).abs() < 0.1);
        // 410 L/min at 35 MPa is ~239 kW of hydraulic power; more than the
        // 110 kW engine, so the pumps can't deliver both at once (they are
        // power-limited), which is how real machines work.
        assert!((hydraulic_power_kw(35.0, 410.0) - 239.2).abs() < 0.5);
    }

    #[test]
    fn other_relations() {
        assert!((engine_torque_nm(110.0, 2000.0) - 525.2).abs() < 0.5);
        let gp = track_ground_pressure_kpa(20.1, 0.6, 3.65);
        assert!((40.0..50.0).contains(&gp), "{gp}");
        let rpm = sprocket_rpm_for(5.5, 0.35);
        assert!((travel_speed_kmh(rpm, 0.35) - 5.5).abs() < 1e-9);
        let (ext, ret) = cylinder_speed(200.0, 120.0, 85.0);
        assert!(ret > ext);
        let cap = bucket_capacity_estimate_m3(1.22, 1.45);
        assert!((0.8..1.3).contains(&cap), "{cap}");
    }
}
