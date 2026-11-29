use super::*;

#[test]
fn projection_maps_near_and_far_to_0_and_1() {
    let p = perspective_rh(1.0, 1.5, 0.5, 100.0);
    let near = p * glam::Vec4::new(0.0, 0.0, -0.5, 1.0);
    let far = p * glam::Vec4::new(0.0, 0.0, -100.0, 1.0);
    assert!((near.z / near.w).abs() < 1e-5);
    assert!((far.z / far.w - 1.0).abs() < 1e-5);
}

#[test]
fn look_at_puts_target_on_the_view_axis() {
    let eye = Vec3::new(5.0, 3.0, 2.0);
    let v = look_at_rh(eye, Vec3::ZERO, Vec3::Z);
    let t = v.transform_point3(Vec3::ZERO);
    assert!(t.x.abs() < 1e-5 && t.y.abs() < 1e-5);
    assert!((t.z + eye.length()).abs() < 1e-5);
}

#[test]
fn framing_keeps_bounds_in_view() {
    let mut c = Camera::default();
    let b = (Vec3::new(-2.0, -1.0, 0.0), Vec3::new(6.0, 1.0, 3.0));
    c.frame(b, 16.0 / 9.0);
    let vp = c.view_proj(16.0 / 9.0);
    for x in [b.0.x, b.1.x] {
        for y in [b.0.y, b.1.y] {
            for z in [b.0.z, b.1.z] {
                let p = vp * Vec3::new(x, y, z).extend(1.0);
                let ndc = p.truncate() / p.w;
                assert!(ndc.x.abs() <= 1.0 && ndc.y.abs() <= 1.0, "{ndc:?}");
            }
        }
    }
}
