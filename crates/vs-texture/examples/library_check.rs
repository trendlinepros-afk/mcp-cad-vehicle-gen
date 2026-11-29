//! Check the online texture library end to end with a fresh cache:
//! search both sources, download one texture from each, load and sample it.
fn main() {
    let dir = std::env::temp_dir().join(format!("vs-lib-check-{}", std::process::id()));
    let lib = vs_texture::library::Library::new(dir.clone());
    for (q, src) in [("leather", "ambientcg"), ("fabric", "polyhaven")] {
        let hits = lib.search(q, Some(src), 5).expect("search");
        println!("{src} '{q}': {} hits, first {}", hits.len(), hits[0].spec);
        let t = std::time::Instant::now();
        let tex = match lib.load_checked(&hits[0].spec) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("  FAILED: {e}");
                std::process::exit(1);
            }
        };
        let s = tex.sample(glam::Vec2::new(0.3, 0.6));
        println!(
            "  loaded {}x{} in {:.1}s, sample colour {:?} normal {:?}",
            tex.width,
            tex.height,
            t.elapsed().as_secs_f32(),
            s.color,
            s.normal
        );
    }
    let _ = std::fs::remove_dir_all(dir);
}
