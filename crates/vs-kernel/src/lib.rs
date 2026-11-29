//! The one geometry interface in Vehicle Studio.
//!
//! Part generators never call a CAD library directly; they build through the
//! [`Kernel`] trait. The production implementation wraps OpenCascade (in its
//! own crate, run inside isolated worker processes). [`preview::PreviewKernel`]
//! is a small pure-Rust implementation used for tests and as a fallback when
//! the OpenCascade worker is unavailable: it supports primitives, transforms,
//! tessellation and measurement, and reports [`KernelError::Unsupported`] for
//! operations that need a real B-rep kernel (fillets, chamfers, booleans).

pub mod math;
pub mod mesh;
pub mod preview;

pub use math::{Aabb, Transform, Vec3};
pub use mesh::Mesh;

use serde::{Deserialize, Serialize};

/// Opaque handle to a shape owned by a kernel instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ShapeId(pub u64);

/// Which edges of a shape an edge operation (fillet, chamfer) applies to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EdgeSelector {
    /// Every edge of the shape.
    All,
    /// Edges whose direction is parallel to `axis` (within `tolerance_deg`).
    ParallelTo { axis: Vec3, tolerance_deg: f64 },
    /// Edges lying entirely on the side of the plane `dot(p, normal) >= offset`.
    Above { normal: Vec3, offset: f64 },
    /// Edges chosen explicitly by the kernel's own stable edge indices.
    Indices { indices: Vec<u32> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BooleanOp {
    Union,
    Cut,
    Intersect,
}

/// A closed 2-D profile in the XY plane, used for extrusions and sweeps.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    /// Polygon vertices in order (counter-clockwise), in metres.
    pub points: Vec<[f64; 2]>,
}

/// Mass properties and bounds of a shape.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Measure {
    pub volume: f64,
    pub bounds: Aabb,
}

/// Tessellation quality controls.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TessellationParams {
    /// Maximum distance between the mesh and the true surface, in metres.
    pub linear_deflection: f64,
    /// Maximum angle between adjacent facet normals, in radians.
    pub angular_deflection: f64,
}

impl Default for TessellationParams {
    fn default() -> Self {
        Self {
            linear_deflection: 0.001,
            angular_deflection: 0.35,
        }
    }
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum KernelError {
    #[error("unknown shape {0:?}")]
    UnknownShape(ShapeId),
    #[error("invalid parameter `{name}`: {reason}")]
    InvalidParameter { name: &'static str, reason: String },
    #[error("operation `{0}` is not supported by this kernel")]
    Unsupported(&'static str),
    #[error("kernel operation failed: {0}")]
    Failed(String),
}

pub type KernelResult<T> = Result<T, KernelError>;

/// Every geometry operation a part generator may use. All lengths are metres.
pub trait Kernel {
    /// Human-readable kernel name, recorded in export provenance.
    fn name(&self) -> &'static str;

    /// Axis-aligned box with one corner at the origin.
    fn make_box(&mut self, size: Vec3) -> KernelResult<ShapeId>;
    /// Cylinder along +Z with its base centred on the origin.
    fn make_cylinder(&mut self, radius: f64, height: f64) -> KernelResult<ShapeId>;
    /// Sphere centred on the origin.
    fn make_sphere(&mut self, radius: f64) -> KernelResult<ShapeId>;
    /// Extrude a closed XY profile along +Z.
    fn extrude(&mut self, profile: &Profile, height: f64) -> KernelResult<ShapeId>;

    /// Return a new shape: `shape` with `transform` applied.
    fn transform(&mut self, shape: ShapeId, transform: &Transform) -> KernelResult<ShapeId>;
    fn boolean(&mut self, op: BooleanOp, a: ShapeId, b: ShapeId) -> KernelResult<ShapeId>;
    fn fillet(
        &mut self,
        shape: ShapeId,
        edges: &EdgeSelector,
        radius: f64,
    ) -> KernelResult<ShapeId>;
    fn chamfer(
        &mut self,
        shape: ShapeId,
        edges: &EdgeSelector,
        distance: f64,
    ) -> KernelResult<ShapeId>;

    fn tessellate(&self, shape: ShapeId, params: &TessellationParams) -> KernelResult<Mesh>;
    fn measure(&self, shape: ShapeId) -> KernelResult<Measure>;
}

pub(crate) fn require_positive(name: &'static str, value: f64) -> KernelResult<()> {
    if value.is_finite() && value > 0.0 {
        Ok(())
    } else {
        Err(KernelError::InvalidParameter {
            name,
            reason: format!("must be a positive finite number, got {value}"),
        })
    }
}
