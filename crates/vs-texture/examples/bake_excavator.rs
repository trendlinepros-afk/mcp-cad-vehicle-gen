//! Bake the default excavator: `cargo run --release -p vs-texture --example bake_excavator`.
//! Maps go to target/bake-excavator/, library textures to target/texture-library/.
use std::path::PathBuf;

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target");
    let mut scene = vs_parts::excavator::build(
        &mut vs_kernel::preview::PreviewKernel::new(),
        &Default::default(),
    )
    .unwrap();
    let t = std::time::Instant::now();
    vs_texture::prepare(&mut scene, Some(&Default::default()));
    println!("unwrap: {:.2}s", t.elapsed().as_secs_f32());
    let lib = vs_texture::library::Library::new(root.join("texture-library"));
    let t = std::time::Instant::now();
    let (baked, index) =
        vs_texture::bake::bake(&scene, &Default::default(), Some(&lib), &|f, m| {
            if m.starts_with("Getting") || f >= 0.999 {
                println!("{:5.1}% {m}", f * 100.0)
            }
        });
    let texels: u64 = baked.iter().map(|b| b.size as u64 * b.size as u64).sum();
    println!(
        "bake: {:.1}s, {} maps, {:.1} Mtexels, sources {:?}",
        t.elapsed().as_secs_f32(),
        baked.len(),
        texels as f64 / 1e6,
        index.sources
    );
    vs_texture::bake::save(&root.join("bake-excavator"), &baked, &index).unwrap();
}
