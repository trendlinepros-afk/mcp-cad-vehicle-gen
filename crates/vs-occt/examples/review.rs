//! Quality review: build the default excavator on OpenCascade, bake its
//! textures, and render close-ups of every area to target/renders/review_*.png.
//! `cargo run --release -p vs-occt --example review [100t]`
use std::path::PathBuf;

use glam::Vec3;
use vs_render::{Camera, Renderer, SurfaceMaps};
use vs_scene::Scene;

fn centre(scene: &Scene, world: &[glam::Mat4], node: &str) -> Vec3 {
    let i = scene
        .nodes
        .iter()
        .position(|n| n.name == node)
        .unwrap_or_else(|| panic!("no {node}"));
    let pts: Vec<Vec3> = scene.nodes[i]
        .surfaces
        .iter()
        .flat_map(|s| {
            s.mesh
                .positions
                .iter()
                .map(|p| world[i].transform_point3(Vec3::from(*p)))
        })
        .collect();
    pts.iter().fold(Vec3::ZERO, |a, b| a + *b) / pts.len().max(1) as f32
}

fn main() {
    let big = std::env::args().any(|a| a == "100t");
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target");
    let params = if big {
        vs_parts::excavator::preset("100 t class").unwrap()
    } else {
        Default::default()
    };
    let t = std::time::Instant::now();
    let mut scene = vs_parts::excavator::build(&mut vs_occt::OcctKernel::new(), &params).unwrap();
    println!(
        "build {:.1}s, {} tris",
        t.elapsed().as_secs_f32(),
        scene.triangle_count()
    );
    vs_texture::prepare(&mut scene, Some(&Default::default()));
    let mut lib = vs_texture::library::Library::new(root.join("texture-library"));
    lib.online = true;
    let t = std::time::Instant::now();
    let (baked, index) =
        vs_texture::bake::bake(&scene, &Default::default(), Some(&lib), &|_, _| {});
    println!("bake {:.1}s", t.elapsed().as_secs_f32());
    let mut r = Renderer::headless().unwrap();
    for b in &baked {
        r.upload_texture(
            b.key,
            &SurfaceMaps {
                size: b.size,
                albedo: &b.albedo,
                normal: &b.normal,
                orm: &b.orm,
            },
        )
        .unwrap();
    }
    r.set_scene(scene.clone());
    for e in &index.entries {
        r.assign_texture(e.node, e.surface, u64::from_str_radix(&e.key, 16).unwrap());
    }
    let pose = scene.default_pose();
    let world = scene.world_transforms(&pose);
    let cab = centre(&scene, &world, "cab_interior");
    let joy = centre(&scene, &world, "joystick_right_side");
    let swing = centre(&scene, &world, "swing");
    let bucket = centre(&scene, &world, "bucket");
    let track = centre(&scene, &world, "track_l");
    let (w, h) = (1280, 720);
    let tag = if big { "100t_" } else { "" };
    type View<'a> = (&'a str, Option<(Vec3, f32)>, f32, f32);
    let views: Vec<View> = vec![
        ("overall", None, 0.75, 0.25),
        ("overall_rear", None, 3.7, 0.2),
        (
            "cab_outside",
            Some((cab + Vec3::new(0.4, 0.3, 0.3), 3.5)),
            0.9,
            0.12,
        ),
        (
            "interior",
            Some((cab + Vec3::new(0.0, 0.0, -0.1), 1.9)),
            1.25,
            0.42,
        ),
        (
            "seat",
            Some((cab + Vec3::new(-0.1, 0.0, 0.0), 1.2)),
            0.25,
            0.25,
        ),
        (
            "joystick",
            Some((joy + Vec3::new(0.0, 0.0, 0.08), 0.5)),
            0.6,
            0.35,
        ),
        (
            "upper_top",
            Some((swing + Vec3::new(-0.8, 0.0, 0.6), 4.5)),
            2.6,
            0.6,
        ),
        ("bucket", Some((bucket, 2.6)), 0.4, 0.15),
        ("track", Some((track, 3.2)), 1.4, 0.15),
    ];
    // Joint close-ups: every cylinder's two pins.
    let origin = |n: &str| {
        let i = scene.nodes.iter().position(|x| x.name == n).unwrap();
        world[i].transform_point3(Vec3::ZERO)
    };
    let joints: Vec<(String, Vec3)> = [
        "stick_cylinder_barrel",
        "stick_cylinder_rod",
        "boom_cylinder_l_barrel",
        "boom_cylinder_l_rod",
        "bucket_cylinder_barrel",
        "bucket_cylinder_rod",
    ]
    .iter()
    .map(|n| (format!("joint_{n}"), origin(n)))
    .collect();
    let mut views = views;
    for (n, p) in &joints {
        views.push((n.as_str(), Some((*p, 1.4)), 1.1, 0.25));
    }
    for (name, close, yaw, pitch) in views {
        let mut camera = Camera {
            yaw,
            pitch,
            ..Default::default()
        };
        match close {
            Some((target, d)) => {
                camera.target = target;
                camera.distance = d;
            }
            None => {
                if let Some(b) = scene.bounds(&pose) {
                    camera.frame(b, w as f32 / h as f32);
                }
            }
        }
        let rgba = r.render_rgba(w, h, &camera, &pose).unwrap();
        image::save_buffer(
            root.join(format!("renders/review_{tag}{name}.png")),
            &rgba,
            w,
            h,
            image::ExtendedColorType::Rgba8,
        )
        .unwrap();
    }
}
