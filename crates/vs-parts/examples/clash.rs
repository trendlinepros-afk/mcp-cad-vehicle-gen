//! Where the boom meets the upper on the 100 t at a boom angle (deg).
use glam::Vec3;
fn main() {
    let deg: f32 = std::env::args()
        .nth(1)
        .map(|a| a.parse().unwrap())
        .unwrap_or(11.0);
    let p = vs_parts::excavator::preset("100 t class").unwrap();
    let s = vs_parts::excavator::build(&mut vs_kernel::preview::PreviewKernel::new(), &p).unwrap();
    let i = |n: &str| s.nodes.iter().position(|x| x.name == n).unwrap();
    let mut pose = s.default_pose();
    pose[i("boom")] = -1.05 + 1.35 * deg / 24.0;
    let w = s.world_transforms(&pose);
    let j = i("boom");
    let axis = (w[j].w_axis.truncate(), w[j].transform_vector3(Vec3::Y));
    let zone = 0.14 * (p.track_length / 4.45) as f32;
    for (a, b) in [("boom", "swing"), ("swing", "boom")] {
        let pts = s.interference(&pose, i(a), i(b), Some(axis), zone);
        for p in pts.iter().take(5) {
            let local_b = w[i(a)].inverse().transform_point3(*p);
            let in_b = w[i(b)].inverse().transform_point3(*p);
            let mut which = Vec::new();
            for (si, surf) in s.nodes[i(b)].surfaces.iter().enumerate() {
                let mut one = s.clone();
                one.nodes[i(b)].surfaces = vec![surf.clone()];
                if one.point_inside(i(b), in_b) {
                    which.push(format!("{si}:{}", s.materials[surf.material].name));
                }
            }
            println!(
                "{a} inside {b}: world {p:?} ({a} local {local_b:?}) in {b} surfaces {which:?}"
            );
        }
    }
    let _ = Vec3::ZERO;
}
