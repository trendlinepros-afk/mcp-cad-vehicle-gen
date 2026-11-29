//! Run the build rules on an excavator preset (preview kernel):
//! `cargo run --release -p vs-parts --example rules ["100 t class"]`.
fn main() {
    let params = match std::env::args().nth(1) {
        Some(n) => vs_parts::excavator::preset(&n).unwrap(),
        None => Default::default(),
    };
    let t = std::time::Instant::now();
    let s =
        vs_parts::excavator::build(&mut vs_kernel::preview::PreviewKernel::new(), &params).unwrap();
    println!("build+fit {:.1}s", t.elapsed().as_secs_f32());
    for j in s.joints() {
        println!(
            "  {} {:.0}..{:.0} deg",
            j.name,
            j.min.to_degrees(),
            j.max.to_degrees()
        );
    }
    let t = std::time::Instant::now();
    let v = vs_scene::rules::check(&s, &Default::default());
    println!("check {:.1}s", t.elapsed().as_secs_f32());
    println!("{}", vs_scene::rules::report(&v));
}
