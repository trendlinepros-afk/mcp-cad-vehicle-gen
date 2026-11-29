//! Which surface of node B is nearest to a world point: `nearest <node> x,y,z`.
use glam::Vec3;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let scene =
        vs_parts::excavator::build(&mut vs_occt::OcctKernel::new(), &Default::default()).unwrap();
    let pose = scene.default_pose();
    let world = scene.world_transforms(&pose);
    let ni = scene.nodes.iter().position(|n| n.name == a[1]).unwrap();
    for p in &a[2..] {
        let v: Vec<f32> = p.split(',').map(|x| x.parse().unwrap()).collect();
        let q = Vec3::new(v[0], v[1], v[2]);
        let mut best = (f32::MAX, 0usize, Vec3::ZERO);
        for s in &scene.nodes[ni].surfaces {
            for t in s.mesh.indices.chunks_exact(3) {
                let c = t
                    .iter()
                    .map(|&i| world[ni].transform_point3(Vec3::from(s.mesh.positions[i as usize])))
                    .fold(Vec3::ZERO, |a, b| a + b)
                    / 3.0;
                let d = c.distance(q);
                if d < best.0 {
                    best = (d, s.material, c);
                }
            }
        }
        println!(
            "{p}: nearest {} at {:.3} m, triangle centre {:?}",
            scene.materials[best.1].name, best.0, best.2
        );
    }
}
