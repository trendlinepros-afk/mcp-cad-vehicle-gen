//! Scan every pair of parts for interpenetration in the default pose:
//! `cargo run --release -p vs-occt --example clipscan`.
use glam::Vec3;

fn main() {
    let scene =
        vs_parts::excavator::build(&mut vs_occt::OcctKernel::new(), &Default::default()).unwrap();
    let pose = scene.default_pose();
    let world = scene.world_transforms(&pose);
    let bounds: Vec<Option<(Vec3, Vec3)>> = scene
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let mut it = n
                .surfaces
                .iter()
                .flat_map(|s| s.mesh.positions.iter())
                .map(|p| world[i].transform_point3(Vec3::from(*p)));
            let first = it.next()?;
            Some(it.fold((first, first), |(a, b), p| (a.min(p), b.max(p))))
        })
        .collect();
    let mut found = 0;
    for a in 0..scene.nodes.len() {
        for b in 0..scene.nodes.len() {
            if a == b {
                continue;
            }
            let (Some(ba), Some(bb)) = (bounds[a], bounds[b]) else {
                continue;
            };
            if ba.0.cmple(bb.1).all() && bb.0.cmple(ba.1).all() {
                let pts = scene.interference(&pose, a, b, None, 0.0);
                if pts.len() > 2 {
                    found += 1;
                    let only = std::env::var("ONLY").ok();
                    if only.as_deref().is_none_or(|o| scene.nodes[a].name == o) {
                        println!(
                            "{:>5} points of {} inside {} (e.g. {:?}) a-bounds {:?}",
                            pts.len(),
                            scene.nodes[a].name,
                            scene.nodes[b].name,
                            pts[0],
                            bounds[a]
                        );
                    }
                }
            }
        }
    }
    println!("{found} interpenetrating pairs");
}
