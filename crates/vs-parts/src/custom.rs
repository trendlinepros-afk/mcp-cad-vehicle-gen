//! Custom equipment: any machine assembled from CAD parts, for equipment
//! without a dedicated generator yet (generator sets, pump skids,
//! compressors, light towers...). Claude composes it over MCP or the chat.
//!
//! Each part is a solid (box, cylinder, sphere, extruded profile or tube)
//! with optional rounded edges, a material, a position and rotation, an
//! optional parent, and an optional hinge. Positions are in the parent
//! part's frame (its pivot point; the parent's own rotation is not applied
//! to children). Machine axes: X forward, Y left, Z up, metres.

use std::collections::HashMap;
use std::f64::consts::PI;

use serde::{Deserialize, Serialize};
use vs_kernel::{Kernel, Profile, TessellationParams, Transform};
use vs_scene::{Joint, Material, Scene};

use crate::builder::{soften, srgb_to_linear, tube, BuildError, BuildResult, Ctx, NodeBuilder};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Axis {
    X,
    Y,
    #[default]
    Z,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Shape {
    /// Box centred on the part position.
    Box {
        size: [f64; 3],
    },
    /// Cylinder centred on the part position, along `axis`.
    Cylinder {
        radius: f64,
        length: f64,
        #[serde(default)]
        axis: Axis,
    },
    Sphere {
        radius: f64,
    },
    /// Closed 2-D outline extruded symmetrically: the outline lies in the
    /// plane normal to `axis` (for axis Y: points are (x, z), a side profile).
    Extrude {
        points: Vec<[f64; 2]>,
        thickness: f64,
        #[serde(default)]
        axis: Axis,
    },
    /// Pipe from `from` to `to` (relative to the part position).
    Tube {
        from: [f64; 3],
        to: [f64; 3],
        radius: f64,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomMaterial {
    pub name: String,
    /// sRGB 0-1.
    pub color: [f32; 3],
    #[serde(default = "half")]
    pub roughness: f32,
    #[serde(default)]
    pub metallic: f32,
    #[serde(default = "one")]
    pub opacity: f32,
    #[serde(default = "wear")]
    pub wear: f32,
    #[serde(default)]
    pub finish: vs_scene::Finish,
}

fn half() -> f32 {
    0.5
}
fn one() -> f32 {
    1.0
}
fn wear() -> f32 {
    0.3
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Hinge {
    /// Unit axis in the parent frame.
    pub axis: [f32; 3],
    pub min_deg: f32,
    pub max_deg: f32,
    #[serde(default)]
    pub default_deg: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomPart {
    pub name: String,
    #[serde(default)]
    pub parent: Option<String>,
    pub shape: Shape,
    #[serde(default)]
    pub position: [f64; 3],
    /// Rotation of the solid, degrees about X, then Y, then Z.
    #[serde(default)]
    pub rotation_deg: [f64; 3],
    pub material: String,
    /// Edge rounding radius (0 = sharp). Applied when the kernel can.
    #[serde(default)]
    pub fillet: f64,
    /// Makes this part move: it turns about `axis` through its position.
    #[serde(default)]
    pub hinge: Option<Hinge>,
    /// Real-life overlaps with other parts: the only overlaps the
    /// no-clipping rule allows besides this part's own hinge. `pin`: a pin or
    /// shaft through both at `point` (this part's frame) within `radius`;
    /// `slides`: one telescopes inside the other; `meshes`: gears, chains.
    #[serde(default)]
    pub contacts: Vec<CustomContact>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomContact {
    /// The other part's name.
    pub with: String,
    #[serde(flatten)]
    pub kind: vs_scene::rules::ContactKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomMachine {
    pub materials: Vec<CustomMaterial>,
    pub parts: Vec<CustomPart>,
    /// 0 = brand new ... 1 = derelict.
    #[serde(default = "condition")]
    pub condition: f32,
}

fn condition() -> f32 {
    0.35
}

impl Default for CustomMachine {
    fn default() -> Self {
        Self {
            materials: Vec::new(),
            parts: Vec::new(),
            condition: condition(),
        }
    }
}

impl CustomMachine {
    pub fn validate(&self) -> BuildResult<()> {
        let mut names = HashMap::new();
        for (i, p) in self.parts.iter().enumerate() {
            if p.name.trim().is_empty() {
                return Err(BuildError::Param(format!("part {i} has no name")));
            }
            if names.insert(p.name.as_str(), i).is_some() {
                return Err(BuildError::Param(format!(
                    "two parts are named `{}`",
                    p.name
                )));
            }
            if !self.materials.iter().any(|m| m.name == p.material) {
                return Err(BuildError::Param(format!(
                    "part `{}`: unknown material `{}`",
                    p.name, p.material
                )));
            }
        }
        for p in &self.parts {
            if let Some(parent) = &p.parent {
                let Some(&pi) = names.get(parent.as_str()) else {
                    return Err(BuildError::Param(format!(
                        "part `{}`: unknown parent `{parent}`",
                        p.name
                    )));
                };
                // Parents must be listed before children (also rules out cycles).
                if pi >= names[p.name.as_str()] {
                    return Err(BuildError::Param(format!(
                        "part `{}`: list parent `{parent}` before it",
                        p.name
                    )));
                }
            }
            if let Some(h) = &p.hinge {
                if h.min_deg > h.max_deg || h.default_deg < h.min_deg || h.default_deg > h.max_deg {
                    return Err(BuildError::Param(format!(
                        "part `{}`: hinge limits out of order",
                        p.name
                    )));
                }
            }
        }
        Ok(())
    }
}

fn axis_rotation(axis: Axis) -> Transform {
    match axis {
        Axis::Z => Transform::IDENTITY,
        Axis::X => Transform::rotation([0.0, 1.0, 0.0], PI / 2.0),
        Axis::Y => Transform::rotation([1.0, 0.0, 0.0], -PI / 2.0),
    }
}

/// Build the scene: one node per part.
pub fn build<K: Kernel>(k: &mut K, m: &CustomMachine) -> BuildResult<Scene> {
    m.validate()?;
    let mut ctx = Ctx::new(
        k,
        TessellationParams {
            linear_deflection: 0.003,
            angular_deflection: 0.3,
        },
    );
    let mat_index: HashMap<&str, usize> = m
        .materials
        .iter()
        .enumerate()
        .map(|(i, mm)| (mm.name.as_str(), i))
        .collect();
    let mut node_of: HashMap<&str, usize> = HashMap::new();
    if m.parts.is_empty() {
        // An empty root so the scene is valid while Claude starts building.
        ctx.push(NodeBuilder::new("root", None, [0.0; 3], Joint::Fixed))?;
    }
    for p in &m.parts {
        let parent = p.parent.as_deref().map(|n| node_of[n]);
        let joint = match &p.hinge {
            Some(h) => Joint::Revolute {
                axis: h.axis,
                min: h.min_deg.to_radians(),
                max: h.max_deg.to_radians(),
                default: h.default_deg.to_radians(),
            },
            None => Joint::Fixed,
        };
        let mut nb = NodeBuilder::new(&p.name, parent, p.position, joint);
        let k = &mut *ctx.k;
        let solid = match &p.shape {
            Shape::Box { size } => {
                let b = k.make_box(*size)?;
                k.transform(
                    b,
                    &Transform::translation([-size[0] / 2.0, -size[1] / 2.0, -size[2] / 2.0]),
                )?
            }
            Shape::Cylinder {
                radius,
                length,
                axis,
            } => {
                let c = k.make_cylinder(*radius, *length)?;
                let c = k.transform(c, &Transform::translation([0.0, 0.0, -length / 2.0]))?;
                k.transform(c, &axis_rotation(*axis))?
            }
            Shape::Sphere { radius } => k.make_sphere(*radius)?,
            Shape::Extrude {
                points,
                thickness,
                axis,
            } => {
                let e = k.extrude(
                    &Profile {
                        points: points.clone(),
                    },
                    *thickness,
                )?;
                let e = k.transform(e, &Transform::translation([0.0, 0.0, -thickness / 2.0]))?;
                // Profile coordinates map to the two remaining axes in order.
                let r = match axis {
                    Axis::Z => Transform::IDENTITY,
                    Axis::Y => Transform::rotation([1.0, 0.0, 0.0], PI / 2.0),
                    Axis::X => {
                        // (u, v, w) -> (w, u, v): rotate about (1,1,1) by 120°.
                        Transform::rotation([1.0, 1.0, 1.0], 2.0 * PI / 3.0)
                    }
                };
                k.transform(e, &r)?
            }
            Shape::Tube { from, to, radius } => tube(k, *from, *to, *radius)?,
        };
        let solid = if p.fillet > 0.0 {
            soften(k, solid, p.fillet)
        } else {
            solid
        };
        let [rx, ry, rz] = p.rotation_deg;
        let mut s = solid;
        for (axis, deg) in [
            ([1.0, 0.0, 0.0], rx),
            ([0.0, 1.0, 0.0], ry),
            ([0.0, 0.0, 1.0], rz),
        ] {
            if deg != 0.0 {
                s = k.transform(s, &Transform::rotation(axis, deg.to_radians()))?;
            }
        }
        nb.add(mat_index[p.material.as_str()], s);
        let idx = ctx.push(nb)?;
        node_of.insert(p.name.as_str(), idx);
        for c in &p.contacts {
            ctx.contact(&p.name, &c.with, c.kind.clone());
        }
    }
    let materials = m
        .materials
        .iter()
        .map(|mm| Material {
            name: mm.name.clone(),
            base_color: srgb_to_linear(mm.color),
            roughness: mm.roughness,
            metallic: mm.metallic,
            wear: mm.wear,
            opacity: mm.opacity,
            finish: mm.finish,
            layers: Default::default(),
            emissive: 0.0,
        })
        .collect();
    let mut scene = ctx.finish(materials)?;
    scene.condition = m.condition.clamp(0.0, 1.0);
    // Hinges stop where the part would meet another (real end stops).
    vs_scene::rules::fit_joint_limits(&mut scene, &Default::default());
    Ok(scene)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vs_kernel::preview::PreviewKernel;

    /// A small generator set: skid, enclosure, door on a hinge, exhaust.
    fn genset() -> CustomMachine {
        serde_json::from_str(
            r#"{
              "materials": [
                {"name": "paint", "color": [0.1, 0.35, 0.2]},
                {"name": "steel", "color": [0.4, 0.4, 0.4], "metallic": 0.8}
              ],
              "parts": [
                {"name": "skid", "shape": {"type": "box", "size": [4.0, 1.4, 0.2]}, "position": [0, 0, 0.1], "material": "steel"},
                {"name": "enclosure", "parent": "skid", "shape": {"type": "box", "size": [3.8, 1.3, 1.6]}, "position": [0, 0, 0.9], "material": "paint", "fillet": 0.03},
                {"name": "door", "parent": "enclosure", "shape": {"type": "box", "size": [1.0, 0.02, 1.4]}, "position": [0.5, 0.66, 0],
                 "material": "paint", "hinge": {"axis": [0, 0, 1], "min_deg": 0, "max_deg": 110}},
                {"name": "exhaust", "parent": "enclosure", "shape": {"type": "cylinder", "radius": 0.08, "length": 0.6}, "position": [-1.4, 0.3, 1.1], "material": "steel"},
                {"name": "pipe", "parent": "enclosure", "shape": {"type": "tube", "from": [0, 0, 0], "to": [0.5, 0, 0.5], "radius": 0.03}, "position": [1.0, 0, 0.8], "material": "steel"},
                {"name": "fin", "parent": "enclosure", "shape": {"type": "extrude", "points": [[0,0],[0.4,0],[0.2,0.3]], "thickness": 0.02, "axis": "y"}, "position": [0, 0, 0.8], "material": "steel"}
              ]
            }"#,
        )
        .unwrap()
    }

    #[test]
    fn builds_a_jointed_assembly() {
        let s = build(&mut PreviewKernel::new(), &genset()).unwrap();
        assert_eq!(s.nodes.len(), 6);
        assert_eq!(s.joints().len(), 1);
        let (min, max) = s.bounds(&s.default_pose()).unwrap();
        assert!(
            (max.x - min.x - 4.0).abs() < 0.01,
            "length {}",
            max.x - min.x
        );
        assert!(max.z > 2.2 && max.z < 2.5, "height {}", max.z);
    }

    #[test]
    fn rejects_bad_references() {
        let mut m = genset();
        m.parts[1].material = "chrome".into();
        assert!(build(&mut PreviewKernel::new(), &m)
            .unwrap_err()
            .to_string()
            .contains("chrome"));
        let mut m = genset();
        m.parts.swap(0, 1);
        assert!(build(&mut PreviewKernel::new(), &m).is_err());
    }

    #[test]
    fn empty_machine_is_valid() {
        let s = build(&mut PreviewKernel::new(), &CustomMachine::default()).unwrap();
        s.validate().unwrap();
    }
}
