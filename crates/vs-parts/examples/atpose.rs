//! What clips with one joint at a value: `atpose <joint> <radians>`.
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut s = vs_parts::excavator::build(
        &mut vs_kernel::preview::PreviewKernel::new(),
        &Default::default(),
    )
    .unwrap();
    let i = s.nodes.iter().position(|n| n.name == a[1]).unwrap();
    let v: f32 = a[2].parse().unwrap();
    if let vs_scene::Joint::Revolute { min, max, .. } = &mut s.nodes[i].joint {
        *min = min.min(v);
        *max = max.max(v);
    }
    let r = vs_scene::rules::check_clipping(&s, &Default::default());
    println!("{}", vs_scene::rules::report(&r));
}
