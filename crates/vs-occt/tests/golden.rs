//! Builds the default excavator on OpenCascade (with real fillets) and
//! renders it to `target/renders/excavator_occt_*.png`.

use std::path::PathBuf;
use std::time::Instant;

use vs_occt::OcctKernel;
use vs_render::{render_to_rgba, HeadlessError};

#[test]
fn excavator_on_opencascade() {
    let t = Instant::now();
    let scene = vs_parts::excavator::build(&mut OcctKernel::new(), &Default::default()).unwrap();
    let build_ms = t.elapsed().as_millis();
    let tris = scene.triangle_count();
    eprintln!("OCCT build: {build_ms} ms, {tris} triangles");
    // Fillets add real geometry: far more triangles than the preview kernel.
    let preview = vs_parts::excavator::build(
        &mut vs_kernel::preview::PreviewKernel::new(),
        &Default::default(),
    )
    .unwrap();
    assert!(
        tris * 2 > preview.triangle_count() * 3,
        "{tris} vs {}",
        preview.triangle_count()
    );
    // Hero asset with a full interior; Unreal (Nanite) handles this easily.
    assert!(tris < 260_000, "{tris} triangles is over budget");
    // The hard build rules hold on the real (filleted) geometry too.
    let v = vs_scene::rules::check(&scene, &Default::default());
    assert!(v.is_empty(), "{}", vs_scene::rules::report(&v));

    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/renders");
    std::fs::create_dir_all(&dir).unwrap();
    let big = vs_parts::excavator::build(
        &mut OcctKernel::new(),
        &vs_parts::excavator::preset("100 t class").unwrap(),
    )
    .unwrap();
    for (name, scene, yaw, pitch) in [
        ("three_quarter", &scene, 0.75, 0.28),
        ("close", &scene, 2.3, 0.2),
        ("100t_photo_angle", &big, -0.55, 0.06),
        ("100t_rear", &big, 2.6, 0.25),
    ] {
        let rgba = match render_to_rgba(scene, 1280, 720, yaw, pitch) {
            Ok(px) => px,
            Err(HeadlessError::NoAdapter(e)) if std::env::var("VS_REQUIRE_GPU").is_err() => {
                eprintln!("skipping render: {e}");
                return;
            }
            Err(e) => panic!("{e}"),
        };
        image::save_buffer(
            dir.join(format!("excavator_occt_{name}.png")),
            &rgba,
            1280,
            720,
            image::ExtendedColorType::Rgba8,
        )
        .unwrap();
    }
}
