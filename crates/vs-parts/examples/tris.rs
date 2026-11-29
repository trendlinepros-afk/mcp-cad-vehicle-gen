//! Triangle budget by node and material: `cargo run -p vs-parts --example tris`.
fn main() {
    let s = vs_parts::excavator::build(
        &mut vs_kernel::preview::PreviewKernel::new(),
        &Default::default(),
    )
    .unwrap();
    let mut rows: Vec<(usize, String)> = Vec::new();
    let mut by_mat = vec![0usize; s.materials.len()];
    for n in &s.nodes {
        let t: usize = n.surfaces.iter().map(|x| x.mesh.triangle_count()).sum();
        for x in &n.surfaces {
            by_mat[x.material] += x.mesh.triangle_count();
        }
        rows.push((t, n.name.clone()));
    }
    rows.sort_by_key(|r| std::cmp::Reverse(r.0));
    println!("total {}", s.triangle_count());
    for r in rows.iter().take(12) {
        println!("{:>8} {}", r.0, r.1);
    }
    for (m, c) in s.materials.iter().zip(by_mat) {
        println!("{:>8} {}", c, m.name);
    }
}
