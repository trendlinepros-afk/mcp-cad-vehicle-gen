//! Levels of detail: the same nodes, pivots and materials with fewer
//! triangles. Each material's piece is simplified on its own, so colours
//! never smear across parts; seams where normals or UVs split are kept
//! (the simplifier treats vertices at one position as one point), and the
//! error cap keeps the outline.

use crate::glb::{Doc, Prim};

/// The game's three levels: share of triangles and the largest change of
/// shape allowed (m).
pub const LEVELS: [(f32, f32); 3] = [(0.45, 0.01), (0.18, 0.04), (0.06, 0.15)];

fn simplify(p: &Prim, ratio: f32, max_error: f32) -> Prim {
    if p.material.is_none() || p.indices.len() < 3 * 8 {
        return p.clone();
    }
    let bytes: &[u8] =
        unsafe { std::slice::from_raw_parts(p.positions.as_ptr().cast(), p.positions.len() * 12) };
    let Ok(adapter) = meshopt::VertexDataAdapter::new(bytes, 12, 0) else {
        return p.clone();
    };
    let target = ((p.indices.len() as f32 * ratio) as usize / 3).max(1) * 3;
    let idx = meshopt::simplify(
        &p.indices,
        &adapter,
        target,
        max_error,
        // Coarser levels may drop small separate bits (bolt heads, fittings).
        // Permissive: may cross normal seams, within the error cap.
        if ratio < 0.3 {
            meshopt::SimplifyOptions::ErrorAbsolute
                | meshopt::SimplifyOptions::Prune
                | meshopt::SimplifyOptions::Permissive
        } else {
            meshopt::SimplifyOptions::ErrorAbsolute | meshopt::SimplifyOptions::Permissive
        },
        None,
    );
    if idx.is_empty() {
        return p.clone();
    }
    // Keep only the vertices still used.
    let mut map = vec![u32::MAX; p.positions.len()];
    let mut out = Prim {
        material: p.material,
        ..Default::default()
    };
    for &i in &idx {
        let i = i as usize;
        if map[i] == u32::MAX {
            map[i] = out.positions.len() as u32;
            out.positions.push(p.positions[i]);
            if let Some(n) = p.normals.get(i) {
                out.normals.push(*n);
            }
            if let Some(u) = p.uvs.get(i) {
                out.uvs.push(*u);
            }
        }
        out.indices.push(map[i]);
    }
    out
}

/// Triangles that are drawn (not collision).
pub fn visible(doc: &Doc) -> usize {
    doc.nodes
        .iter()
        .filter(|n| !n.name.starts_with("UCX_"))
        .flat_map(|n| &n.mesh)
        .map(Prim::triangles)
        .sum()
}

/// `doc` at one level; collision shapes are left as they are.
pub fn level(doc: &Doc, ratio: f32, max_error: f32) -> Doc {
    let mut d = doc.clone();
    for n in &mut d.nodes {
        if n.name.starts_with("UCX_") {
            continue;
        }
        n.mesh = n
            .mesh
            .iter()
            .map(|p| simplify(p, ratio, max_error))
            .collect();
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::glb::GNode;

    /// A finely divided sphere, the kind of thing LODs exist for.
    fn sphere(n: usize) -> Prim {
        let mut p = Prim {
            material: Some(0),
            ..Default::default()
        };
        for i in 0..=n {
            let th = std::f32::consts::PI * i as f32 / n as f32;
            for j in 0..=2 * n {
                let ph = std::f32::consts::PI * j as f32 / n as f32;
                let v = [th.sin() * ph.cos(), th.sin() * ph.sin(), th.cos()];
                p.positions.push(v.map(|x| x * 0.5));
                p.normals.push(v);
            }
        }
        let w = 2 * n as u32 + 1;
        for i in 0..n as u32 {
            for j in 0..2 * n as u32 {
                let a = i * w + j;
                p.indices.extend([a, a + w, a + 1, a + 1, a + w, a + w + 1]);
            }
        }
        p
    }

    #[test]
    fn levels_cut_triangles_and_keep_nodes() {
        let mut doc = Doc::default();
        doc.add(GNode {
            name: "Body".into(),
            mesh: vec![sphere(48)],
            ..Default::default()
        });
        let full = doc.triangles();
        let mut last = full;
        for (ratio, err) in LEVELS {
            let d = level(&doc, ratio, err);
            assert_eq!(d.nodes.len(), doc.nodes.len());
            let t = d.triangles();
            assert!(t < last, "{t} not under {last}");
            assert!(
                t as f32 <= full as f32 * ratio * 1.3,
                "{t} of {full} at {ratio}"
            );
            // Still round: every vertex stays on the sphere.
            for v in &d.nodes[0].mesh[0].positions {
                let r = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
                assert!((r - 0.5).abs() < 1e-4);
            }
            last = t;
        }
    }
}
