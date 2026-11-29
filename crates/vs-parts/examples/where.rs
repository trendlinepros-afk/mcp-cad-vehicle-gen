//! Nearest triangle of node `n` to a world point, at a pose: `where <node> x,y,z [joint=value]`.
use glam::Vec3;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let s = vs_parts::excavator::build(
        &mut vs_kernel::preview::PreviewKernel::new(),
        &Default::default(),
    )
    .unwrap();
    let mut pose = s.default_pose();
    for kv in &a[3..] {
        let (k, v) = kv.split_once('=').unwrap();
        let i = s.nodes.iter().position(|n| n.name == k).unwrap();
        pose[i] = v.parse().unwrap();
    }
    let w = s.world_transforms(&pose);
    let ni = s.nodes.iter().position(|n| n.name == a[1]).unwrap();
    let v: Vec<f32> = a[2].split(',').map(|x| x.parse().unwrap()).collect();
    let q = w[ni]
        .inverse()
        .transform_point3(Vec3::new(v[0], v[1], v[2]));
    let mut best = (f32::MAX, 0, Vec3::ZERO, Vec3::ZERO);
    for surf in &s.nodes[ni].surfaces {
        for t in surf.mesh.indices.chunks_exact(3) {
            let p: Vec<Vec3> = t
                .iter()
                .map(|&i| Vec3::from(surf.mesh.positions[i as usize]))
                .collect();
            let c = (p[0] + p[1] + p[2]) / 3.0;
            let lo = p[0].min(p[1]).min(p[2]);
            let hi = p[0].max(p[1]).max(p[2]);
            let d = (q.clamp(lo, hi) - q).length();
            if d < best.0 {
                best = (d, surf.material, lo, hi);
                let _ = c;
            }
        }
    }
    println!(
        "local {q:?}: nearest {} triangle box {:?}..{:?} at {:.3}",
        s.materials[best.1].name, best.2, best.3, best.0
    );
}
