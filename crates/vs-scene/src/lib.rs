//! The scene the viewport draws and the exporter writes: a tree of parts,
//! each attached to its parent by a joint, with its mesh in its own frame.
//!
//! Each node's mesh is stored relative to its joint origin, so posing the
//! machine (swing, boom, stick, bucket) only changes transforms: nothing is
//! re-tessellated while a slider moves, and exported pivots sit exactly on the
//! hinge pins.

use glam::{Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};

pub mod bvh;
pub mod rules;
pub mod texture;

/// Physically based material, linear-space colour.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Material {
    /// Slot name, matched to the Unreal material library on export.
    pub name: String,
    pub base_color: [f32; 3],
    pub roughness: f32,
    pub metallic: f32,
    /// How much grime and wear the surface collects (0 clean, 1 filthy).
    #[serde(default)]
    pub wear: f32,
    /// 1 opaque; below 1 the surface is see-through (glass).
    #[serde(default = "opaque")]
    pub opacity: f32,
    /// What the surface is, which decides how it wears (paint chips to
    /// primer and bare steel; steel rusts; glass only gets dirty).
    #[serde(default)]
    pub finish: Finish,
    /// How strongly each weathering layer shows on this material, set by
    /// the texture step (1 = as the condition suggests).
    #[serde(default)]
    pub layers: Layers,
    /// Light the surface gives off (screens, lit gauges), 0 = none.
    #[serde(default)]
    pub emissive: f32,
}

/// Weathering layer strengths for one material (0 none, 1 normal, up to 3).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Layers {
    /// Paint chips on edges, through primer to bare steel.
    pub chips: f32,
    /// Rust in chips and on bare steel.
    pub rust: f32,
    /// Dust settled on upward faces.
    pub dust: f32,
    /// Mud and splash, heaviest low down.
    pub mud: f32,
    /// Sun fading of paint on upward faces.
    pub fade: f32,
    /// Rain streaks and fine scratches.
    pub streaks: f32,
}

impl Default for Layers {
    fn default() -> Self {
        Self {
            chips: 1.0,
            rust: 1.0,
            dust: 1.0,
            mud: 1.0,
            fade: 1.0,
            streaks: 1.0,
        }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Finish {
    #[default]
    Paint,
    BareSteel,
    Glass,
    Rubber,
    Chrome,
    /// Seat leather / vinyl: pebble grain, stitched seams.
    Leather,
    /// Seat fabric: woven, stitched seams.
    Fabric,
    /// Moulded interior plastic: fine stipple.
    Plastic,
    /// Ribbed rubber floor mat: collects dirt and boot prints.
    FloorMat,
    /// Raised diamond-pattern steel (steps, walkways).
    TreadPlate,
    /// Display screen: glows, shows the machine's monitor.
    Screen,
    /// Sand-cast iron (counterweights, hubs, housings): pitted, dull.
    CastIron,
}

impl Finish {
    /// Code passed to the shader.
    pub fn code(self) -> f32 {
        match self {
            Finish::Paint => 0.0,
            Finish::BareSteel => 1.0,
            Finish::Glass => 2.0,
            Finish::Rubber => 3.0,
            Finish::Chrome => 4.0,
            Finish::Leather => 5.0,
            Finish::Fabric => 6.0,
            Finish::Plastic => 7.0,
            Finish::FloorMat => 8.0,
            Finish::TreadPlate => 9.0,
            Finish::Screen => 10.0,
            Finish::CastIron => 11.0,
        }
    }
}

fn opaque() -> f32 {
    1.0
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct MeshData {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
    /// Texture coordinates (0..1 over the surface's texture), once unwrapped.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub uvs: Vec<[f32; 2]>,
}

impl MeshData {
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Joint {
    Fixed,
    /// Hinge about `axis` (unit, in the parent frame) through the node origin.
    /// Angles in radians.
    Revolute {
        axis: [f32; 3],
        min: f32,
        max: f32,
        default: f32,
    },
    /// Turns about the parent's Y axis so the node's +X points at `point`
    /// (in node `target`'s frame). Hydraulic cylinder barrels and rods use it
    /// to stay on both pins as the arm moves. `target` must come before
    /// this node.
    AimY {
        target: usize,
        point: [f32; 3],
    },
    /// Points the node's +X at `point` (in node `target`'s frame) in any
    /// direction, keeping its +Y as near `pin` (parent frame) as it can: a
    /// cylinder on upright or slanted pins (boom swing, steering, blade
    /// tilt), or one whose ends don't lie in one plane. `target` must come
    /// before this node.
    Aim {
        target: usize,
        point: [f32; 3],
        pin: [f32; 3],
    },
    /// A user/game input with no motion of its own, such as track travel in
    /// metres. Other joints (`Spin`, `OnPath`) follow its value.
    Drive {
        min: f32,
        max: f32,
        default: f32,
    },
    /// Spins about `axis` by `ratio` radians per unit of the `drive` node's
    /// value: sprockets, idlers and rollers turning with the track.
    Spin {
        drive: usize,
        axis: [f32; 3],
        ratio: f32,
    },
    /// Rides along closed path `path` (in the parent frame) at arc length
    /// `offset` + the `drive` value: track shoes. +X follows the path and +Z
    /// points away from the loop.
    OnPath {
        path: usize,
        drive: usize,
        offset: f32,
    },
    /// Closes a two-bar linkage: turns about the parent's Y axis so that the
    /// point (`length`, 0, 0) lies `reach` away from `point` in node
    /// `target`'s frame (the bucket side links meeting the H-link).
    /// `flip` picks which of the two solutions to use.
    Reach {
        target: usize,
        point: [f32; 3],
        length: f32,
        reach: f32,
        flip: bool,
    },
}

/// A closed loop in a parent frame's XZ plane, at fixed Y (a track's pitch line).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct TrackPath {
    /// Loop points (x, z), in travel order.
    pub points: Vec<[f32; 2]>,
    pub y: f32,
}

impl TrackPath {
    pub fn length(&self) -> f32 {
        let n = self.points.len();
        (0..n)
            .map(|i| {
                let (a, b) = (self.points[i], self.points[(i + 1) % n]);
                ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt()
            })
            .sum()
    }

    /// Position (x, z) and unit tangent at arc length `s` (wraps around).
    pub fn sample(&self, s: f32) -> ([f32; 2], [f32; 2]) {
        let n = self.points.len();
        let total = self.length().max(1e-6);
        let mut s = s.rem_euclid(total);
        for i in 0..n {
            let (a, b) = (self.points[i], self.points[(i + 1) % n]);
            let d = [b[0] - a[0], b[1] - a[1]];
            let l = (d[0] * d[0] + d[1] * d[1]).sqrt();
            if s <= l || i == n - 1 {
                let t = if l > 0.0 { (s / l).min(1.0) } else { 0.0 };
                let tangent = if l > 0.0 {
                    [d[0] / l, d[1] / l]
                } else {
                    [1.0, 0.0]
                };
                return ([a[0] + d[0] * t, a[1] + d[1] * t], tangent);
            }
            s -= l;
        }
        (self.points[0], [1.0, 0.0])
    }
}

/// One end of a hose: a point on a node, and the direction the hose leaves in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Anchor {
    pub node: usize,
    pub point: [f32; 3],
    pub dir: [f32; 3],
}

/// A flexible hydraulic hose between two moving parts. Its shape is
/// recomputed for every pose (a smooth curve leaving each end along `dir`),
/// so it bends with the machine; export writes it as a spline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Hose {
    pub name: String,
    pub a: Anchor,
    pub b: Anchor,
    pub radius: f32,
    /// Its own length (m): the slack loops out as the ends come together.
    /// 0: grows and shrinks with the gap.
    #[serde(default)]
    pub length: f32,
    pub material: usize,
}

/// A mesh drawn with one material, in its node's frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Surface {
    pub material: usize,
    pub mesh: MeshData,
    /// Side of this surface's square texture in pixels, chosen when it was
    /// unwrapped (0 = not unwrapped).
    #[serde(default)]
    pub texture_size: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Node {
    pub name: String,
    /// Parent node index; parents always come before children.
    pub parent: Option<usize>,
    /// Joint origin in the parent's frame (metres).
    pub origin: [f32; 3],
    pub joint: Joint,
    pub surfaces: Vec<Surface>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Scene {
    pub nodes: Vec<Node>,
    pub materials: Vec<Material>,
    #[serde(default)]
    pub paths: Vec<TrackPath>,
    #[serde(default)]
    pub hoses: Vec<Hose>,
    /// Overall condition, 0 = brand new, 0.35 = working machine,
    /// 0.7 = worn, 1 = derelict. Scales chips, scratches, fading, dirt, rust.
    #[serde(default = "working")]
    pub condition: f32,
    /// False until the texture step has run: the model is shown in clean
    /// factory finish, with no weathering.
    #[serde(default)]
    pub textured: bool,
    /// Real-life overlaps between parts (pins, rods in barrels, meshing
    /// links): the only overlaps the no-clipping rule allows besides joints.
    #[serde(default)]
    pub contacts: Vec<rules::Contact>,
    /// Where the machine works the ground or carries it: there the texture
    /// step scrapes paint down to bare steel.
    #[serde(default)]
    pub rubs: Vec<Rub>,
}

/// A place that soil and rock rub, in its part's own frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Rub {
    pub node: usize,
    /// Middle of the cutting edge, or of a load bed's floor.
    pub origin: [f32; 3],
    /// The way the edge cuts, or the way a load slides: scratches run along it.
    pub along: [f32; 3],
    /// Away from the ground side: wear fades that way.
    pub up: [f32; 3],
    /// How far back from the edge the wear goes, and how far up.
    pub reach: f32,
    pub height: f32,
    /// A load bed: only surfaces that face the inside of this box, between
    /// these corners, are rubbed.
    #[serde(default)]
    pub bed: Option<[[f32; 3]; 2]>,
    /// A digging bucket's pocket: its middle and radius (seen from the
    /// side). Every face that looks into it is scoured by the load.
    #[serde(default)]
    pub hollow: Option<([f32; 3], f32)>,
}

fn working() -> f32 {
    0.35
}

/// Where a ray met the machine.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct RayHit {
    pub node: usize,
    pub material: usize,
    /// World position.
    pub point: [f32; 3],
    /// Position in the part's own frame (stays on the part when it moves).
    pub local: [f32; 3],
    pub normal: [f32; 3],
    pub distance: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum JointKind {
    /// Radians.
    Angle,
    /// Metres (track travel).
    Distance,
}

/// One movable joint, as listed for sliders and the `motion.set` tool.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct JointInfo {
    pub node: usize,
    pub name: String,
    pub kind: JointKind,
    pub min: f32,
    pub max: f32,
    pub default: f32,
}

impl Scene {
    pub fn joints(&self) -> Vec<JointInfo> {
        self.nodes
            .iter()
            .enumerate()
            .filter_map(|(i, n)| {
                let (kind, min, max, default) = match n.joint {
                    Joint::Revolute {
                        min, max, default, ..
                    } => (JointKind::Angle, min, max, default),
                    Joint::Drive { min, max, default } => (JointKind::Distance, min, max, default),
                    _ => return None,
                };
                Some(JointInfo {
                    node: i,
                    name: n.name.clone(),
                    kind,
                    min,
                    max,
                    default,
                })
            })
            .collect()
    }

    /// Default value for every node's joint (0 for fixed joints).
    pub fn default_pose(&self) -> Vec<f32> {
        self.nodes
            .iter()
            .map(|n| match n.joint {
                Joint::Revolute { default, .. } | Joint::Drive { default, .. } => default,
                _ => 0.0,
            })
            .collect()
    }

    /// World transform of every node for the given per-node joint values
    /// (indexed like `nodes`; values are clamped to joint limits).
    pub fn world_transforms(&self, pose: &[f32]) -> Vec<Mat4> {
        let mut out: Vec<Mat4> = Vec::with_capacity(self.nodes.len());
        for (i, n) in self.nodes.iter().enumerate() {
            let value = |node: usize| pose.get(node).copied().unwrap_or(0.0);
            let local = match n.joint {
                Joint::Fixed | Joint::Drive { .. } => Mat4::from_translation(Vec3::from(n.origin)),
                Joint::Spin { drive, axis, ratio } => Mat4::from_rotation_translation(
                    Quat::from_axis_angle(Vec3::from(axis).normalize(), value(drive) * ratio),
                    Vec3::from(n.origin),
                ),
                Joint::OnPath {
                    path,
                    drive,
                    offset,
                } => {
                    let p = &self.paths[path];
                    let ([x, z], [tx, tz]) = p.sample(offset + value(drive));
                    Mat4::from_rotation_translation(
                        Quat::from_rotation_y((-tz).atan2(tx)),
                        Vec3::new(x, p.y, z) + Vec3::from(n.origin),
                    )
                }
                Joint::Reach {
                    target,
                    point,
                    length,
                    reach,
                    flip,
                } => {
                    let parent = n.parent.map(|p| out[p]).unwrap_or(Mat4::IDENTITY);
                    let t = out[target].transform_point3(Vec3::from(point));
                    let d = parent.inverse().transform_point3(t) - Vec3::from(n.origin);
                    let dist = (d.x * d.x + d.z * d.z).sqrt().max(1e-6);
                    let base = (-d.z).atan2(d.x);
                    let cos = ((length * length + dist * dist - reach * reach)
                        / (2.0 * length * dist))
                        .clamp(-1.0, 1.0);
                    let angle = if flip {
                        base - cos.acos()
                    } else {
                        base + cos.acos()
                    };
                    Mat4::from_rotation_translation(
                        Quat::from_rotation_y(angle),
                        Vec3::from(n.origin),
                    )
                }
                Joint::Revolute {
                    axis,
                    min,
                    max,
                    default,
                } => {
                    let a = pose.get(i).copied().unwrap_or(default).clamp(min, max);
                    Mat4::from_rotation_translation(
                        Quat::from_axis_angle(Vec3::from(axis).normalize(), a),
                        Vec3::from(n.origin),
                    )
                }
                Joint::Aim { target, point, pin } => {
                    let parent = n.parent.map(|p| out[p]).unwrap_or(Mat4::IDENTITY);
                    let target_world = out[target].transform_point3(Vec3::from(point));
                    let d = parent.inverse().transform_point3(target_world) - Vec3::from(n.origin);
                    let x = d.try_normalize().unwrap_or(Vec3::X);
                    let pin = Vec3::from(pin);
                    let y = (pin - x * pin.dot(x))
                        .try_normalize()
                        .unwrap_or_else(|| x.any_orthonormal_vector());
                    Mat4::from_cols(
                        x.extend(0.0),
                        y.extend(0.0),
                        x.cross(y).extend(0.0),
                        Vec3::from(n.origin).extend(1.0),
                    )
                }
                Joint::AimY { target, point } => {
                    let parent = n.parent.map(|p| out[p]).unwrap_or(Mat4::IDENTITY);
                    let target_world = out[target].transform_point3(Vec3::from(point));
                    let d = parent.inverse().transform_point3(target_world) - Vec3::from(n.origin);
                    let angle = (-d.z).atan2(d.x);
                    Mat4::from_rotation_translation(
                        Quat::from_rotation_y(angle),
                        Vec3::from(n.origin),
                    )
                }
            };
            let parent = n.parent.map(|p| out[p]).unwrap_or(Mat4::IDENTITY);
            out.push(parent * local);
        }
        out
    }

    /// World-space bounds of the posed scene, or `None` if it has no geometry.
    pub fn bounds(&self, pose: &[f32]) -> Option<(Vec3, Vec3)> {
        let world = self.world_transforms(pose);
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = Vec3::splat(f32::NEG_INFINITY);
        for (n, m) in self.nodes.iter().zip(&world) {
            for s in &n.surfaces {
                for &p in &s.mesh.positions {
                    let w = m.transform_point3(Vec3::from(p));
                    min = min.min(w);
                    max = max.max(w);
                }
            }
        }
        (min.x <= max.x).then_some((min, max))
    }

    pub fn triangle_count(&self) -> usize {
        self.nodes
            .iter()
            .flat_map(|n| &n.surfaces)
            .map(|s| s.mesh.triangle_count())
            .sum()
    }

    /// Check structural invariants: parents precede children, material and
    /// mesh indices are in range, joint limits are ordered.
    pub fn validate(&self) -> Result<(), String> {
        for (i, n) in self.nodes.iter().enumerate() {
            if let Some(p) = n.parent {
                if p >= i {
                    return Err(format!("node {i} `{}`: parent {p} must come first", n.name));
                }
            }
            if let Joint::Revolute {
                min, max, default, ..
            } = n.joint
            {
                if !(min <= default && default <= max) {
                    return Err(format!("node `{}`: default outside [min, max]", n.name));
                }
            }
            for s in &n.surfaces {
                if s.material >= self.materials.len() {
                    return Err(format!(
                        "node `{}`: material {} missing",
                        n.name, s.material
                    ));
                }
                let count = s.mesh.positions.len() as u32;
                if s.mesh.normals.len() != s.mesh.positions.len() {
                    return Err(format!("node `{}`: normals/positions mismatch", n.name));
                }
                if s.mesh.indices.len() % 3 != 0 || s.mesh.indices.iter().any(|&i| i >= count) {
                    return Err(format!("node `{}`: bad index buffer", n.name));
                }
            }
        }
        for h in &self.hoses {
            if h.a.node >= self.nodes.len() || h.b.node >= self.nodes.len() {
                return Err(format!("hose `{}`: node out of range", h.name));
            }
            if h.material >= self.materials.len() {
                return Err(format!("hose `{}`: material missing", h.name));
            }
        }
        Ok(())
    }

    /// The first surface a ray hits: which part, where (world and part
    /// frame) and the surface normal. `dir` need not be normalised.
    pub fn raycast(&self, world: &[Mat4], origin: Vec3, dir: Vec3) -> Option<RayHit> {
        let dir = dir.normalize_or_zero();
        if dir == Vec3::ZERO {
            return None;
        }
        let mut best: Option<RayHit> = None;
        for (i, n) in self.nodes.iter().enumerate() {
            let m = world[i];
            // Test in the part's own frame: transform the ray, not the mesh.
            let inv = m.inverse();
            let o = inv.transform_point3(origin);
            let d = inv.transform_vector3(dir);
            for s in &n.surfaces {
                let p = &s.mesh.positions;
                for tri in s.mesh.indices.chunks_exact(3) {
                    let (a, b, c) = (
                        Vec3::from(p[tri[0] as usize]),
                        Vec3::from(p[tri[1] as usize]),
                        Vec3::from(p[tri[2] as usize]),
                    );
                    // Möller-Trumbore.
                    let (e1, e2) = (b - a, c - a);
                    let h = d.cross(e2);
                    let det = e1.dot(h);
                    if det.abs() < 1e-12 {
                        continue;
                    }
                    let f = 1.0 / det;
                    let sv = o - a;
                    let u = f * sv.dot(h);
                    if !(0.0..=1.0).contains(&u) {
                        continue;
                    }
                    let q = sv.cross(e1);
                    let v = f * d.dot(q);
                    if v < 0.0 || u + v > 1.0 {
                        continue;
                    }
                    let t = f * e2.dot(q);
                    if t <= 1e-6 {
                        continue;
                    }
                    let local = o + d * t;
                    let point = m.transform_point3(local);
                    let distance = point.distance(origin);
                    if best.as_ref().is_none_or(|h| distance < h.distance) {
                        let mut normal = m.transform_vector3(e1.cross(e2)).normalize_or_zero();
                        if normal.dot(dir) > 0.0 {
                            normal = -normal;
                        }
                        best = Some(RayHit {
                            node: i,
                            material: s.material,
                            point: point.to_array(),
                            local: local.to_array(),
                            normal: normal.to_array(),
                            distance,
                        });
                    }
                }
            }
        }
        best
    }

    /// Is a point (in node `node`'s frame) inside that node's solid? Ray
    /// parity against each closed surface: odd crossings mean inside.
    pub fn point_inside(&self, node: usize, p: Vec3) -> bool {
        // An irrational-ish direction avoids grazing edges and vertices.
        let d = Vec3::new(0.5773, 0.6123, 0.5401).normalize();
        self.nodes[node].surfaces.iter().any(|s| {
            let pos = &s.mesh.positions;
            let mut crossings = 0;
            for tri in s.mesh.indices.chunks_exact(3) {
                let (a, b, c) = (
                    Vec3::from(pos[tri[0] as usize]),
                    Vec3::from(pos[tri[1] as usize]),
                    Vec3::from(pos[tri[2] as usize]),
                );
                let (e1, e2) = (b - a, c - a);
                let h = d.cross(e2);
                let det = e1.dot(h);
                if det.abs() < 1e-12 {
                    continue;
                }
                let f = 1.0 / det;
                let sv = p - a;
                let u = f * sv.dot(h);
                if !(0.0..=1.0).contains(&u) {
                    continue;
                }
                let q = sv.cross(e1);
                let v = f * d.dot(q);
                if v < 0.0 || u + v > 1.0 {
                    continue;
                }
                if f * e2.dot(q) > 1e-7 {
                    crossings += 1;
                }
            }
            crossings % 2 == 1
        })
    }

    /// Points of node `a` that lie inside node `b` at a pose (world space),
    /// skipping points within `pin_zone` of `exclude_axis` (a hinge pin that
    /// legitimately passes through both parts): `(point on axis, direction)`.
    pub fn interference(
        &self,
        pose: &[f32],
        a: usize,
        b: usize,
        exclude_axis: Option<(Vec3, Vec3)>,
        pin_zone: f32,
    ) -> Vec<Vec3> {
        let world = self.world_transforms(pose);
        let to_b = world[b].inverse() * world[a];
        // Bounding box of b (its own frame): most points fail this cheaply.
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for s in &self.nodes[b].surfaces {
            for &p in &s.mesh.positions {
                lo = lo.min(Vec3::from(p));
                hi = hi.max(Vec3::from(p));
            }
        }
        let mut hits = Vec::new();
        for s in &self.nodes[a].surfaces {
            for &p in &s.mesh.positions {
                let w = world[a].transform_point3(Vec3::from(p));
                if let Some((o, dir)) = exclude_axis {
                    let d = dir.normalize_or_zero();
                    let rel = w - o;
                    if (rel - d * rel.dot(d)).length() < pin_zone {
                        continue;
                    }
                }
                let q = to_b.transform_point3(Vec3::from(p));
                if q.cmpge(lo).all() && q.cmple(hi).all() && self.point_inside(b, q) {
                    hits.push(w);
                }
            }
        }
        hits
    }

    /// Centre line of a hose in world space for the given node transforms.
    pub fn hose_curve(&self, hose: &Hose, world: &[Mat4], segments: usize) -> Vec<Vec3> {
        let end = |a: &Anchor| {
            let m = world[a.node];
            (
                m.transform_point3(Vec3::from(a.point)),
                m.transform_vector3(Vec3::from(a.dir)).normalize_or_zero(),
            )
        };
        let (p0, d0) = end(&hose.a);
        let (p3, d3) = end(&hose.b);
        // Hoses leave their fittings straight, then curve: a cubic whose
        // handles grow with the gap so long runs sag smoothly.
        let curve = |k: f32, segments: usize| -> Vec<Vec3> {
            let (p1, p2) = (p0 + d0 * k, p3 + d3 * k);
            (0..=segments)
                .map(|i| {
                    let t = i as f32 / segments as f32;
                    let u = 1.0 - t;
                    p0 * (u * u * u)
                        + p1 * (3.0 * u * u * t)
                        + p2 * (3.0 * u * t * t)
                        + p3 * (t * t * t)
                })
                .collect()
        };
        let mut k = (p3 - p0).length() * 0.4 + 0.05;
        if hose.length > 0.0 {
            // The handles that give the curve the hose's length.
            let long =
                |k: f32| -> f32 { curve(k, 24).windows(2).map(|w| w[0].distance(w[1])).sum() };
            let (mut lo, mut hi) = (0.03 * hose.length, 1.5 * hose.length);
            for _ in 0..18 {
                k = 0.5 * (lo + hi);
                if long(k) < hose.length {
                    lo = k;
                } else {
                    hi = k;
                }
            }
        }
        curve(k, segments)
    }

    /// Tube meshes (world space) for every hose at the given transforms.
    pub fn hose_meshes(&self, world: &[Mat4]) -> Vec<(usize, MeshData)> {
        const SIDES: usize = 8;
        self.hoses
            .iter()
            .map(|h| {
                let pts = self.hose_curve(h, world, 24);
                let mut m = MeshData::default();
                let mut prev_n = Vec3::Z;
                for (i, &p) in pts.iter().enumerate() {
                    let t = if i + 1 < pts.len() {
                        pts[i + 1] - p
                    } else {
                        p - pts[i - 1]
                    }
                    .normalize_or_zero();
                    // Parallel-transport the frame so the tube doesn't twist.
                    let mut n = (prev_n - t * prev_n.dot(t)).normalize_or_zero();
                    if n == Vec3::ZERO {
                        n = t.any_orthonormal_vector();
                    }
                    prev_n = n;
                    let b = t.cross(n);
                    for k in 0..SIDES {
                        let a = std::f32::consts::TAU * k as f32 / SIDES as f32;
                        let dir = n * a.cos() + b * a.sin();
                        m.positions.push((p + dir * h.radius).to_array());
                        m.normals.push(dir.to_array());
                    }
                }
                for i in 0..pts.len() as u32 - 1 {
                    for k in 0..SIDES as u32 {
                        let (a, b) = (
                            i * SIDES as u32 + k,
                            i * SIDES as u32 + (k + 1) % SIDES as u32,
                        );
                        let (c, d) = (a + SIDES as u32, b + SIDES as u32);
                        m.indices.extend([a, c, b, b, c, d]);
                    }
                }
                (h.material, m)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arm() -> Scene {
        let unit = MeshData {
            positions: vec![[1.0, 0.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]],
            indices: vec![],
            uvs: vec![],
        };
        Scene {
            paths: vec![],
            hoses: vec![],
            condition: 0.35,
            textured: false,
            contacts: vec![],
            rubs: vec![],
            materials: vec![Material {
                name: "paint".into(),
                base_color: [1.0, 0.5, 0.0],
                roughness: 0.5,
                metallic: 0.0,
                wear: 0.0,
                opacity: 1.0,
                finish: Finish::Paint,
                layers: Layers::default(),
                emissive: 0.0,
            }],
            nodes: vec![
                Node {
                    name: "base".into(),
                    parent: None,
                    origin: [0.0; 3],
                    joint: Joint::Fixed,
                    surfaces: vec![],
                },
                Node {
                    name: "swing".into(),
                    parent: Some(0),
                    origin: [0.0, 0.0, 1.0],
                    joint: Joint::Revolute {
                        axis: [0.0, 0.0, 1.0],
                        min: -3.2,
                        max: 3.2,
                        default: 0.0,
                    },
                    surfaces: vec![Surface {
                        material: 0,
                        mesh: unit,
                        texture_size: 0,
                    }],
                },
            ],
        }
    }

    #[test]
    fn pose_rotates_children_about_their_pivot() {
        let s = arm();
        s.validate().unwrap();
        let mut pose = s.default_pose();
        pose[1] = std::f32::consts::FRAC_PI_2;
        let w = s.world_transforms(&pose);
        let p = w[1].transform_point3(Vec3::X);
        assert!((p - Vec3::new(0.0, 1.0, 1.0)).length() < 1e-6);
    }

    #[test]
    fn aim_joint_points_at_its_target() {
        let mut s = arm();
        // A "rod" on the base at (2, 0, 0) aiming at the swing node's origin.
        s.nodes.push(Node {
            name: "rod".into(),
            parent: Some(0),
            origin: [2.0, 0.0, 0.0],
            joint: Joint::AimY {
                target: 1,
                point: [0.0; 3],
            },
            surfaces: vec![],
        });
        s.validate().unwrap();
        let w = s.world_transforms(&s.default_pose());
        let x_axis = w[2].transform_vector3(Vec3::X);
        let want = (Vec3::new(0.0, 0.0, 1.0) - Vec3::new(2.0, 0.0, 0.0)).normalize();
        assert!((x_axis - want).length() < 1e-5, "{x_axis:?}");
    }

    #[test]
    fn aim_points_anywhere_and_agrees_with_aim_y_in_the_side_plane() {
        let mut s = arm();
        for joint in [
            Joint::AimY {
                target: 1,
                point: [0.0; 3],
            },
            Joint::Aim {
                target: 1,
                point: [0.0; 3],
                pin: [0.0, 1.0, 0.0],
            },
            Joint::Aim {
                target: 1,
                point: [0.0, 0.7, 0.0],
                pin: [0.0, 0.0, 1.0],
            },
        ] {
            s.nodes.push(Node {
                name: format!("rod{}", s.nodes.len()),
                parent: Some(0),
                origin: [2.0, 0.0, 0.0],
                joint,
                surfaces: vec![],
            });
        }
        let n = s.nodes.len();
        let w = s.world_transforms(&s.default_pose());
        assert!(w[n - 3].abs_diff_eq(w[n - 2], 1e-5));
        let tip = w[1].transform_point3(Vec3::new(0.0, 0.7, 0.0));
        let from = w[n - 1].transform_point3(Vec3::ZERO);
        let x = w[n - 1].transform_vector3(Vec3::X);
        assert!((x - (tip - from).normalize()).length() < 1e-5);
        assert!((w[n - 1].determinant() - 1.0).abs() < 1e-5);
    }

    #[test]
    fn shoes_ride_the_path_and_face_outward() {
        let mut s = arm();
        // A 4 x 1 rectangle loop: bottom run going -X, top run going +X.
        s.paths.push(TrackPath {
            points: vec![[2.0, 0.0], [-2.0, 0.0], [-2.0, 1.0], [2.0, 1.0]],
            y: 0.5,
        });
        let drive = s.nodes.len();
        s.nodes.push(Node {
            name: "track".into(),
            parent: Some(0),
            origin: [0.0; 3],
            joint: Joint::Drive {
                min: -100.0,
                max: 100.0,
                default: 0.0,
            },
            surfaces: vec![],
        });
        s.nodes.push(Node {
            name: "shoe".into(),
            parent: Some(0),
            origin: [0.0; 3],
            joint: Joint::OnPath {
                path: 0,
                drive,
                offset: 1.0,
            },
            surfaces: vec![],
        });
        s.validate().unwrap();
        let mut pose = s.default_pose();
        let w = s.world_transforms(&pose);
        let pos = w[3].w_axis.truncate();
        assert!((pos - Vec3::new(1.0, 0.5, 0.0)).length() < 1e-5, "{pos:?}");
        assert!((w[3].transform_vector3(Vec3::Z) - Vec3::NEG_Z).length() < 1e-5);
        // Drive 4 m: 3 m to the rear corner, then 1 m up the rear side.
        pose[drive] = 4.0;
        let pos = s.world_transforms(&pose)[3].w_axis.truncate();
        assert!((pos - Vec3::new(-2.0, 0.5, 1.0)).length() < 1e-5, "{pos:?}");
        // On the top run, +Z faces up.
        pose[drive] = 6.0;
        let w = s.world_transforms(&pose);
        assert!((w[3].transform_vector3(Vec3::Z) - Vec3::Z).length() < 1e-5);
    }

    #[test]
    fn reach_closes_the_linkage() {
        let mut s = arm();
        // Target point fixed at (2, 0, 1) on the base; link of length 1.5 must
        // end exactly 1.0 from it.
        s.nodes.push(Node {
            name: "link".into(),
            parent: Some(0),
            origin: [0.0; 3],
            joint: Joint::Reach {
                target: 0,
                point: [2.0, 0.0, 1.0],
                length: 1.5,
                reach: 1.0,
                flip: false,
            },
            surfaces: vec![],
        });
        s.validate().unwrap();
        let w = s.world_transforms(&s.default_pose());
        let tip = w[2].transform_point3(Vec3::new(1.5, 0.0, 0.0));
        assert!((tip.distance(Vec3::new(2.0, 0.0, 1.0)) - 1.0).abs() < 1e-5);
    }

    #[test]
    fn hoses_follow_their_anchors() {
        let mut s = arm();
        s.hoses.push(Hose {
            name: "h".into(),
            a: Anchor {
                node: 0,
                point: [0.0, 0.0, 0.0],
                dir: [1.0, 0.0, 0.0],
            },
            b: Anchor {
                node: 1,
                point: [1.0, 0.0, 0.0],
                dir: [-1.0, 0.0, 0.0],
            },
            radius: 0.02,
            material: 0,
            length: 0.0,
        });
        s.validate().unwrap();
        let w = s.world_transforms(&s.default_pose());
        let c = s.hose_curve(&s.hoses[0], &w, 10);
        assert!(c[0].length() < 1e-6);
        assert!((c[10] - Vec3::new(1.0, 0.0, 1.0)).length() < 1e-5);
        let meshes = s.hose_meshes(&w);
        assert_eq!(meshes[0].1.triangle_count(), 24 * 8 * 2);
    }

    #[test]
    fn raycast_finds_the_nearest_part_and_its_local_point() {
        let mut s = arm();
        // A unit square (two triangles) on the swing node, facing +X at x = 1.
        s.nodes[1].surfaces[0].mesh = MeshData {
            positions: vec![
                [1.0, -0.5, -0.5],
                [1.0, 0.5, -0.5],
                [1.0, 0.5, 0.5],
                [1.0, -0.5, 0.5],
            ],
            normals: vec![[1.0, 0.0, 0.0]; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
            uvs: vec![],
        };
        let mut pose = s.default_pose();
        pose[1] = std::f32::consts::FRAC_PI_2; // turn it to face +Y
        let w = s.world_transforms(&pose);
        let hit = s
            .raycast(&w, Vec3::new(0.1, 5.0, 1.1), Vec3::NEG_Y)
            .unwrap();
        assert_eq!(hit.node, 1);
        assert!(
            (Vec3::from(hit.point) - Vec3::new(0.1, 1.0, 1.1)).length() < 1e-4,
            "{hit:?}"
        );
        // In the part's frame the point is on the original square.
        assert!((hit.local[0] - 1.0).abs() < 1e-4);
        assert!((Vec3::from(hit.normal) - Vec3::Y).length() < 1e-4);
        assert!(s
            .raycast(&w, Vec3::new(0.1, 5.0, 3.0), Vec3::NEG_Y)
            .is_none());
    }

    #[test]
    fn point_inside_a_closed_box() {
        let mut s = arm();
        // Unit cube on node 1, centred on its origin.
        let mut m = MeshData::default();
        let c = |x: f32, y: f32, z: f32| [x - 0.5, y - 0.5, z - 0.5];
        m.positions = vec![
            c(0., 0., 0.),
            c(1., 0., 0.),
            c(1., 1., 0.),
            c(0., 1., 0.),
            c(0., 0., 1.),
            c(1., 0., 1.),
            c(1., 1., 1.),
            c(0., 1., 1.),
        ];
        m.normals = vec![[0.0, 0.0, 1.0]; 8];
        m.indices = vec![
            0, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 1, 2, 6, 1, 6, 5, 2, 3, 7, 2, 7,
            6, 3, 0, 4, 3, 4, 7,
        ];
        s.nodes[1].surfaces[0].mesh = m;
        assert!(s.point_inside(1, Vec3::new(0.1, -0.2, 0.3)));
        assert!(!s.point_inside(1, Vec3::new(0.7, 0.0, 0.0)));
    }

    #[test]
    fn values_are_clamped_to_limits() {
        let s = arm();
        let w = s.world_transforms(&[0.0, 100.0]);
        let clamped = s.world_transforms(&[0.0, 3.2]);
        assert!(w[1].abs_diff_eq(clamped[1], 1e-6));
    }

    #[test]
    fn json_round_trip() {
        let s = arm();
        let back: Scene = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(s, back);
        assert_eq!(s.joints().len(), 1);
    }

    #[test]
    fn validate_catches_bad_parent_order() {
        let mut s = arm();
        s.nodes[0].parent = Some(1);
        assert!(s.validate().is_err());
    }
}
