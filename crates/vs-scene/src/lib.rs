//! The scene the viewport draws and the exporter writes: a tree of parts,
//! each attached to its parent by a joint, with its mesh in its own frame.
//!
//! Each node's mesh is stored relative to its joint origin, so posing the
//! machine (swing, boom, stick, bucket) only changes transforms: nothing is
//! re-tessellated while a slider moves, and exported pivots sit exactly on the
//! hinge pins.

use glam::{Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};

/// Physically based material, linear-space colour.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Material {
    /// Slot name, matched to the Unreal material library on export.
    pub name: String,
    pub base_color: [f32; 3],
    pub roughness: f32,
    pub metallic: f32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MeshData {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
}

impl MeshData {
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
}

/// A mesh drawn with one material, in its node's frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Surface {
    pub material: usize,
    pub mesh: MeshData,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub name: String,
    /// Parent node index; parents always come before children.
    pub parent: Option<usize>,
    /// Joint origin in the parent's frame (metres).
    pub origin: [f32; 3],
    pub joint: Joint,
    pub surfaces: Vec<Surface>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub nodes: Vec<Node>,
    pub materials: Vec<Material>,
}

/// One movable joint, as listed for sliders and the `motion.set` tool.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JointInfo {
    pub node: usize,
    pub name: String,
    pub min: f32,
    pub max: f32,
    pub default: f32,
}

impl Scene {
    pub fn joints(&self) -> Vec<JointInfo> {
        self.nodes
            .iter()
            .enumerate()
            .filter_map(|(i, n)| match n.joint {
                Joint::Revolute {
                    min, max, default, ..
                } => Some(JointInfo {
                    node: i,
                    name: n.name.clone(),
                    min,
                    max,
                    default,
                }),
                Joint::Fixed | Joint::AimY { .. } => None,
            })
            .collect()
    }

    /// Default value for every node's joint (0 for fixed joints).
    pub fn default_pose(&self) -> Vec<f32> {
        self.nodes
            .iter()
            .map(|n| match n.joint {
                Joint::Revolute { default, .. } => default,
                Joint::Fixed | Joint::AimY { .. } => 0.0,
            })
            .collect()
    }

    /// World transform of every node for the given per-node joint values
    /// (indexed like `nodes`; values are clamped to joint limits).
    pub fn world_transforms(&self, pose: &[f32]) -> Vec<Mat4> {
        let mut out: Vec<Mat4> = Vec::with_capacity(self.nodes.len());
        for (i, n) in self.nodes.iter().enumerate() {
            let local = match n.joint {
                Joint::Fixed => Mat4::from_translation(Vec3::from(n.origin)),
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
        Ok(())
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
        };
        Scene {
            materials: vec![Material {
                name: "paint".into(),
                base_color: [1.0, 0.5, 0.0],
                roughness: 0.5,
                metallic: 0.0,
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
