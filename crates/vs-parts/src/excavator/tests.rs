use super::*;
use glam::Vec3;
use vs_kernel::preview::PreviewKernel;
use vs_scene::Joint;

fn default_scene() -> Scene {
    build(&mut PreviewKernel::new(), &Params::default()).unwrap()
}

fn idx(s: &Scene, name: &str) -> usize {
    s.nodes
        .iter()
        .position(|n| n.name == name)
        .unwrap_or_else(|| panic!("no node {name}"))
}

/// Track shoes run round the loop without passing through the frame, at
/// any travel position.
#[test]
fn shoes_never_pass_through_the_undercarriage() {
    let s = default_scene();
    let under = idx(&s, "undercarriage");
    let drives: Vec<usize> = ["track_l", "track_r"].iter().map(|n| idx(&s, n)).collect();
    for travel in [0.0f32, 0.07, 0.13] {
        let mut pose = s.default_pose();
        for &d in &drives {
            pose[d] = travel;
        }
        for (i, n) in s.nodes.iter().enumerate() {
            if n.name != "shoe" {
                continue;
            }
            let hit = s.interference(&pose, i, under, None, 0.0);
            assert!(
                hit.is_empty(),
                "a shoe passes through the frame at travel {travel}: {:?}",
                &hit[..hit.len().min(3)]
            );
        }
    }
    // The upper (counterweight, deck) clears the tracks at any swing angle.
    let swing = idx(&s, "swing");
    for angle in [0.0f32, 0.8, 1.57, 2.4, std::f32::consts::PI] {
        let mut pose = s.default_pose();
        pose[swing] = angle;
        for (i, n) in s.nodes.iter().enumerate() {
            if n.name == "shoe"
                || n.name == "carrier_roller"
                || n.name == "idler"
                || n.name == "sprocket"
            {
                let hit = s.interference(&pose, i, swing, None, 0.0);
                assert!(
                    hit.is_empty(),
                    "the upper hits a {} at swing {angle}: {:?}",
                    n.name,
                    &hit[..hit.len().min(3)]
                );
            }
        }
    }
    // Carrier rollers spin free of the frame.
    for (i, n) in s.nodes.iter().enumerate() {
        if n.name == "carrier_roller" {
            let hit = s.interference(&s.default_pose(), i, under, None, 0.0);
            assert!(
                hit.is_empty(),
                "a carrier roller is buried in the frame: {:?}",
                &hit[..hit.len().min(3)]
            );
        }
    }
}

/// The cab controls move without touching the console, seat or each other.
#[test]
fn cab_controls_move_freely() {
    let s = default_scene();
    let interior = idx(&s, "cab_interior");
    for name in [
        "joystick_left_side",
        "joystick_right_side",
        "travel_lever_left",
        "travel_lever_right",
        "safety_lever",
    ] {
        let node = idx(&s, name);
        let driver = if name.ends_with("_side") {
            s.nodes[node].parent.unwrap()
        } else {
            node
        };
        for v in [-0.3f32, 0.0, 0.3] {
            let mut pose = s.default_pose();
            pose[driver] = if name == "safety_lever" {
                v.abs() * 3.0
            } else {
                v
            };
            if name.ends_with("_side") {
                pose[node] = v;
            }
            let swing = idx(&s, "swing");
            let wall = s.interference(&pose, node, swing, None, 0.0);
            assert!(
                wall.is_empty(),
                "{name} at {v} clips the cab: {:?}",
                &wall[..wall.len().min(3)]
            );
            let hit = s.interference(&pose, node, interior, None, 0.0);
            assert!(
                hit.is_empty(),
                "{name} at {v} clips the interior: {:?}",
                &hit[..hit.len().min(3)]
            );
        }
    }
}

#[test]
fn builds_a_valid_jointed_machine() {
    let s = default_scene();
    s.validate().unwrap();
    let mut names: Vec<_> = s.joints().into_iter().map(|j| j.name).collect();
    names.sort();
    assert_eq!(
        names,
        [
            "boom",
            "bucket",
            "joystick_left",
            "joystick_left_side",
            "joystick_right",
            "joystick_right_side",
            "safety_lever",
            "stick",
            "swing",
            "track_l",
            "track_r",
            "travel_lever_left",
            "travel_lever_right"
        ]
    );
    assert_eq!(
        s.nodes.iter().filter(|n| n.name.ends_with("_rod")).count(),
        4
    );
    assert!(s.hoses.len() >= 10, "{} hoses", s.hoses.len());
    let tris = s.triangle_count();
    assert!((20_000..150_000).contains(&tris), "{tris} triangles");
}

#[test]
fn every_preset_builds() {
    for name in PRESETS {
        let p = preset(name).unwrap();
        build(&mut PreviewKernel::new(), &p).unwrap_or_else(|e| panic!("{name}: {e}"));
    }
}

#[test]
fn track_is_a_closed_chain_of_shoes() {
    let p = Params::default();
    let s = default_scene();
    let shoes: Vec<usize> = (0..s.nodes.len())
        .filter(|&i| s.nodes[i].name == "shoe")
        .collect();
    let per_side = shoes.len() / 2;
    // A 20 t machine runs ~45-50 shoes a side at 190 mm pitch.
    assert!((40..60).contains(&per_side), "{per_side} shoes per side");
    // Neighbouring shoes sit one pitch apart, whatever the travel.
    let drive = idx(&s, "track_l");
    for travel in [0.0f32, 0.37, 5.0] {
        let mut pose = s.default_pose();
        pose[drive] = travel;
        let w = s.world_transforms(&pose);
        let left: Vec<Vec3> = shoes
            .iter()
            .filter(|&&i| matches!(s.nodes[i].joint, Joint::OnPath { drive: d, .. } if d == drive))
            .map(|&i| w[i].w_axis.truncate())
            .collect();
        for pair in left.windows(2) {
            let d = pair[0].distance(pair[1]) as f64;
            assert!(d < p.shoe_pitch * 1.05 && d > p.shoe_pitch * 0.8, "gap {d}");
        }
        // The lowest shoes carry the machine: grousers touch the ground.
        let min_z = left.iter().map(|v| v.z).fold(f32::MAX, f32::min);
        assert!((min_z as f64 - 0.105).abs() < 0.01, "pitch line at {min_z}");
    }
}

#[test]
fn track_drive_moves_shoes_and_turns_wheels() {
    let s = default_scene();
    let drive = idx(&s, "track_r");
    let shoe = (0..s.nodes.len())
        .find(|&i| matches!(s.nodes[i].joint, Joint::OnPath { drive: d, .. } if d == drive))
        .unwrap();
    let sprocket = (0..s.nodes.len())
        .find(|&i| {
            s.nodes[i].name == "sprocket"
                && matches!(s.nodes[i].joint, Joint::Spin { drive: d, .. } if d == drive)
        })
        .unwrap();
    let mut pose = s.default_pose();
    let before = s.world_transforms(&pose);
    pose[drive] = 0.5;
    let after = s.world_transforms(&pose);
    assert!(before[shoe].w_axis.distance(after[shoe].w_axis) > 0.45);
    let turned = before[sprocket]
        .transform_vector3(Vec3::X)
        .angle_between(after[sprocket].transform_vector3(Vec3::X));
    assert!(turned > 0.5, "sprocket turned {turned}");
}

#[test]
fn proportions_match_parameters() {
    let p = Params::default();
    let s = default_scene();
    let w = s.world_transforms(&s.default_pose());
    let (mut min, mut max) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for (i, n) in s.nodes.iter().enumerate() {
        if n.name != "shoe" {
            continue;
        }
        for surf in &n.surfaces {
            for v in &surf.mesh.positions {
                let q = w[i].transform_point3(Vec3::from(*v));
                min = min.min(q);
                max = max.max(q);
            }
        }
    }
    let len = (max.x - min.x) as f64;
    assert!((len - p.track_length).abs() < 0.08, "track length {len}");
    let width = (max.y - min.y) as f64;
    assert!(
        (width - (p.track_gauge + p.shoe_width)).abs() < 0.02,
        "width {width}"
    );
    assert!(min.z.abs() < 0.01 && (max.z as f64 - p.track_height).abs() < 0.02);
}

#[test]
fn pivots_sit_on_pins() {
    let p = Params::default();
    let s = default_scene();
    let (boom, stick) = (idx(&s, "boom"), idx(&s, "stick"));
    for angle in [-1.0f32, -0.3, 0.4] {
        let mut pose = s.default_pose();
        pose[boom] = angle;
        let w = s.world_transforms(&pose);
        let d = w[boom]
            .w_axis
            .truncate()
            .distance(w[stick].w_axis.truncate()) as f64;
        assert!((d - p.boom_length).abs() < 1e-4);
    }
}

#[test]
fn cylinders_and_linkage_stay_connected_through_full_travel() {
    let s = default_scene();
    let links = idx(&s, "side_links");
    let hlink = idx(&s, "h_link");
    let bucket = idx(&s, "bucket");
    for joint in s
        .joints()
        .into_iter()
        .filter(|j| j.kind == vs_scene::JointKind::Angle)
    {
        for t in [0.0f32, 0.25, 0.5, 0.75, 1.0] {
            let mut pose = s.default_pose();
            pose[joint.node] = joint.min + (joint.max - joint.min) * t;
            let w = s.world_transforms(&pose);
            for cyl in [
                "boom_cylinder_r",
                "boom_cylinder_l",
                "stick_cylinder",
                "bucket_cylinder",
            ] {
                let b = idx(&s, &format!("{cyl}_barrel"));
                let r = idx(&s, &format!("{cyl}_rod"));
                let (pb, pr) = (w[b].w_axis.truncate(), w[r].w_axis.truncate());
                let along = (pr - pb).normalize();
                assert!(
                    (w[b].transform_vector3(Vec3::X) - along).length() < 1e-3,
                    "{cyl} at {} {t}",
                    joint.name
                );
                assert!(
                    (w[r].transform_vector3(Vec3::X) + along).length() < 1e-3,
                    "{cyl}"
                );
            }
            // The H-link and side links meet at C.
            let c = w[links].transform_point3(Vec3::new(0.55, 0.0, 0.0));
            let b_pin = w[bucket].transform_point3(Vec3::new(0.029, 0.0, 0.435));
            assert!(
                (c.distance(b_pin) - 0.62).abs() < 2e-3,
                "linkage open at {} {t}",
                joint.name
            );
            let h_dir = w[hlink].transform_vector3(Vec3::X);
            assert!((h_dir - (c - b_pin).normalize()).length() < 1e-3);
        }
    }
}

#[test]
fn hoses_stay_attached_while_moving() {
    let s = default_scene();
    for joint in s.joints() {
        let mut pose = s.default_pose();
        pose[joint.node] = joint.max;
        let w = s.world_transforms(&pose);
        for h in &s.hoses {
            let curve = s.hose_curve(h, &w, 8);
            let a = w[h.a.node].transform_point3(Vec3::from(h.a.point));
            let b = w[h.b.node].transform_point3(Vec3::from(h.b.point));
            assert!(
                curve[0].distance(a) < 1e-4 && curve[8].distance(b) < 1e-4,
                "{}",
                h.name
            );
            // No hose stretched to absurd length.
            assert!(a.distance(b) < 4.0, "{} spans {}", h.name, a.distance(b));
        }
    }
}

#[test]
fn longer_boom_reaches_further() {
    let reach = |p: &Params| {
        let s = build(&mut PreviewKernel::new(), p).unwrap();
        let mut pose = s.default_pose();
        for j in ["boom", "stick", "bucket"] {
            pose[idx(&s, j)] = 0.0;
        }
        s.bounds(&pose).unwrap().1.x
    };
    let mut p = Params::default();
    let base = reach(&p);
    p.boom_length *= 1.1;
    let longer = reach(&p);
    assert!((longer - base - 0.57).abs() < 0.05, "{base} -> {longer}");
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
}

#[test]
fn params_deserialize_with_defaults() {
    let p: Params = serde_json::from_str(r#"{ "boom_length": 6.0 }"#).unwrap();
    assert_eq!(p.boom_length, 6.0);
    assert_eq!(p.stick_length, Params::default().stick_length);
}

#[test]
fn bucket_is_as_deep_as_a_real_bucket() {
    // Depth = furthest point of the profile from the mouth line (cutting
    // edge to upper lip). Real general-purpose buckets: ~0.6-0.75 x tip radius.
    for name in PRESETS {
        let p = preset(name).unwrap();
        let s = p.track_length / 4.45;
        let prof = super::front::bucket_profile(p.bucket_radius, s);
        let (a, b) = (prof[prof.len() - 1], prof[0]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = (dx * dx + dy * dy).sqrt();
        let depth = prof
            .iter()
            .map(|q| ((q[0] - a[0]) * dy - (q[1] - a[1]) * dx).abs() / len)
            .fold(0.0, f64::max);
        let ratio = depth / p.bucket_radius;
        assert!(
            (0.6..0.8).contains(&ratio),
            "{name}: bucket depth {depth:.2} m = {ratio:.2} x tip radius"
        );
        // Mouth opening (upper lip to cutting edge): ~0.7-0.85 x tip radius,
        // since the tip radius includes the teeth.
        assert!(len > 0.68 * p.bucket_radius, "{name}: mouth {len:.2} m");
    }
}

#[test]
fn bucket_capacity_matches_its_rating() {
    // The 20 t catalog machine: 1.04 m3 (heaped) with a 1.22 m wide bucket.
    let p = Params {
        bucket_width: 1.22,
        ..Params::default()
    };
    let s = p.track_length / 4.45;
    let prof = super::front::bucket_profile(p.bucket_radius, s);
    let n = prof.len();
    let area: f64 = (0..n)
        .map(|i| prof[i][0] * prof[(i + 1) % n][1] - prof[(i + 1) % n][0] * prof[i][1])
        .sum::<f64>()
        .abs()
        / 2.0;
    let struck = area * p.bucket_width;
    assert!(
        (0.8..1.15).contains(&struck),
        "struck capacity {struck:.2} m3"
    );
}

/// Parts that move against each other must never pass through each other
/// anywhere in their travel. The shared hinge pin (and the bosses round it)
/// is allowed to sit in both parts.
fn sweep_clearance(p: &Params) -> Vec<String> {
    let s = build(&mut PreviewKernel::new(), p).unwrap();
    let scale = (p.track_length / 4.45) as f32;
    let mut problems = Vec::new();
    let pairs = [
        ("stick", "bucket", "bucket"),
        ("boom", "stick", "stick"),
        ("swing", "boom", "boom"),
    ];
    for (parent, child, joint) in pairs {
        let (a, b, j) = (idx(&s, parent), idx(&s, child), idx(&s, joint));
        let Joint::Revolute { min, max, .. } = s.nodes[j].joint else {
            continue;
        };
        for k in 0..=24 {
            let mut pose = s.default_pose();
            pose[j] = min + (max - min) * k as f32 / 24.0;
            let w = s.world_transforms(&pose);
            let axis = (w[j].w_axis.truncate(), w[j].transform_vector3(Vec3::Y));
            let zone = 0.14 * scale;
            let n = s.interference(&pose, a, b, Some(axis), zone).len()
                + s.interference(&pose, b, a, Some(axis), zone).len();
            if n > 0 {
                problems.push(format!(
                    "{parent}/{child} at {joint} = {:.0} deg: {n} points inside",
                    pose[j].to_degrees()
                ));
            }
        }
    }
    problems
}

#[test]
fn moving_parts_never_pass_through_each_other() {
    for name in PRESETS {
        let problems = sweep_clearance(&preset(name).unwrap());
        assert!(problems.is_empty(), "{name}:\n{}", problems.join("\n"));
    }
}
