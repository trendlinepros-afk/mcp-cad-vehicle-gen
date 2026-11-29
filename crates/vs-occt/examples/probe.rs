//! What is visible at given pixels of a review view: `probe <view> x,y ...`
//! (views: joystick). Prints the node, material and point hit.
use glam::{Vec3, Vec4};
use vs_render::Camera;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut scene =
        vs_parts::excavator::build(&mut vs_occt::OcctKernel::new(), &Default::default()).unwrap();
    // See through glass.
    let glass: Vec<usize> = scene
        .materials
        .iter()
        .enumerate()
        .filter(|(_, m)| m.opacity < 0.9)
        .map(|(i, _)| i)
        .collect();
    for n in &mut scene.nodes {
        n.surfaces.retain(|s| !glass.contains(&s.material));
    }
    let pose = scene.default_pose();
    let world = scene.world_transforms(&pose);
    let i = scene
        .nodes
        .iter()
        .position(|n| n.name == "joystick_right_side")
        .unwrap();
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
    let joy = pts.iter().fold(Vec3::ZERO, |a, b| a + *b) / pts.len() as f32;
    let camera = Camera {
        yaw: 0.6,
        pitch: 0.35,
        target: joy + Vec3::new(0.0, 0.0, 0.08),
        distance: 0.5,
        ..Default::default()
    };
    let (w, h) = (1280.0f32, 720.0f32);
    let inv = camera.view_proj(w / h).inverse();
    for a in &args[1..] {
        let (x, y) = a.split_once(',').unwrap();
        let (x, y): (f32, f32) = (x.parse().unwrap(), y.parse().unwrap());
        let ndc = Vec4::new(x / w * 2.0 - 1.0, 1.0 - y / h * 2.0, 0.0, 1.0);
        let far = Vec4::new(ndc.x, ndc.y, 1.0, 1.0);
        let p0 = inv * ndc;
        let p1 = inv * far;
        let (p0, p1) = (p0.truncate() / p0.w, p1.truncate() / p1.w);
        let eye = camera.eye();
        let dir = (p1 - p0).normalize();
        match scene.raycast(&world, eye, dir) {
            Some(hit) => {
                println!(
                    "{a}: node {} material {} point {:?} local {:?}",
                    scene.nodes[hit.node].name,
                    scene.materials[hit.material].name,
                    hit.point,
                    hit.local
                );
                // What lies just behind it (coplanar faces z-fight).
                let p = Vec3::from(hit.point);
                if let Some(h2) = scene.raycast(&world, p + dir * 1e-5, dir) {
                    let d = Vec3::from(h2.point).distance(p);
                    if d < 0.01 {
                        println!(
                            "     behind by {:.5} m: node {} material {}",
                            d, scene.nodes[h2.node].name, scene.materials[h2.material].name
                        );
                    }
                }
            }
            None => println!("{a}: nothing"),
        }
    }
}
