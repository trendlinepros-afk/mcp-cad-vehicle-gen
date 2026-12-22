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
