//! Renders the default excavator headlessly and checks the image is sane.
//! The PNGs land in `target/renders/` (uploaded as a CI artifact).
//!
//! Skips when no GPU adapter exists, unless `VS_REQUIRE_GPU=1` (set in CI,
//! which installs a software Vulkan driver).

use std::path::PathBuf;

use vs_kernel::preview::PreviewKernel;
use vs_render::{render_to_rgba, HeadlessError};

fn out_dir() -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/renders");
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn excavator_renders() {
    let scene = vs_parts::excavator::build(&mut PreviewKernel::new(), &Default::default()).unwrap();
    let (w, h) = (960, 540);
    for (name, yaw, pitch) in [
        ("three_quarter", 0.75, 0.28),
        ("side", std::f32::consts::FRAC_PI_2, 0.05),
    ] {
        let rgba = match render_to_rgba(&scene, w, h, yaw, pitch) {
            Ok(px) => px,
            Err(HeadlessError::NoAdapter(e)) if std::env::var("VS_REQUIRE_GPU").is_err() => {
                eprintln!("skipping golden render: {e}");
                return;
            }
            Err(e) => panic!("{e}"),
        };
        assert_eq!(rgba.len(), (w * h * 4) as usize);
        let path = out_dir().join(format!("excavator_{name}.png"));
        image::save_buffer(&path, &rgba, w, h, image::ExtendedColorType::Rgba8).unwrap();
        // Paint-coloured pixels: the machine is in frame and lit.
        let paint = rgba
            .chunks_exact(4)
            .filter(|p| p[0] > 150 && p[1] > 70 && p[2] < 80 && p[0] > p[2] + 100)
            .count();
        let share = paint as f64 / (w * h) as f64;
        assert!(
            share > 0.015,
            "{name}: only {:.1}% paint pixels ({})",
            share * 100.0,
            path.display()
        );
        assert!(
            share < 0.6,
            "{name}: {:.1}% paint pixels, camera too close",
            share * 100.0
        );
    }
}
