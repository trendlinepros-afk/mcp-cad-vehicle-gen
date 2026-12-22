//! The build rules on a saved part-by-part machine, with each violation's pose:
//! `cargo run --release -p vs-pack --example rules_of -- machine.json`.
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&a[0]).unwrap()).unwrap();
    let v = if v.get("family").is_some() {
        v["params"].clone()
    } else {
        v
    };
    let m: vs_parts::custom::CustomMachine = serde_json::from_value(v).unwrap();
    let s = vs_parts::custom::build(&mut vs_kernel::preview::PreviewKernel::new(), &m).unwrap();
    // VS_PROBE="bed=-20": what's in the way at that angle (degrees).
    if let Ok(probe) = std::env::var("VS_PROBE") {
        let (name, deg) = probe.split_once('=').unwrap();
        let mut s2 = s.clone();
        let i = s2.nodes.iter().position(|n| n.name == name).unwrap();
        if let vs_scene::Joint::Revolute { min, max, .. } = &mut s2.nodes[i].joint {
            *min = -3.2;
            *max = 3.2;
        }
        let mut pose = s2.default_pose();
        pose[i] = deg.parse::<f32>().unwrap().to_radians();
        for x in vs_scene::rules::clipping_in_poses(
            &s2,
            &[(pose, Some((i, "probe")))],
            &Default::default(),
        ) {
            println!(
                "PROBE {} / {:?}: {} @ {:?}",
                x.part,
                x.other,
                x.message.chars().take(80).collect::<String>(),
                x.at
            );
        }
    }
    for j in s.joints() {
        println!(
            "joint {} {:.0}..{:.0}",
            j.name,
            j.min.to_degrees(),
            j.max.to_degrees()
        );
    }
    for x in vs_scene::rules::check(&s, &Default::default()) {
        println!(
            "[{}] {} / {:?}: {} @ {:?}",
            x.pose,
            x.part,
            x.other,
            x.message.chars().take(90).collect::<String>(),
            x.at
        );
    }
    for (line, bad) in vs_pack::cyl::report(&s, &m) {
        println!("{line} {bad:?}");
    }
}
