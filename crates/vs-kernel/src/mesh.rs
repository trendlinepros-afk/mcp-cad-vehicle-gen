use serde::{Deserialize, Serialize};

use crate::{Aabb, Transform};

/// Indexed triangle mesh, the output of tessellation and the input to LODs,
/// the viewport and export.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Mesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
}

impl Mesh {
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    pub fn bounds(&self) -> Option<Aabb> {
        Aabb::from_points(
            self.positions
                .iter()
                .map(|p| [p[0] as f64, p[1] as f64, p[2] as f64]),
        )
    }

    /// Append `other`, offsetting its indices.
    pub fn append(&mut self, other: &Mesh) {
        let base = self.positions.len() as u32;
        self.positions.extend_from_slice(&other.positions);
        self.normals.extend_from_slice(&other.normals);
        self.indices.extend(other.indices.iter().map(|i| i + base));
    }

    pub fn transformed(&self, t: &Transform) -> Mesh {
        let f = |v: [f32; 3]| [v[0] as f64, v[1] as f64, v[2] as f64];
        let g = |v: [f64; 3]| [v[0] as f32, v[1] as f32, v[2] as f32];
        Mesh {
            positions: self
                .positions
                .iter()
                .map(|&p| g(t.apply_point(f(p))))
                .collect(),
            normals: self
                .normals
                .iter()
                .map(|&n| g(t.apply_vector(f(n))))
                .collect(),
            indices: self.indices.clone(),
        }
    }

    /// Signed volume of a closed, outward-facing mesh.
    pub fn volume(&self) -> f64 {
        self.indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|tri| {
                let p = |i: u32| {
                    let v = self.positions[i as usize];
                    [v[0] as f64, v[1] as f64, v[2] as f64]
                };
                let (a, b, c) = (p(tri[0]), p(tri[1]), p(tri[2]));
                (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                    + a[2] * (b[0] * c[1] - b[1] * c[0]))
                    / 6.0
            })
            .sum()
    }
}
