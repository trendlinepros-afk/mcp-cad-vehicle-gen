//! `lodview model.glb out.png`: render a pack model or LOD file.
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let scene = vs_pack::view::model_scene(&std::fs::read(&a[0]).unwrap()).unwrap();
    let mut r = vs_render::Renderer::headless().unwrap();
    let pose = scene.default_pose();
    let mut cam = vs_render::Camera {
        yaw: 0.7,
        pitch: 0.35,
        ..Default::default()
    };
    cam.frame(scene.bounds(&pose).unwrap(), 1.0);
    r.set_scene(scene);
    let rgba = r.render_rgba(900, 700, &cam, &pose).unwrap();
    image::save_buffer(&a[1], &rgba, 900, 700, image::ColorType::Rgba8).unwrap();
}
