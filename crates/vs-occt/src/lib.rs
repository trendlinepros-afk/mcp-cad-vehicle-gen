//! OpenCascade-backed [`Kernel`]: real B-rep solids with fillets, chamfers
//! and booleans. OCCT errors come back as [`KernelError::Failed`], never as
//! aborts. Run it inside the worker process so a hang or crash in OCCT can't
//! take the app down.

use std::collections::HashMap;

use cxx::UniquePtr;
use vs_kernel::{
    Aabb, BooleanOp, EdgeSelector, Kernel, KernelError, KernelResult, Measure, Mesh, Profile,
    ShapeId, TessellationParams, Transform, Vec3,
};

#[cxx::bridge(namespace = "vs_occt")]
mod ffi {
    struct MeshOut {
        positions: Vec<f32>,
        normals: Vec<f32>,
        indices: Vec<u32>,
    }

    struct EdgeInfo {
        index: u32,
        degenerate: bool,
        straight: bool,
        start: [f64; 3],
        mid: [f64; 3],
        end: [f64; 3],
    }

    struct MeasureOut {
        volume: f64,
        min: [f64; 3],
        max: [f64; 3],
    }

    unsafe extern "C++" {
        include!("vs-occt/cpp/bridge.h");

        type Shape;

        fn occt_version() -> String;
        fn make_box(dx: f64, dy: f64, dz: f64) -> Result<UniquePtr<Shape>>;
        fn make_cylinder(radius: f64, height: f64) -> Result<UniquePtr<Shape>>;
        fn make_sphere(radius: f64) -> Result<UniquePtr<Shape>>;
        fn extrude_polygon(xy: &[f64], height: f64) -> Result<UniquePtr<Shape>>;
        fn transformed(s: &Shape, qt: &[f64]) -> Result<UniquePtr<Shape>>;
        fn boolean_op(a: &Shape, b: &Shape, op: u8) -> Result<UniquePtr<Shape>>;
        fn fillet_edges(s: &Shape, edges: &[u32], radius: f64) -> Result<UniquePtr<Shape>>;
        fn chamfer_edges(s: &Shape, edges: &[u32], distance: f64) -> Result<UniquePtr<Shape>>;
        fn edges(s: &Shape) -> Result<Vec<EdgeInfo>>;
        fn tessellate(s: &Shape, linear: f64, angular: f64) -> Result<MeshOut>;
        fn measure(s: &Shape) -> Result<MeasureOut>;
        fn to_brep(s: &Shape) -> Result<Vec<u8>>;
        fn from_brep(data: &[u8]) -> Result<UniquePtr<Shape>>;
    }
}

/// The OpenCascade version this build is linked against.
pub fn version() -> String {
    ffi::occt_version()
}

fn failed(e: cxx::Exception) -> KernelError {
    KernelError::Failed(e.what().to_owned())
}

fn check_positive(name: &'static str, v: f64) -> KernelResult<()> {
    if v.is_finite() && v > 0.0 {
        Ok(())
    } else {
        Err(KernelError::InvalidParameter {
            name,
            reason: format!("must be a positive finite number, got {v}"),
        })
    }
}

#[derive(Default)]
pub struct OcctKernel {
    next: u64,
    shapes: HashMap<ShapeId, UniquePtr<ffi::Shape>>,
}

impl OcctKernel {
    pub fn new() -> Self {
        Self::default()
    }

    fn insert(&mut self, s: UniquePtr<ffi::Shape>) -> ShapeId {
        self.next += 1;
        let id = ShapeId(self.next);
        self.shapes.insert(id, s);
        id
    }

    fn get(&self, id: ShapeId) -> KernelResult<&ffi::Shape> {
        self.shapes
            .get(&id)
            .and_then(|s| s.as_ref())
            .ok_or(KernelError::UnknownShape(id))
    }

    /// Free a shape that is no longer needed (generators building big
    /// assemblies call this to keep memory flat).
    pub fn release(&mut self, id: ShapeId) {
        self.shapes.remove(&id);
    }

    /// Resolve an edge selector to OCCT's 1-based edge indices.
    /// `All` resolves to an empty list, which the bridge treats as every edge.
    pub fn select_edges(&self, shape: ShapeId, sel: &EdgeSelector) -> KernelResult<Vec<u32>> {
        if matches!(sel, EdgeSelector::All) {
            return Ok(Vec::new());
        }
        if let EdgeSelector::Indices { indices } = sel {
            return Ok(indices.clone());
        }
        let edges = ffi::edges(self.get(shape)?).map_err(failed)?;
        let picked: Vec<u32> = edges
            .iter()
            .filter(|e| !e.degenerate)
            .filter(|e| match sel {
                EdgeSelector::ParallelTo {
                    axis,
                    tolerance_deg,
                } => {
                    if !e.straight {
                        return false;
                    }
                    let d = [
                        e.end[0] - e.start[0],
                        e.end[1] - e.start[1],
                        e.end[2] - e.start[2],
                    ];
                    let (dl, al) = (norm(d), norm(*axis));
                    if dl < 1e-12 || al < 1e-12 {
                        return false;
                    }
                    let cos = (dot(d, *axis) / (dl * al)).abs();
                    cos >= tolerance_deg.to_radians().cos()
                }
                EdgeSelector::Above { normal, offset } => [e.start, e.mid, e.end]
                    .iter()
                    .all(|p| dot(*p, *normal) >= *offset - 1e-9),
                EdgeSelector::All | EdgeSelector::Indices { .. } => unreachable!(),
            })
            .map(|e| e.index)
            .collect();
        if picked.is_empty() {
            return Err(KernelError::InvalidParameter {
                name: "edges",
                reason: "the selector matched no edges".into(),
            });
        }
        Ok(picked)
    }

    pub fn to_brep(&self, shape: ShapeId) -> KernelResult<Vec<u8>> {
        ffi::to_brep(self.get(shape)?).map_err(failed)
    }

    pub fn from_brep(&mut self, data: &[u8]) -> KernelResult<ShapeId> {
        let s = ffi::from_brep(data).map_err(failed)?;
        Ok(self.insert(s))
    }
}

fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn norm(a: Vec3) -> f64 {
    dot(a, a).sqrt()
}

impl Kernel for OcctKernel {
    fn name(&self) -> &'static str {
        "opencascade"
    }

    fn make_box(&mut self, size: Vec3) -> KernelResult<ShapeId> {
        check_positive("size.x", size[0])?;
        check_positive("size.y", size[1])?;
        check_positive("size.z", size[2])?;
        let s = ffi::make_box(size[0], size[1], size[2]).map_err(failed)?;
        Ok(self.insert(s))
    }

    fn make_cylinder(&mut self, radius: f64, height: f64) -> KernelResult<ShapeId> {
        check_positive("radius", radius)?;
        check_positive("height", height)?;
        let s = ffi::make_cylinder(radius, height).map_err(failed)?;
        Ok(self.insert(s))
    }

    fn make_sphere(&mut self, radius: f64) -> KernelResult<ShapeId> {
        check_positive("radius", radius)?;
        let s = ffi::make_sphere(radius).map_err(failed)?;
        Ok(self.insert(s))
    }

    fn extrude(&mut self, profile: &Profile, height: f64) -> KernelResult<ShapeId> {
        check_positive("height", height)?;
        if profile.points.len() < 3 {
            return Err(KernelError::InvalidParameter {
                name: "profile",
                reason: "needs at least 3 points".into(),
            });
        }
        let xy: Vec<f64> = profile.points.iter().flat_map(|p| [p[0], p[1]]).collect();
        let s = ffi::extrude_polygon(&xy, height).map_err(failed)?;
        Ok(self.insert(s))
    }

    fn transform(&mut self, shape: ShapeId, t: &Transform) -> KernelResult<ShapeId> {
        let [x, y, z, w] = t.rotation;
        let [tx, ty, tz] = t.translation;
        let s = ffi::transformed(self.get(shape)?, &[x, y, z, w, tx, ty, tz]).map_err(failed)?;
        Ok(self.insert(s))
    }

    fn boolean(&mut self, op: BooleanOp, a: ShapeId, b: ShapeId) -> KernelResult<ShapeId> {
        let code = match op {
            BooleanOp::Union => 0,
            BooleanOp::Cut => 1,
            BooleanOp::Intersect => 2,
        };
        let s = ffi::boolean_op(self.get(a)?, self.get(b)?, code).map_err(failed)?;
        Ok(self.insert(s))
    }

    fn fillet(
        &mut self,
        shape: ShapeId,
        edges: &EdgeSelector,
        radius: f64,
    ) -> KernelResult<ShapeId> {
        check_positive("radius", radius)?;
        let ids = self.select_edges(shape, edges)?;
        let s = ffi::fillet_edges(self.get(shape)?, &ids, radius).map_err(failed)?;
        Ok(self.insert(s))
    }

    fn chamfer(
        &mut self,
        shape: ShapeId,
        edges: &EdgeSelector,
        distance: f64,
    ) -> KernelResult<ShapeId> {
        check_positive("distance", distance)?;
        let ids = self.select_edges(shape, edges)?;
        let s = ffi::chamfer_edges(self.get(shape)?, &ids, distance).map_err(failed)?;
        Ok(self.insert(s))
    }

    fn tessellate(&self, shape: ShapeId, params: &TessellationParams) -> KernelResult<Mesh> {
        let m = ffi::tessellate(
            self.get(shape)?,
            params.linear_deflection,
            params.angular_deflection,
        )
        .map_err(failed)?;
        let triples = |v: Vec<f32>| v.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
        Ok(Mesh {
            positions: triples(m.positions),
            normals: triples(m.normals),
            indices: m.indices,
        })
    }

    fn measure(&self, shape: ShapeId) -> KernelResult<Measure> {
        let m = ffi::measure(self.get(shape)?).map_err(failed)?;
        Ok(Measure {
            volume: m.volume,
            bounds: Aabb {
                min: m.min,
                max: m.max,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol
    }

    #[test]
    fn reports_a_version() {
        assert!(version().starts_with('7'), "{}", version());
    }

    #[test]
    fn box_volume_and_bounds() {
        let mut k = OcctKernel::new();
        let b = k.make_box([2.0, 3.0, 4.0]).unwrap();
        let m = k.measure(b).unwrap();
        assert!(approx(m.volume, 24.0, 1e-9));
        assert!(approx(m.bounds.max[2], 4.0, 1e-6));
    }

    #[test]
    fn fillet_all_edges_removes_the_right_volume() {
        // Filleting all 12 edges of a cube with radius r removes
        // 12 * (r^2 - pi r^2 / 4) * (1 - 2r) of edge material and
        // 8 * (r^3 - (4/3 pi r^3)/8) at the corners.
        let (a, r) = (1.0f64, 0.1f64);
        let mut k = OcctKernel::new();
        let b = k.make_box([a; 3]).unwrap();
        let f = k.fillet(b, &EdgeSelector::All, r).unwrap();
        let expected = a.powi(3)
            - 12.0 * (r * r - std::f64::consts::PI * r * r / 4.0) * (a - 2.0 * r)
            - 8.0 * (r.powi(3) - std::f64::consts::PI * r.powi(3) / 6.0);
        let v = k.measure(f).unwrap().volume;
        assert!(approx(v, expected, 1e-6), "{v} vs {expected}");
    }

    #[test]
    fn chamfer_only_vertical_edges() {
        let mut k = OcctKernel::new();
        let b = k.make_box([1.0; 3]).unwrap();
        let sel = EdgeSelector::ParallelTo {
            axis: [0.0, 0.0, 1.0],
            tolerance_deg: 1.0,
        };
        assert_eq!(k.select_edges(b, &sel).unwrap().len(), 4);
        let c = k.chamfer(b, &sel, 0.1).unwrap();
        // Four corner prisms of 0.1 x 0.1 / 2 x 1 removed.
        assert!(approx(
            k.measure(c).unwrap().volume,
            1.0 - 4.0 * 0.005,
            1e-9
        ));
    }

    #[test]
    fn booleans() {
        let mut k = OcctKernel::new();
        let a = k.make_box([2.0, 1.0, 1.0]).unwrap();
        let b = k.make_box([1.0, 1.0, 1.0]).unwrap();
        let b = k
            .transform(b, &Transform::translation([1.5, 0.0, 0.0]))
            .unwrap();
        let cut = k.boolean(BooleanOp::Cut, a, b).unwrap();
        assert!(approx(k.measure(cut).unwrap().volume, 1.5, 1e-9));
        let fused = k.boolean(BooleanOp::Union, a, b).unwrap();
        assert!(approx(k.measure(fused).unwrap().volume, 2.5, 1e-9));
    }

    #[test]
    fn tessellation_is_closed_and_outward() {
        let mut k = OcctKernel::new();
        let c = k.make_cylinder(0.5, 2.0).unwrap();
        let f = k.fillet(c, &EdgeSelector::All, 0.05).unwrap();
        let mesh = k.tessellate(f, &TessellationParams::default()).unwrap();
        let exact = k.measure(f).unwrap().volume;
        assert!(mesh.triangle_count() > 100);
        assert!(
            approx(mesh.volume(), exact, exact * 0.01),
            "{} vs {exact}",
            mesh.volume()
        );
        assert_eq!(mesh.normals.len(), mesh.positions.len());
    }

    #[test]
    fn non_convex_extrusion() {
        let mut k = OcctKernel::new();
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
        assert!(approx(k.measure(s).unwrap().volume, 3.0, 1e-9));
    }

    #[test]
    fn errors_are_results_not_crashes() {
        let mut k = OcctKernel::new();
        let b = k.make_box([1.0; 3]).unwrap();
        // A fillet radius bigger than the box cannot be built.
        let e = k.fillet(b, &EdgeSelector::All, 0.8).unwrap_err();
        assert!(matches!(e, KernelError::Failed(_)), "{e:?}");
        // A self-intersecting polygon.
        let bow = Profile {
            points: vec![[0.0, 0.0], [1.0, 1.0], [1.0, 0.0], [0.0, 1.0]],
        };
        let _ = k.extrude(&bow, 1.0); // may succeed or fail, must not abort
    }

    #[test]
    fn brep_round_trip() {
        let mut k = OcctKernel::new();
        let b = k.make_box([1.0, 2.0, 3.0]).unwrap();
        let bytes = k.to_brep(b).unwrap();
        let back = k.from_brep(&bytes).unwrap();
        assert!(approx(k.measure(back).unwrap().volume, 6.0, 1e-9));
    }
}
