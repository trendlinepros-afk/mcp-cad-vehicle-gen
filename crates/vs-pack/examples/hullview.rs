//! Render one body's collision shapes from a pack: `hullview pack.zip Body out.png`.
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let zip = std::fs::read(&a[0]).unwrap();
    let (mut scene, _) = vs_pack::view::collision_scene(&zip).unwrap();
    scene
        .nodes
        .retain(|n| n.name.starts_with(&format!("UCX_{}", a[1])));
    let mut r = vs_render::Renderer::headless().unwrap();
    let pose = scene.default_pose();
    let mut cam = vs_render::Camera {
        yaw: 0.6,
        pitch: 0.5,
        ..Default::default()
    };
    cam.frame(scene.bounds(&pose).unwrap(), 1.0);
    r.set_scene(scene);
    let rgba = r.render_rgba(600, 600, &cam, &pose).unwrap();
    image::save_buffer(&a[2], &rgba, 600, 600, image::ColorType::Rgba8).unwrap();
}
