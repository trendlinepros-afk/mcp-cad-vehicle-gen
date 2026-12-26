//! The texture step: how the finished model is painted and weathered.
//!
//! Modelling comes first and shows the machine in clean factory finish.
//! The texture step (Claude studying the photos, or the user in the
//! Texture tab) then sets, per material, the colour, finish and how much
//! each weathering layer shows, and the overall condition. Saved as
//! `texture.json` in the project and applied to every build.

use serde::{Deserialize, Serialize};

use crate::{Finish, Layers, Scene};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct TextureSet {
    /// Where surface patterns come from: the app's own procedural patterns
    /// only (default), or also scanned textures downloaded from the free
    /// libraries (ambientCG, Poly Haven).
    #[serde(default)]
    pub textures: TextureSource,
    /// Overall condition, 0 new .. 1 derelict. None keeps the model's own.
    #[serde(default)]
    pub condition: Option<f32>,
    #[serde(default)]
    pub materials: Vec<MaterialTexture>,
    /// What the texturing was based on (photos used, observations).
    #[serde(default)]
    pub notes: String,
}

#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum TextureSource {
    /// Only the app's own procedural patterns: nothing downloaded.
    #[default]
    Own,
    /// Library textures allowed where chosen (and as each finish's default).
    Library,
}

/// Overrides for one material slot, matched by name.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct MaterialTexture {
    pub name: String,
    /// sRGB 0-1, as sampled from the photos.
    #[serde(default)]
    pub color: Option<[f32; 3]>,
    #[serde(default)]
    pub roughness: Option<f32>,
    #[serde(default)]
    pub metallic: Option<f32>,
    #[serde(default)]
    pub finish: Option<Finish>,
    /// How much grime this surface collects overall (0 clean .. 1 filthy).
    #[serde(default)]
    pub wear: Option<f32>,
    #[serde(default)]
    pub layers: Option<Layers>,
    /// Scanned texture to build the surface from, e.g. "ambientcg:Leather026"
    /// or "polyhaven:fabric_pattern_07" ("" = procedural only; unset = the
    /// default for its finish).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library: Option<String>,
}

pub fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

pub fn linear_to_srgb(c: f32) -> f32 {
    if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

impl TextureSet {
    /// Check values are in range and every material exists in the scene.
    pub fn validate(&self, scene: &Scene) -> Result<(), String> {
        if self.textures == TextureSource::Own {
            if let Some(m) = self
                .materials
                .iter()
                .find(|m| m.library.as_deref().is_some_and(|l| !l.is_empty()))
            {
                return Err(format!(
                    "{}: this project uses its own textures only (textures: \"own\"), so no library texture; its finish's own pattern is used. Set textures: \"library\" to allow downloaded ones.",
                    m.name
                ));
            }
        }
        if let Some(c) = self.condition {
            if !(0.0..=1.0).contains(&c) {
                return Err("condition must be 0 (new) to 1 (derelict)".into());
            }
        }
        for m in &self.materials {
            if !scene.materials.iter().any(|s| s.name == m.name) {
                let names: Vec<&str> = scene.materials.iter().map(|s| s.name.as_str()).collect();
                return Err(format!(
                    "no material `{}`; the model has: {}",
                    m.name,
                    names.join(", ")
                ));
            }
            let unit = |v: Option<f32>, what: &str| match v {
                Some(x) if !(0.0..=1.0).contains(&x) => {
                    Err(format!("{}: {what} must be 0 to 1", m.name))
                }
                _ => Ok(()),
            };
            unit(m.roughness, "roughness")?;
            unit(m.metallic, "metallic")?;
            unit(m.wear, "wear")?;
            if let Some(c) = m.color {
                if c.iter().any(|x| !(0.0..=1.0).contains(x)) {
                    return Err(format!("{}: colour channels must be 0 to 1", m.name));
                }
            }
            if let Some(l) = m.layers {
                let all = [l.chips, l.rust, l.dust, l.mud, l.fade, l.streaks];
                if all.iter().any(|x| !(0.0..=3.0).contains(x)) {
                    return Err(format!("{}: layer strengths must be 0 to 3", m.name));
                }
            }
        }
        Ok(())
    }

    /// Paint the scene and mark it textured.
    pub fn apply(&self, scene: &mut Scene) {
        if let Some(c) = self.condition {
            scene.condition = c.clamp(0.0, 1.0);
        }
        for t in &self.materials {
            let Some(m) = scene.materials.iter_mut().find(|m| m.name == t.name) else {
                continue;
            };
            if let Some(c) = t.color {
                m.base_color = c.map(srgb_to_linear);
            }
            if let Some(v) = t.roughness {
                m.roughness = v;
            }
            if let Some(v) = t.metallic {
                m.metallic = v;
            }
            if let Some(v) = t.finish {
                m.finish = v;
            }
            if let Some(v) = t.wear {
                m.wear = v;
            }
            if let Some(v) = t.layers {
                m.layers = v;
            }
        }
        scene.textured = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Material;

    fn scene() -> Scene {
        Scene {
            nodes: vec![],
            materials: vec![Material {
                name: "M_Paint".into(),
                base_color: [1.0, 0.5, 0.0],
                roughness: 0.4,
                metallic: 0.0,
                wear: 0.3,
                opacity: 1.0,
                finish: Finish::Paint,
                layers: Layers::default(),
                emissive: 0.0,
            }],
            paths: vec![],
            hoses: vec![],
            condition: 0.35,
            textured: false,
            contacts: vec![],
            rubs: vec![],
        }
    }

    #[test]
    fn applies_overrides_and_marks_textured() {
        let mut s = scene();
        let t = TextureSet {
            condition: Some(0.7),
            materials: vec![MaterialTexture {
                name: "M_Paint".into(),
                color: Some([1.0, 1.0, 1.0]),
                layers: Some(Layers {
                    mud: 2.5,
                    ..Default::default()
                }),
                ..Default::default()
            }],
            notes: String::new(),
            ..Default::default()
        };
        t.validate(&s).unwrap();
        t.apply(&mut s);
        assert!(s.textured);
        assert_eq!(s.condition, 0.7);
        assert!((s.materials[0].base_color[0] - 1.0).abs() < 1e-5);
        assert_eq!(s.materials[0].layers.mud, 2.5);
        assert_eq!(s.materials[0].roughness, 0.4);
    }

    #[test]
    fn rejects_unknown_materials_and_bad_values() {
        let s = scene();
        let bad = |m: MaterialTexture| TextureSet {
            materials: vec![m],
            ..Default::default()
        };
        assert!(bad(MaterialTexture {
            name: "nope".into(),
            ..Default::default()
        })
        .validate(&s)
        .unwrap_err()
        .contains("M_Paint"));
        assert!(bad(MaterialTexture {
            name: "M_Paint".into(),
            roughness: Some(2.0),
            ..Default::default()
        })
        .validate(&s)
        .is_err());
    }

    #[test]
    fn srgb_round_trips() {
        for v in [0.0, 0.02, 0.5, 1.0] {
            assert!((linear_to_srgb(srgb_to_linear(v)) - v).abs() < 1e-4);
        }
    }
}
