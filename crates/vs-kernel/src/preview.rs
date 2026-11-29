//! A small pure-Rust kernel that represents every shape as a closed mesh.
//!
//! It exists so part generators, the parametric engine and the viewport can be
//! developed and tested without OpenCascade. It is exact for boxes and
//! extrusions, faceted for cylinders, and refuses B-rep-only operations.

use std::collections::HashMap;
use std::f64::consts::TAU;

use crate::{
    require_positive, Aabb, BooleanOp, EdgeSelector, Kernel, KernelError, KernelResult, Measure,
    Mesh, Profile, ShapeId, TessellationParams, Transform, Vec3,
};

#[derive(Debug, Clone)]
enum Solid {
    /// A right prism: a closed CCW polygon in XY extruded along +Z, then placed.
    Prism {
        profile: Vec<[f64; 2]>,
        height: f64,
        placement: Transform,
    },
    /// A sphere, then placed.
    Sphere { radius: f64, placement: Transform },
    /// A cylinder along +Z, then placed.
    Cylinder {
        radius: f64,
        height: f64,
        placement: Transform,
    },
}

#[derive(Debug, Default)]
pub struct PreviewKernel {
    next_id: u64,
    shapes: HashMap<ShapeId, Solid>,
}

impl PreviewKernel {
    pub fn new() -> Self {
        Self::default()
    }

    fn insert(&mut self, solid: Solid) -> ShapeId {
        self.next_id += 1;
        let id = ShapeId(self.next_id);
        self.shapes.insert(id, solid);
        id
    }

    fn get(&self, id: ShapeId) -> KernelResult<&Solid> {
        self.shapes.get(&id).ok_or(KernelError::UnknownShape(id))
    }
}

fn compose(outer: &Transform, inner: &Transform) -> Transform {
    // (outer ∘ inner)(p) = outer.rot * (inner.rot * p + inner.t) + outer.t
    let [ax, ay, az, aw] = outer.rotation;
    let [bx, by, bz, bw] = inner.rotation;
    let rotation = [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ];
    Transform {
        rotation,
        translation: outer.apply_point(inner.translation),
    }
}

fn polygon_area(points: &[[f64; 2]]) -> f64 {
    let n = points.len();
    (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        / 2.0
}

/// Triangulate a simple CCW polygon by ear clipping. Returns index triples.
/// Works for convex and non-convex (but non-self-intersecting) outlines.
pub(crate) fn triangulate(points: &[[f64; 2]]) -> Vec<[u32; 3]> {
    let cross = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let mut idx: Vec<usize> = (0..points.len()).collect();
    let mut tris = Vec::with_capacity(points.len().saturating_sub(2));
    while idx.len() > 3 {
        let n = idx.len();
        let ear = (0..n).find(|&i| {
            let (ia, ib, ic) = (idx[(i + n - 1) % n], idx[i], idx[(i + 1) % n]);
            let (a, b, c) = (points[ia], points[ib], points[ic]);
            cross(a, b, c) > 1e-15
                && !idx.iter().any(|&j| {
                    j != ia
                        && j != ib
                        && j != ic
                        && cross(a, b, points[j]) >= 0.0
                        && cross(b, c, points[j]) >= 0.0
                        && cross(c, a, points[j]) >= 0.0
                })
        });
        let Some(i) = ear else {
            break; // degenerate input: fall back to a fan for what is left
        };
        tris.push([
            idx[(i + n - 1) % n] as u32,
            idx[i] as u32,
            idx[(i + 1) % n] as u32,
        ]);
        idx.remove(i);
    }
    for i in 1..idx.len().saturating_sub(1) {
        tris.push([idx[0] as u32, idx[i] as u32, idx[i + 1] as u32]);
    }
    tris
}

/// Prism mesh with flat-shaded side quads and ear-clipped caps.
fn prism_mesh(profile: &[[f64; 2]], height: f64) -> Mesh {
    let mut m = Mesh::default();
    let n = profile.len();
    let v = |p: [f64; 2], z: f64| [p[0] as f32, p[1] as f32, z as f32];

    // Caps.
    let tris = triangulate(profile);
    for (z, normal, flip) in [
        (0.0, [0.0, 0.0, -1.0], true),
        (height, [0.0, 0.0, 1.0], false),
    ] {
        let base = m.positions.len() as u32;
        for &p in profile {
            m.positions.push(v(p, z));
            m.normals.push(normal);
        }
        for &[a, b, c] in &tris {
            if flip {
                m.indices.extend([base + a, base + c, base + b]);
            } else {
                m.indices.extend([base + a, base + b, base + c]);
            }
        }
    }
    // Sides.
    for i in 0..n {
        let (a, b) = (profile[i], profile[(i + 1) % n]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = (dx * dx + dy * dy).sqrt().max(f64::MIN_POSITIVE);
        let normal = [(dy / len) as f32, (-dx / len) as f32, 0.0];
        let base = m.positions.len() as u32;
        m.positions
            .extend([v(a, 0.0), v(b, 0.0), v(b, height), v(a, height)]);
        m.normals.extend([normal; 4]);
        m.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    m
}

fn sphere_mesh(radius: f64, params: &TessellationParams) -> Mesh {
    let seg = cylinder_segments(radius, params).max(8);
    let rings = (seg / 2).max(4);
    let mut m = Mesh::default();
    for i in 0..=rings {
        let phi = std::f64::consts::PI * i as f64 / rings as f64;
        for j in 0..=seg {
            let th = TAU * j as f64 / seg as f64;
            let n = [phi.sin() * th.cos(), phi.sin() * th.sin(), phi.cos()];
            m.positions.push([
                (n[0] * radius) as f32,
                (n[1] * radius) as f32,
                (n[2] * radius) as f32,
            ]);
            m.normals.push([n[0] as f32, n[1] as f32, n[2] as f32]);
        }
    }
    let w = seg as u32 + 1;
    for i in 0..rings as u32 {
        for j in 0..seg as u32 {
            let (a, b) = (i * w + j, i * w + j + 1);
            let (c, d) = (a + w, b + w);
            m.indices.extend([a, c, b, b, c, d]);
        }
    }
    m
}

fn cylinder_segments(radius: f64, params: &TessellationParams) -> usize {
    // Chord sagitta r(1 - cos(θ/2)) <= linear deflection, and θ <= angular deflection.
    let by_angle = (TAU / params.angular_deflection.max(1e-3)).ceil();
    let ratio = (1.0 - params.linear_deflection / radius).clamp(-1.0, 1.0);
    let by_chord = (TAU / (2.0 * ratio.acos()).max(1e-6)).ceil();
    (by_angle.max(by_chord) as usize).clamp(8, 512)
}

impl Kernel for PreviewKernel {
    fn name(&self) -> &'static str {
        "preview"
    }

    fn make_box(&mut self, size: Vec3) -> KernelResult<ShapeId> {
        require_positive("size.x", size[0])?;
        require_positive("size.y", size[1])?;
        require_positive("size.z", size[2])?;
        Ok(self.insert(Solid::Prism {
            profile: vec![
                [0.0, 0.0],
                [size[0], 0.0],
                [size[0], size[1]],
                [0.0, size[1]],
            ],
            height: size[2],
            placement: Transform::IDENTITY,
        }))
    }

    fn make_cylinder(&mut self, radius: f64, height: f64) -> KernelResult<ShapeId> {
        require_positive("radius", radius)?;
        require_positive("height", height)?;
        Ok(self.insert(Solid::Cylinder {
            radius,
            height,
            placement: Transform::IDENTITY,
        }))
    }

    fn make_sphere(&mut self, radius: f64) -> KernelResult<ShapeId> {
        require_positive("radius", radius)?;
        Ok(self.insert(Solid::Sphere {
            radius,
            placement: Transform::IDENTITY,
        }))
    }

    fn extrude(&mut self, profile: &Profile, height: f64) -> KernelResult<ShapeId> {
        require_positive("height", height)?;
        if profile.points.len() < 3 {
            return Err(KernelError::InvalidParameter {
                name: "profile",
                reason: "needs at least 3 points".into(),
            });
        }
        let mut points = profile.points.clone();
        let area = polygon_area(&points);
        if area.abs() < 1e-12 {
            return Err(KernelError::InvalidParameter {
                name: "profile",
                reason: "has zero area".into(),
            });
        }
        if area < 0.0 {
            points.reverse();
        }
        Ok(self.insert(Solid::Prism {
            profile: points,
            height,
            placement: Transform::IDENTITY,
        }))
    }

    fn transform(&mut self, shape: ShapeId, t: &Transform) -> KernelResult<ShapeId> {
        let solid = match self.get(shape)?.clone() {
            Solid::Prism {
                profile,
                height,
                placement,
            } => Solid::Prism {
                profile,
                height,
                placement: compose(t, &placement),
            },
            Solid::Cylinder {
                radius,
                height,
                placement,
            } => Solid::Cylinder {
                radius,
                height,
                placement: compose(t, &placement),
            },
            Solid::Sphere { radius, placement } => Solid::Sphere {
                radius,
                placement: compose(t, &placement),
            },
        };
        Ok(self.insert(solid))
    }

    fn boolean(&mut self, _: BooleanOp, _: ShapeId, _: ShapeId) -> KernelResult<ShapeId> {
        Err(KernelError::Unsupported("boolean"))
    }

    fn fillet(&mut self, _: ShapeId, _: &EdgeSelector, _: f64) -> KernelResult<ShapeId> {
        Err(KernelError::Unsupported("fillet"))
    }

    fn chamfer(&mut self, _: ShapeId, _: &EdgeSelector, _: f64) -> KernelResult<ShapeId> {
        Err(KernelError::Unsupported("chamfer"))
    }

    fn tessellate(&self, shape: ShapeId, params: &TessellationParams) -> KernelResult<Mesh> {
        Ok(match self.get(shape)? {
            Solid::Sphere { radius, placement } => {
                sphere_mesh(*radius, params).transformed(placement)
            }
            Solid::Prism {
                profile,
                height,
                placement,
            } => prism_mesh(profile, *height).transformed(placement),
            Solid::Cylinder {
                radius,
                height,
                placement,
            } => {
                let n = cylinder_segments(*radius, params);
                let ring: Vec<[f64; 2]> = (0..n)
                    .map(|i| {
                        let a = TAU * i as f64 / n as f64;
                        [radius * a.cos(), radius * a.sin()]
                    })
                    .collect();
                prism_mesh(&ring, *height).transformed(placement)
            }
        })
    }

    fn measure(&self, shape: ShapeId) -> KernelResult<Measure> {
        let solid = self.get(shape)?;
        if let Solid::Sphere { radius, placement } = solid {
            let c = placement.translation;
            return Ok(Measure {
                volume: 4.0 / 3.0 * std::f64::consts::PI * radius.powi(3),
                bounds: Aabb {
                    min: [c[0] - radius, c[1] - radius, c[2] - radius],
                    max: [c[0] + radius, c[1] + radius, c[2] + radius],
                },
            });
        }
        let (volume, placement, corners): (f64, &Transform, Vec<Vec3>) = match solid {
            Solid::Prism {
                profile,
                height,
                placement,
            } => (
                polygon_area(profile) * height,
                placement,
                profile
                    .iter()
                    .flat_map(|p| [[p[0], p[1], 0.0], [p[0], p[1], *height]])
                    .collect(),
            ),
            Solid::Cylinder {
                radius,
                height,
                placement,
            } => {
                // Exact bounds of a placed cylinder: the two cap circles.
                let axis = placement.apply_vector([0.0, 0.0, 1.0]);
                let c0 = placement.translation;
                let c1 = placement.apply_point([0.0, 0.0, *height]);
                let mut min = [0.0; 3];
                let mut max = [0.0; 3];
                for i in 0..3 {
                    let e = radius * (1.0 - axis[i] * axis[i]).max(0.0).sqrt();
                    min[i] = c0[i].min(c1[i]) - e;
                    max[i] = c0[i].max(c1[i]) + e;
                }
                return Ok(Measure {
                    volume: std::f64::consts::PI * radius * radius * height,
                    bounds: Aabb { min, max },
                });
            }
            Solid::Sphere { .. } => unreachable!("handled above"),
        };
        let bounds = Aabb::from_points(corners.into_iter().map(|c| placement.apply_point(c)))
            .expect("prism has corners");
        Ok(Measure { volume, bounds })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol
    }

    #[test]
    fn box_measure_and_mesh_agree() {
        let mut k = PreviewKernel::new();
        let b = k.make_box([2.0, 3.0, 4.0]).unwrap();
        let m = k.measure(b).unwrap();
        assert!(approx(m.volume, 24.0, 1e-12));
        assert_eq!(m.bounds.size(), [2.0, 3.0, 4.0]);
        let mesh = k.tessellate(b, &TessellationParams::default()).unwrap();
        assert_eq!(mesh.triangle_count(), 12);
        assert!(approx(mesh.volume(), 24.0, 1e-5));
    }

    #[test]
    fn cylinder_mesh_converges_to_true_volume() {
        let mut k = PreviewKernel::new();
        let c = k.make_cylinder(0.5, 2.0).unwrap();
        let exact = k.measure(c).unwrap().volume;
        let mesh = k.tessellate(c, &TessellationParams::default()).unwrap();
        assert!(mesh.volume() < exact);
        assert!(approx(mesh.volume(), exact, exact * 0.01));
    }

    #[test]
    fn rotated_cylinder_bounds() {
        let mut k = PreviewKernel::new();
        let c = k.make_cylinder(0.1, 1.0).unwrap();
        // Lay the cylinder along +X.
        let t = Transform::rotation([0.0, 1.0, 0.0], std::f64::consts::FRAC_PI_2);
        let c = k.transform(c, &t).unwrap();
        let b = k.measure(c).unwrap().bounds;
        assert!(approx(b.min[0], 0.0, 1e-9) && approx(b.max[0], 1.0, 1e-9));
        assert!(approx(b.size()[1], 0.2, 1e-9) && approx(b.size()[2], 0.2, 1e-9));
    }

    #[test]
    fn clockwise_profile_is_normalised() {
        let mut k = PreviewKernel::new();
        let cw = Profile {
            points: vec![[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]],
        };
        let s = k.extrude(&cw, 1.0).unwrap();
        let mesh = k.tessellate(s, &TessellationParams::default()).unwrap();
        assert!(approx(mesh.volume(), 1.0, 1e-5));
    }

    #[test]
    fn non_convex_profile_volume_is_exact() {
        // An L-shape: 2x2 square minus a 1x1 corner = area 3.
        let mut k = PreviewKernel::new();
        let l = Profile {
            points: vec![
                [0.0, 0.0],
                [2.0, 0.0],
                [2.0, 1.0],
                [1.0, 1.0],
                [1.0, 2.0],
                [0.0, 2.0],
            ],
        };
        let s = k.extrude(&l, 1.0).unwrap();
        assert!(approx(k.measure(s).unwrap().volume, 3.0, 1e-12));
        let mesh = k.tessellate(s, &TessellationParams::default()).unwrap();
        assert!(approx(mesh.volume(), 3.0, 1e-5));
    }

    #[test]
    fn brep_operations_are_refused_not_faked() {
        let mut k = PreviewKernel::new();
        let b = k.make_box([1.0; 3]).unwrap();
        assert_eq!(
            k.fillet(b, &EdgeSelector::All, 0.01),
            Err(KernelError::Unsupported("fillet"))
        );
    }

    #[test]
    fn invalid_dimensions_are_rejected() {
        let mut k = PreviewKernel::new();
        assert!(matches!(
            k.make_box([1.0, -1.0, 1.0]),
            Err(KernelError::InvalidParameter { name: "size.y", .. })
        ));
        assert!(k.make_cylinder(f64::NAN, 1.0).is_err());
    }
}
