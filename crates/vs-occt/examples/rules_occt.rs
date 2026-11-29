//! Build rules on OpenCascade geometry: `cargo run --release -p vs-occt --example rules_occt ["100 t class"]`.
fn main() {
    let params = match std::env::args().nth(1) {
        Some(n) => vs_parts::excavator::preset(&n).unwrap(),
        None => Default::default(),
    };
    let t = std::time::Instant::now();
    let s = vs_parts::excavator::build(&mut vs_occt::OcctKernel::new(), &params).unwrap();
    println!("build+fit {:.1}s", t.elapsed().as_secs_f32());
    let t = std::time::Instant::now();
    let v = vs_scene::rules::check(&s, &Default::default());
    println!("check {:.1}s", t.elapsed().as_secs_f32());
    println!("{}", vs_scene::rules::report(&v));
}
