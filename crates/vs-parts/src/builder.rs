//! Helpers shared by part generators: shapes in machine axes and per-node
//! mesh assembly.
//!
//! Machine axes (same as Unreal): X forward, Y left, Z up, metres. "Side"
//! profiles are drawn in (u, v) = (forward, up) and extruded across Y.

use std::f64::consts::PI;

use vs_kernel::{Kernel, KernelError, Profile, ShapeId, TessellationParams, Transform};
use vs_scene::{Hose, Joint, Material, MeshData, Node, Scene, Surface, TrackPath};

#[derive(Debug, PartialEq)]
pub enum BuildError {
    /// A parameter is out of range; the message names it and the limit.
    Param(String),
    Kernel(KernelError),
}

impl std::fmt::Display for BuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BuildError::Param(m) => write!(f, "invalid parameter: {m}"),
            BuildError::Kernel(e) => write!(f, "geometry error: {e}"),
        }
    }
}

impl std::error::Error for BuildError {}

impl From<KernelError> for BuildError {
    fn from(e: KernelError) -> Self {
        BuildError::Kernel(e)
    }
}

pub type BuildResult<T> = Result<T, BuildError>;

/// Convert an sRGB colour (0-1) to linear space for rendering.
pub fn srgb_to_linear(c: [f32; 3]) -> [f32; 3] {
    c.map(|v| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    })
}

/// True when no two non-adjacent edges of the closed outline cross (a
/// crossing outline makes a broken or hollow solid).
pub fn is_simple(pts: &[[f64; 2]]) -> bool {
    let n = pts.len();
    let cross = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    for i in 0..n {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        for j in (i + 2)..n {
            if i == 0 && j == n - 1 {
                continue; // adjacent through the closing edge
            }
            let (c, d) = (pts[j], pts[(j + 1) % n]);
            let (d1, d2) = (cross(a, b, c), cross(a, b, d));
            let (d3, d4) = (cross(c, d, a), cross(c, d, b));
            if d1 * d2 < -1e-12 && d3 * d4 < -1e-12 {
                return false;
            }
        }
    }
    true
}

fn check_outline(pts: &[[f64; 2]]) -> BuildResult<()> {
    if is_simple(pts) {
        Ok(())
    } else {
        Err(BuildError::Param(format!(
            "outline crosses itself (first point {:?}); it would make a broken solid",
            pts.first()
        )))
    }
}

/// Prism from a side profile (u forward, v up), spanning `y_min..y_min+width`.
pub fn side_prism<K: Kernel>(
    k: &mut K,
    uv: &[[f64; 2]],
    y_min: f64,
    width: f64,
) -> BuildResult<ShapeId> {
    check_outline(uv)?;
    let s = k.extrude(
        &Profile {
            points: uv.to_vec(),
        },
        width,
    )?;
    // Rotate +90° about X: (x, y, z) -> (x, -z, y); the extrusion now spans y in [-width, 0].
    let r = Transform::rotation([1.0, 0.0, 0.0], PI / 2.0);
    let s = k.transform(s, &r)?;
    Ok(k.transform(s, &Transform::translation([0.0, y_min + width, 0.0]))?)
}

/// Prism from a top-view profile (x, y), spanning `z_min..z_min+height`.
pub fn top_prism<K: Kernel>(
    k: &mut K,
    xy: &[[f64; 2]],
    z_min: f64,
    height: f64,
) -> BuildResult<ShapeId> {
    check_outline(xy)?;
    let s = k.extrude(
        &Profile {
            points: xy.to_vec(),
        },
        height,
    )?;
    Ok(k.transform(s, &Transform::translation([0.0, 0.0, z_min]))?)
}

/// Axis-aligned box from its min corner and size.
pub fn block<K: Kernel>(k: &mut K, min: [f64; 3], size: [f64; 3]) -> BuildResult<ShapeId> {
    let s = k.make_box(size)?;
    Ok(k.transform(s, &Transform::translation(min))?)
}

/// Cylinder along +Y, centred on (x, z), spanning `y_min..y_min+length`.
pub fn pin_y<K: Kernel>(
    k: &mut K,
    x: f64,
    z: f64,
    y_min: f64,
    length: f64,
    radius: f64,
) -> BuildResult<ShapeId> {
    let s = k.make_cylinder(radius, length)?;
    // Rotate -90° about X maps +Z to +Y.
    let s = k.transform(s, &Transform::rotation([1.0, 0.0, 0.0], -PI / 2.0))?;
    Ok(k.transform(s, &Transform::translation([x, y_min, z]))?)
}

/// Cylinder along +X from the local origin, offset sideways to `y`.
pub fn rod_x<K: Kernel>(
    k: &mut K,
    x0: f64,
    y: f64,
    length: f64,
    radius: f64,
) -> BuildResult<ShapeId> {
    let s = k.make_cylinder(radius, length)?;
    // Rotate +90° about Y maps +Z to +X.
    let s = k.transform(s, &Transform::rotation([0.0, 1.0, 0.0], PI / 2.0))?;
    Ok(k.transform(s, &Transform::translation([x0, y, 0.0]))?)
}

/// Cylinder of `radius` from point `a` to point `b` (any direction).
pub fn tube<K: Kernel>(k: &mut K, a: [f64; 3], b: [f64; 3], radius: f64) -> BuildResult<ShapeId> {
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if len < 1e-9 {
        return Err(BuildError::Param("tube endpoints coincide".into()));
    }
    let s = k.make_cylinder(radius, len)?;
    // Rotate +Z onto d: axis = Z x d, angle = acos(d.z / len).
    let axis = [-d[1], d[0], 0.0];
    let al = (axis[0] * axis[0] + axis[1] * axis[1]).sqrt();
    let s = if al > 1e-12 {
        let angle = (d[2] / len).clamp(-1.0, 1.0).acos();
        k.transform(s, &Transform::rotation(axis, angle))?
    } else if d[2] < 0.0 {
        k.transform(s, &Transform::rotation([1.0, 0.0, 0.0], PI))?
    } else {
        s
    };
    Ok(k.transform(s, &Transform::translation(a))?)
}

/// Sphere of `radius` at `c`.
pub fn ball<K: Kernel>(k: &mut K, c: [f64; 3], radius: f64) -> BuildResult<ShapeId> {
    let s = k.make_sphere(radius)?;
    Ok(k.transform(s, &Transform::translation(c))?)
}

/// Vertical cylinder standing on (x, y, z_min).
pub fn post_z<K: Kernel>(
    k: &mut K,
    x: f64,
    y: f64,
    z_min: f64,
    height: f64,
    radius: f64,
) -> BuildResult<ShapeId> {
    let s = k.make_cylinder(radius, height)?;
    Ok(k.transform(s, &Transform::translation([x, y, z_min]))?)
}

/// Round every edge of `shape` with `radius`, falling back to a chamfer and
/// then to the sharp shape when the kernel can't (the preview kernel can't
/// fillet; OpenCascade may refuse a radius on tiny features).
pub fn soften<K: Kernel>(k: &mut K, shape: ShapeId, radius: f64) -> ShapeId {
    use vs_kernel::EdgeSelector;
    // Big radii first; smaller if the geometry can't take it; chamfer last.
    for f in [1.0, 0.6, 0.35] {
        if let Ok(s) = k.fillet(shape, &EdgeSelector::All, radius * f) {
            return s;
        }
    }
    k.chamfer(shape, &EdgeSelector::All, radius * 0.3)
        .unwrap_or(shape)
}

/// Points on a circular arc from angle `a0` to `a1` (radians), inclusive.
pub fn arc(center: [f64; 2], radius: f64, a0: f64, a1: f64, segments: usize) -> Vec<[f64; 2]> {
    (0..=segments)
        .map(|i| {
            let a = a0 + (a1 - a0) * i as f64 / segments as f64;
            [center[0] + radius * a.cos(), center[1] + radius * a.sin()]
        })
        .collect()
}

/// Outline of a thick bar following `path`, with half-thickness interpolated
/// from `half[0]` at the start to `half[1]` at the end, mitred corners and
/// round ends (like a boom or stick seen from the side).
pub fn thick_path(path: &[[f64; 2]], half: [f64; 2], end_segments: usize) -> Vec<[f64; 2]> {
    let n = path.len();
    assert!(n >= 2, "path needs two points");
    let seg_dir = |i: usize| {
        let (a, b) = (path[i], path[i + 1]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l = (dx * dx + dy * dy).sqrt();
        [dx / l, dy / l]
    };
    // Cumulative length for the taper.
    let mut acc = vec![0.0];
    for i in 0..n - 1 {
        let (a, b) = (path[i], path[i + 1]);
        acc.push(acc[i] + ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt());
    }
    let total = acc[n - 1];
    let h = |i: usize| half[0] + (half[1] - half[0]) * acc[i] / total;
    // Offset normal at each vertex (mitre).
    let normal_at = |i: usize| -> [f64; 2] {
        let d = if i == 0 {
            seg_dir(0)
        } else if i == n - 1 {
            seg_dir(n - 2)
        } else {
            let (a, b) = (seg_dir(i - 1), seg_dir(i));
            let m = [a[0] + b[0], a[1] + b[1]];
            let l = (m[0] * m[0] + m[1] * m[1]).sqrt();
            let m = [m[0] / l, m[1] / l];
            // Scale so the offset edges stay at full thickness.
            let cos = m[0] * a[0] + m[1] * a[1];
            return [-m[1] / cos.max(0.3), m[0] / cos.max(0.3)];
        };
        [-d[1], d[0]]
    };
    let mut out = Vec::new();
    // Right side (below the path), start to end.
    for (i, p) in path.iter().enumerate() {
        let nn = normal_at(i);
        out.push([p[0] - nn[0] * h(i), p[1] - nn[1] * h(i)]);
    }
    // Round end cap.
    let d = seg_dir(n - 2);
    let a = d[1].atan2(d[0]);
    let cap = arc(
        path[n - 1],
        h(n - 1),
        a - PI / 2.0,
        a + PI / 2.0,
        end_segments,
    );
    out.extend(&cap[1..cap.len() - 1]);
    // Left side, end to start.
    for i in (0..n).rev() {
        let nn = normal_at(i);
        out.push([path[i][0] + nn[0] * h(i), path[i][1] + nn[1] * h(i)]);
    }
    let d = seg_dir(0);
    let a = d[1].atan2(d[0]);
    let cap = arc(
        path[0],
        h(0),
        a + PI / 2.0,
        a + 3.0 * PI / 2.0,
        end_segments,
    );
    out.extend(&cap[1..cap.len() - 1]);
    out
}

/// Collects shapes per material and tessellates them into one node.
pub struct NodeBuilder {
    pub node: Node,
    pending: Vec<(usize, ShapeId)>,
    meshes: Vec<(usize, MeshData)>,
}

impl NodeBuilder {
    pub fn new(name: &str, parent: Option<usize>, origin: [f64; 3], joint: Joint) -> Self {
        Self {
            node: Node {
                name: name.into(),
                parent,
                origin: origin.map(|v| v as f32),
                joint,
                surfaces: Vec::new(),
            },
            pending: Vec::new(),
            meshes: Vec::new(),
        }
    }

    pub fn add(&mut self, material: usize, shape: ShapeId) -> &mut Self {
        self.pending.push((material, shape));
        self
    }

    /// Add an already tessellated mesh (repeated parts such as track shoes
    /// are built once and copied).
    pub fn add_mesh(&mut self, material: usize, mesh: MeshData) -> &mut Self {
        self.meshes.push((material, mesh));
        self
    }

    pub fn finish<K: Kernel>(mut self, k: &K, tess: &TessellationParams) -> BuildResult<Node> {
        let mut all: Vec<(usize, MeshData)> = std::mem::take(&mut self.meshes);
        for (material, shape) in std::mem::take(&mut self.pending) {
            let m = k.tessellate(shape, tess)?;
            all.push((
                material,
                MeshData {
                    positions: m.positions,
                    normals: m.normals,
                    indices: m.indices,
                    uvs: Vec::new(),
                },
            ));
        }
        for (material, m) in all {
            let surface = match self
                .node
                .surfaces
                .iter_mut()
                .find(|s| s.material == material)
            {
                Some(s) => s,
                None => {
                    self.node.surfaces.push(Surface {
                        material,
                        mesh: MeshData::default(),
                        texture_size: 0,
                    });
                    self.node.surfaces.last_mut().unwrap()
                }
            };
            let base = surface.mesh.positions.len() as u32;
            surface.mesh.positions.extend(m.positions);
            surface.mesh.normals.extend(m.normals);
            surface
                .mesh
                .indices
                .extend(m.indices.iter().map(|i| i + base));
        }
        Ok(self.node)
    }
}

/// Turn `shape` by `yaw` about Z (radians), then move it to `at`.
pub fn place<K: Kernel>(k: &mut K, shape: ShapeId, yaw: f64, at: [f64; 3]) -> BuildResult<ShapeId> {
    let s = if yaw != 0.0 {
        k.transform(shape, &Transform::rotation([0.0, 0.0, 1.0], yaw))?
    } else {
        shape
    };
    Ok(k.transform(s, &Transform::translation(at))?)
}

/// Box from `min` with `size`, edges rounded in proportion to its
/// thinnest side (frames, posts, rails), so nothing is razor-edged.
pub fn rblock<K: Kernel>(k: &mut K, min: [f64; 3], size: [f64; 3]) -> BuildResult<ShapeId> {
    let b = block(k, min, size)?;
    let r = (size.iter().cloned().fold(f64::MAX, f64::min) * 0.3).min(0.02);
    Ok(soften(k, b, r))
}

/// Box centred on `c` with size `size`, turned by `yaw` about Z.
pub fn block_at<K: Kernel>(
    k: &mut K,
    c: [f64; 3],
    size: [f64; 3],
    yaw: f64,
) -> BuildResult<ShapeId> {
    let s = k.make_box(size)?;
    let s = k.transform(
        s,
        &Transform::translation([-size[0] / 2.0, -size[1] / 2.0, -size[2] / 2.0]),
    )?;
    place(k, s, yaw, c)
}

/// Everything a family generator accumulates while building.
pub struct Ctx<'k, K: Kernel> {
    pub k: &'k mut K,
    pub tess: TessellationParams,
    pub nodes: Vec<Node>,
    pub paths: Vec<TrackPath>,
    pub hoses: Vec<Hose>,
    /// Real-life overlaps the no-clipping rule allows (see `vs_scene::rules`).
    pub contacts: Vec<vs_scene::rules::Contact>,
    pub rubs: Vec<vs_scene::Rub>,
}

impl<'k, K: Kernel> Ctx<'k, K> {
    pub fn new(k: &'k mut K, tess: TessellationParams) -> Self {
        Self {
            k,
            tess,
            nodes: Vec::new(),
            paths: Vec::new(),
            hoses: Vec::new(),
            contacts: Vec::new(),
            rubs: Vec::new(),
        }
    }

    /// Declare a real-life overlap between two parts (by node name).
    pub fn contact(&mut self, a: &str, b: &str, kind: vs_scene::rules::ContactKind) {
        self.contacts.push(vs_scene::rules::Contact {
            a: a.into(),
            b: b.into(),
            kind,
        });
    }

    /// Tessellate a node and append it; returns its index.
    pub fn push(&mut self, nb: NodeBuilder) -> BuildResult<usize> {
        let node = nb.finish(self.k, &self.tess)?;
        self.nodes.push(node);
        Ok(self.nodes.len() - 1)
    }

    /// Tessellate one shape into a mesh (for parts that repeat).
    pub fn mesh(&mut self, shape: ShapeId) -> BuildResult<MeshData> {
        let m = self.k.tessellate(shape, &self.tess)?;
        Ok(MeshData {
            positions: m.positions,
            normals: m.normals,
            indices: m.indices,
            uvs: Vec::new(),
        })
    }

    /// The scene built so far (for kinematic queries during the build).
    pub fn scene_so_far(&self) -> Scene {
        Scene {
            nodes: self.nodes.clone(),
            materials: Vec::new(),
            paths: self.paths.clone(),
            hoses: Vec::new(),
            condition: 0.35,
            textured: false,
            contacts: Vec::new(),
            rubs: Vec::new(),
        }
    }

    pub fn index_of(&self, name: &str) -> Option<usize> {
        self.nodes.iter().position(|n| n.name == name)
    }

    pub fn finish(self, materials: Vec<Material>) -> BuildResult<Scene> {
        let scene = Scene {
            nodes: self.nodes,
            materials,
            paths: self.paths,
            hoses: self.hoses,
            condition: 0.35,
            textured: false,
            contacts: self.contacts,
            rubs: self.rubs,
        };
        scene.validate().map_err(BuildError::Param)?;
        Ok(scene)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vs_kernel::preview::PreviewKernel;

    #[test]
    fn side_prism_spans_requested_y() {
        let mut k = PreviewKernel::new();
        let s = side_prism(
            &mut k,
            &[[0.0, 0.0], [2.0, 0.0], [2.0, 1.0], [0.0, 1.0]],
            -0.5,
            0.3,
        )
        .unwrap();
        let b = k.measure(s).unwrap().bounds;
        for (got, want) in b.min.iter().zip([0.0, -0.5, 0.0]) {
            assert!((got - want).abs() < 1e-9, "{:?}", b);
        }
        for (got, want) in b.max.iter().zip([2.0, -0.2, 1.0]) {
            assert!((got - want).abs() < 1e-9, "{:?}", b);
        }
    }

    #[test]
    fn pin_runs_along_y() {
        let mut k = PreviewKernel::new();
        let s = pin_y(&mut k, 1.0, 2.0, -0.5, 1.0, 0.05).unwrap();
        let b = k.measure(s).unwrap().bounds;
        assert!((b.min[1] + 0.5).abs() < 1e-9 && (b.max[1] - 0.5).abs() < 1e-9);
        assert!((b.min[0] - 0.95).abs() < 1e-9 && (b.max[2] - 2.05).abs() < 1e-9);
    }

    #[test]
    fn crossing_outlines_are_rejected() {
        assert!(is_simple(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]));
        // Bow tie.
        assert!(!is_simple(&[
            [0.0, 0.0],
            [1.0, 1.0],
            [1.0, 0.0],
            [0.0, 1.0]
        ]));
        let mut k = PreviewKernel::new();
        assert!(top_prism(
            &mut k,
            &[[0.0, 0.0], [1.0, 1.0], [1.0, 0.0], [0.0, 1.0]],
            0.0,
            1.0
        )
        .is_err());
    }

    #[test]
    fn tube_connects_its_endpoints() {
        let mut k = PreviewKernel::new();
        for (a, b) in [
            ([0.0, 0.0, 0.0], [1.0, 2.0, 3.0]),
            ([1.0, 1.0, 1.0], [1.0, 1.0, -2.0]),
            ([0.0, 0.0, 0.0], [0.0, 0.0, 2.0]),
        ] {
            let s = tube(&mut k, a, b, 0.01).unwrap();
            let bb = k.measure(s).unwrap().bounds;
            for i in 0..3 {
                assert!(
                    (bb.min[i] - a[i].min(b[i])).abs() < 0.011,
                    "{a:?} {b:?} {bb:?}"
                );
                assert!(
                    (bb.max[i] - a[i].max(b[i])).abs() < 0.011,
                    "{a:?} {b:?} {bb:?}"
                );
            }
        }
    }

    #[test]
    fn thick_path_is_a_valid_outline() {
        let outline = thick_path(&[[0.0, 0.0], [2.0, 1.0], [4.0, 0.0]], [0.3, 0.2], 6);
        let mut k = PreviewKernel::new();
        let s = k
            .extrude(&Profile { points: outline }, 1.0)
            .expect("outline extrudes");
        let mesh = k.tessellate(s, &TessellationParams::default()).unwrap();
        let exact = k.measure(s).unwrap().volume;
        assert!((mesh.volume() - exact).abs() < exact * 1e-4);
    }
}
