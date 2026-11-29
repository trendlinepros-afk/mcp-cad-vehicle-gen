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
    let mut scene =
        vs_parts::excavator::build(&mut PreviewKernel::new(), &Default::default()).unwrap();
    // As after the texture step: a working machine.
    vs_scene::texture::TextureSet::default().apply(&mut scene);
    let (w, h) = (960, 540);
    for (name, yaw, pitch) in [
        ("three_quarter", 0.75, 0.28),
        ("side", std::f32::consts::FRAC_PI_2, 0.05),
        ("rear", 3.6, 0.22),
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

/// Close-ups of details (cab front with both mirrors) for review.
#[test]
fn detail_closeups() {
    let mut scene =
        vs_parts::excavator::build(&mut PreviewKernel::new(), &Default::default()).unwrap();
    vs_scene::texture::TextureSet::default().apply(&mut scene);
    let mut r = match vs_render::Renderer::headless() {
        Ok(r) => r,
        Err(e) if std::env::var("VS_REQUIRE_GPU").is_err() => {
            eprintln!("skipping: {e}");
            return;
        }
        Err(e) => panic!("{e}"),
    };
    let pose = scene.default_pose();
    let world = scene.world_transforms(&pose);
    let swing = scene.nodes.iter().position(|n| n.name == "swing").unwrap();
    // Centres of the two mirror glasses (in the upper's frame).
    let mirror = scene
        .materials
        .iter()
        .position(|m| m.name == "M_Mirror")
        .unwrap();
    let mut left = (glam::Vec3::ZERO, 0.0f32);
    let mut right = (glam::Vec3::ZERO, 0.0f32);
    for s in scene.nodes[swing]
        .surfaces
        .iter()
        .filter(|s| s.material == mirror)
    {
        for p in &s.mesh.positions {
            let v = glam::Vec3::from(*p);
            let side = if v.y > 0.0 { &mut left } else { &mut right };
            side.0 += v;
            side.1 += 1.0;
        }
    }
    let (left, right) = (left.0 / left.1, right.0 / right.1);
    r.set_scene(scene.clone());
    let (w, h) = (960, 540);
    for (name, target, yaw, pitch, dist) in [
        ("mirrors_front", (left + right) * 0.5, 0.35, 0.18, 4.5),
        // From behind and inboard, as the operator sees them.
        ("mirror_left", left, 2.6, 0.1, 1.6),
        ("mirror_right", right, -2.6, 0.1, 1.6),
        ("mirror_left_outside", left, 1.2, 0.2, 2.0),
    ] {
        let camera = vs_render::Camera {
            target: world[swing].transform_point3(target),
            yaw,
            pitch,
            distance: dist,
            ..Default::default()
        };
        let rgba = r.render_rgba(w, h, &camera, &pose).unwrap();
        image::save_buffer(
            out_dir().join(format!("detail_{name}.png")),
            &rgba,
            w,
            h,
            image::ExtendedColorType::Rgba8,
        )
        .unwrap();
    }
}
