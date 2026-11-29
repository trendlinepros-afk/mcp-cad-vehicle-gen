//! List same-part overlaps on an excavator preset:
//! `cargo run --release -p vs-parts --example within ["100 t class"]`.
fn main() {
    let params = match std::env::args().nth(1) {
        Some(n) => vs_parts::excavator::preset(&n).unwrap(),
        None => Default::default(),
    };
    let s =
        vs_parts::excavator::build(&mut vs_kernel::preview::PreviewKernel::new(), &params).unwrap();
    for v in vs_scene::rules::check_within_parts(&s, &Default::default()) {
        println!("{} @ {:.2?}", v.message, v.at);
    }
}
