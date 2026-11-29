//! Render a machine preset on OpenCascade to a PNG.
//!
//! cargo run --release -p vs-occt --example render -- "20 t class" out.png [yaw] [pitch] [zoom] [target_x target_y target_z]

use vs_occt::OcctKernel;
use vs_render::{Camera, Renderer};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let preset = args.get(1).map(String::as_str).unwrap_or("20 t class");
    let out = args.get(2).map(String::as_str).unwrap_or("render.png");
    let num = |i: usize, d: f32| args.get(i).and_then(|v| v.parse().ok()).unwrap_or(d);
    let params = vs_parts::excavator::preset(preset).expect("unknown preset");
    let scene = vs_parts::excavator::build(&mut OcctKernel::new(), &params).expect("build");
    let (w, h) = (1600, 1000);
    let pose = scene.default_pose();
    let mut camera = Camera {
        yaw: num(3, 0.75),
        pitch: num(4, 0.28),
        ..Camera::default()
    };
    camera.frame(scene.bounds(&pose).unwrap(), w as f32 / h as f32);
    camera.distance /= num(5, 1.0);
    if args.len() > 8 {
        camera.target = glam::Vec3::new(num(6, 0.0), num(7, 0.0), num(8, 0.0));
    }
    let mut r = Renderer::headless().expect("gpu");
    r.set_scene(scene);
    let rgba = r.render_rgba(w, h, &camera, &pose).expect("render");
    image::save_buffer(out, &rgba, w, h, image::ExtendedColorType::Rgba8).unwrap();
    eprintln!("wrote {out}");
}
