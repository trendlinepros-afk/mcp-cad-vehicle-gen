//! Which surface of a node a world point is inside: `inside <node> x,y,z`.
use glam::Vec3;
use vs_scene::Scene;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let s = vs_parts::excavator::build(
        &mut vs_kernel::preview::PreviewKernel::new(),
        &Default::default(),
    )
    .unwrap();
    let pose = s.default_pose();
    let w = s.world_transforms(&pose);
    let ni = s.nodes.iter().position(|n| n.name == a[1]).unwrap();
    let v: Vec<f32> = a[2].split(',').map(|x| x.parse().unwrap()).collect();
    let p = w[ni]
        .inverse()
        .transform_point3(Vec3::new(v[0], v[1], v[2]));
    for (si, surf) in s.nodes[ni].surfaces.iter().enumerate() {
        let mut one = Scene {
            nodes: vec![s.nodes[ni].clone()],
            materials: s.materials.clone(),
            paths: vec![],
            hoses: vec![],
            condition: 0.0,
            textured: false,
        };
        one.nodes[0].parent = None;
        one.nodes[0].surfaces = vec![surf.clone()];
        for d in [Vec3::new(0.5773, 0.6123, 0.5401), Vec3::X, Vec3::Z] {
            let _ = d;
        }
        println!(
            "surface {si} {}: inside={}",
            s.materials[surf.material].name,
            one.point_inside(0, p)
        );
    }
}
