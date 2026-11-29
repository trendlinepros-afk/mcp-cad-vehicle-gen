//! The MCP tools. Each returns MCP content blocks (text and images).

use std::path::{Path, PathBuf};

use base64::Engine;
use serde_json::{json, Value};
use vs_parts::{custom::CustomMachine, excavator, Machine};
use vs_project::{MachineClass, Project, MACHINE_FILE, SPEC_FILE};
use vs_research::{MachineSpec, SpecValue};

/// Projects live where the app keeps them (Documents/Vehicle Studio), or
/// in VEHICLE_STUDIO_PROJECTS.
pub fn projects_root() -> PathBuf {
    if let Some(p) = std::env::var_os("VEHICLE_STUDIO_PROJECTS") {
        return PathBuf::from(p);
    }
    dirs::document_dir()
        .or_else(dirs::data_dir)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Vehicle Studio")
}

fn tool(name: &str, description: &str, properties: Value, required: &[&str]) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": { "type": "object", "properties": properties, "required": required },
    })
}

fn project_prop() -> Value {
    json!({ "type": "string", "description": "Project folder name (from list_projects) or full path." })
}

pub fn list() -> Vec<Value> {
    let p = project_prop();
    vec![
        tool("list_projects", "List machine projects with their class, make/model and folder name.", json!({}), &[]),
        tool(
            "create_project",
            "Create a project for one machine or piece of equipment. Make and model are optional: give them when known so the real specifications can be researched.",
            json!({
                "name": { "type": "string" },
                "class": { "type": "string", "enum": ["excavator", "dozer", "loader", "truck", "trailer", "wash_plant", "crane", "generator_set", "pump_system", "compressor", "light_tower", "other"] },
                "make": { "type": "string" }, "model": { "type": "string" }, "variant": { "type": "string" }
            }),
            &["name", "class"],
        ),
        tool("get_project", "Project details: class, make/model, photos, whether a spec and a machine exist.", json!({ "project": p }), &["project"]),
        tool("set_identity", "Set or clear the real machine's make, model and variant (used only for research, never in the model).",
            json!({ "project": p, "make": { "type": "string" }, "model": { "type": "string" }, "variant": { "type": "string" } }), &["project"]),
        tool("add_photo", "Copy a reference photo (local file path) into the project.", json!({ "project": p, "path": { "type": "string" } }), &["project", "path"]),
        tool("list_photos", "List the project's reference photos (full paths).", json!({ "project": p }), &["project"]),
        tool("get_spec", "The researched specification saved in the project, with sources.", json!({ "project": p }), &["project"]),
        tool(
            "set_spec",
            "Record the machine's real specifications you researched (manufacturer spec sheet first). Each value needs its source URL and the verbatim text it came from. Standard keys are listed in the error if you use an unknown one; put anything else in extras.",
            json!({
                "project": p,
                "class": { "type": "string" },
                "notes": { "type": "string", "description": "Configuration chosen (boom/stick/options) and anything uncertain." },
                "values": { "type": "array", "items": { "type": "object", "properties": {
                    "key": { "type": "string", "enum": vs_research::SPEC_KEYS.iter().map(|k| k.0).collect::<Vec<_>>() },
                    "value": { "type": "number" }, "source_url": { "type": "string" }, "quote": { "type": "string" },
                    "confidence": { "type": "number", "description": "1 = official spec sheet; lower for dealer pages or derived values." }
                }, "required": ["key", "value", "source_url", "quote", "confidence"] } },
                "extras": { "type": "array", "items": { "type": "object", "properties": {
                    "key": { "type": "string" }, "value": { "type": "number" }, "unit": { "type": "string" },
                    "source_url": { "type": "string" }, "quote": { "type": "string" }, "confidence": { "type": "number" }
                }, "required": ["key", "value", "unit", "source_url", "quote", "confidence"] } }
            }),
            &["project", "values"],
        ),
        tool("apply_spec", "Excavators: set the generator's parameters from the saved spec (typical proportions fill gaps). Returns what was set and why.", json!({ "project": p }), &["project"]),
        tool("get_machine", "The project's parametric machine (family and parameters, or custom parts).", json!({ "project": p }), &["project"]),
        tool("machine_fields", "Excavator parameters with their limits, and the class presets.", json!({}), &[]),
        tool("set_machine_params", "Excavators: change parameters (merged into the current ones), then rebuild to check they're valid.",
            json!({ "project": p, "params": { "type": "object", "description": "Any subset of the excavator parameters (see machine_fields)." } }), &["project", "params"]),
        tool("use_preset", "Excavators: start from a class preset (see machine_fields).", json!({ "project": p, "preset": { "type": "string" } }), &["project", "preset"]),
        tool(
            "set_custom_machine",
            "Any equipment: replace the project's machine with a custom assembly of CAD parts. Parts: box{size}, cylinder{radius,length,axis}, sphere{radius}, extrude{points,thickness,axis}, tube{from,to,radius}; each with position, rotation_deg, material, fillet (edge radius), optional parent (listed earlier) and optional hinge{axis,min_deg,max_deg,default_deg} for moving parts. Materials: name, color (sRGB 0-1), roughness, metallic, opacity, wear. Metres, X forward, Y left, Z up.",
            json!({ "project": p, "machine": { "type": "object", "properties": { "materials": { "type": "array" }, "parts": { "type": "array" } }, "required": ["materials", "parts"] } }),
            &["project", "machine"],
        ),
        tool(
            "render_view",
            "Render the machine as a PNG to compare with the photos. yaw 0 looks from the front (+X), 90 from the left; pitch is degrees above the horizon. pose sets joints by name (degrees, or metres for track travel).",
            json!({ "project": p, "yaw_deg": { "type": "number" }, "pitch_deg": { "type": "number" }, "zoom": { "type": "number" },
                    "width": { "type": "integer" }, "height": { "type": "integer" }, "pose": { "type": "object" } }),
            &["project"],
        ),
        tool("knowledge_search", "Search the built-in machinery knowledge base (hydraulics, linkages, engines, drivetrains, machine types, wear, branding removal).",
            json!({ "query": { "type": "string" }, "limit": { "type": "integer" } }), &["query"]),
        tool("knowledge_article", "Read one knowledge-base article in full.", json!({ "id": { "type": "string" } }), &["id"]),
        tool("knowledge_class", "A machine class: what hinges on what, which actuator drives each joint, and the assemblies a realistic model needs.",
            json!({ "id": { "type": "string", "description": "excavator, dozer, wheel_loader, motor_grader, articulated_hauler, haul_truck, backhoe_loader, scraper" } }), &["id"]),
        tool("typical_excavator", "Typical excavator dimensions for an operating weight (approximate).", json!({ "operating_weight_t": { "type": "number" } }), &["operating_weight_t"]),
        tool("calc_cylinder", "Hydraulic cylinder push/pull force, extend/retract speed and hydraulic power.",
            json!({ "bore_mm": { "type": "number" }, "rod_mm": { "type": "number" }, "pressure_mpa": { "type": "number" }, "flow_lpm": { "type": "number" } }),
            &["bore_mm", "rod_mm", "pressure_mpa"]),
    ]
}

fn text(s: impl Into<String>) -> Vec<Value> {
    vec![json!({ "type": "text", "text": s.into() })]
}

fn pretty(v: &impl serde::Serialize) -> String {
    serde_json::to_string_pretty(v).unwrap_or_default()
}

fn s<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args[key]
        .as_str()
        .ok_or_else(|| format!("`{key}` is required"))
}

pub struct Server {
    root: PathBuf,
    worker: Option<vs_build::Worker>,
    renderer: Option<vs_render::Renderer>,
}

impl Server {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            worker: None,
            renderer: None,
        }
    }

    fn project(&self, args: &Value) -> Result<Project, String> {
        let name = s(args, "project")?;
        let direct = Path::new(name);
        let path = if direct.is_absolute() {
            direct.to_owned()
        } else {
            self.root.join(name)
        };
        Project::open(&path).map_err(|e| format!("no project `{name}`: {e}"))
    }

    fn machine(&self, p: &Project) -> Result<Machine, String> {
        let file = p.path.join(MACHINE_FILE);
        if file.is_file() {
            return vs_project::read_json(&file).map_err(|e| e.to_string());
        }
        Ok(match p.meta.machine_class {
            MachineClass::Excavator => Machine::Excavator {
                params: Default::default(),
            },
            _ => Machine::Custom {
                params: Default::default(),
            },
        })
    }

    fn build(&mut self, m: &Machine) -> Result<(String, String), String> {
        let w = self.worker.get_or_insert_with(vs_build::Worker::default);
        let b = w.build(m)?;
        Ok((b.scene_json, b.kernel))
    }

    /// Validate by building, then save; the app picks the change up live.
    fn save_machine(&mut self, p: &mut Project, m: &Machine) -> Result<String, String> {
        let (scene, kernel) = self.build(m)?;
        vs_project::write_json(&p.path.join(MACHINE_FILE), m).map_err(|e| e.to_string())?;
        p.touch().map_err(|e| e.to_string())?;
        let scene: vs_scene::Scene = serde_json::from_str(&scene).map_err(|e| e.to_string())?;
        Ok(format!(
            "Saved. Built on {kernel}: {} parts, {} triangles, {} moving joints.",
            scene.nodes.len(),
            scene.triangle_count(),
            scene.joints().len()
        ))
    }

    fn check_branding(p: &Project, names: impl Iterator<Item = String>) -> Result<(), String> {
        let marks: Vec<String> = [&p.meta.make, &p.meta.model]
            .into_iter()
            .flatten()
            .map(|m| m.to_lowercase())
            .filter(|m| m.len() >= 2)
            .collect();
        for n in names {
            let low = n.to_lowercase();
            if let Some(m) = marks.iter().find(|m| low.contains(m.as_str())) {
                return Err(format!("`{n}` contains the brand or model name `{m}`; use a generic name (the replica must be brand-free)"));
            }
        }
        Ok(())
    }

    pub fn call(&mut self, name: &str, args: &Value) -> Result<Vec<Value>, String> {
        match name {
            "list_projects" => {
                let l = vs_project::list(&self.root).map_err(|e| e.to_string())?;
                let rows: Vec<Value> = l
                    .projects
                    .iter()
                    .map(|p| {
                        json!({
                            "project": p.path.file_name().map(|f| f.to_string_lossy().into_owned()),
                            "name": p.meta.name, "class": p.meta.machine_class,
                            "make": p.meta.make, "model": p.meta.model, "variant": p.meta.variant,
                        })
                    })
                    .collect();
                Ok(text(format!(
                    "Projects in {}:\n{}",
                    self.root.display(),
                    pretty(&rows)
                )))
            }
            "create_project" => {
                let class: MachineClass = serde_json::from_value(args["class"].clone())
                    .map_err(|e| format!("class: {e}"))?;
                let mut p = Project::create(&self.root, s(args, "name")?, class)
                    .map_err(|e| e.to_string())?;
                let g = |k: &str| args[k].as_str().unwrap_or("");
                p.set_identity(g("make"), g("model"), g("variant"))
                    .map_err(|e| e.to_string())?;
                let folder = p.path.file_name().unwrap().to_string_lossy().into_owned();
                Ok(text(format!(
                    "Created project `{folder}` at {}.",
                    p.path.display()
                )))
            }
            "get_project" => {
                let p = self.project(args)?;
                let photos = photos(&p);
                Ok(text(pretty(&json!({
                    "path": p.path, "meta": p.meta, "photos": photos,
                    "has_spec": p.path.join(SPEC_FILE).is_file() && vs_project::read_json::<MachineSpec>(&p.path.join(SPEC_FILE)).is_ok(),
                    "has_machine": p.path.join(MACHINE_FILE).is_file(),
                }))))
            }
            "set_identity" => {
                let mut p = self.project(args)?;
                let g = |k: &str| args[k].as_str().unwrap_or("");
                p.set_identity(g("make"), g("model"), g("variant"))
                    .map_err(|e| e.to_string())?;
                Ok(text("Saved."))
            }
            "add_photo" => {
                let p = self.project(args)?;
                let src = PathBuf::from(s(args, "path")?);
                let name = src.file_name().ok_or("not a file path")?;
                let dst = p.path.join("photos").join(name);
                std::fs::copy(&src, &dst)
                    .map_err(|e| format!("couldn't copy {}: {e}", src.display()))?;
                Ok(text(format!("Added {}.", dst.display())))
            }
            "list_photos" => {
                let p = self.project(args)?;
                Ok(text(pretty(&photos(&p))))
            }
            "get_spec" => {
                let p = self.project(args)?;
                match vs_project::read_json::<MachineSpec>(&p.path.join(SPEC_FILE)) {
                    Ok(spec) => Ok(text(pretty(&spec))),
                    Err(_) => Ok(text("No researched spec yet.")),
                }
            }
            "set_spec" => {
                let p = self.project(args)?;
                let parse = |key: &str, standard: bool| -> Result<Vec<SpecValue>, String> {
                    let mut out = Vec::new();
                    for v in args[key].as_array().into_iter().flatten() {
                        let k = v["key"].as_str().unwrap_or("").to_owned();
                        let unit = if standard {
                            vs_research::unit_of(&k)
                                .ok_or_else(|| {
                                    format!(
                                        "unknown key `{k}`; standard keys: {}. Put other values in extras.",
                                        vs_research::SPEC_KEYS.iter().map(|k| k.0).collect::<Vec<_>>().join(", ")
                                    )
                                })?
                                .to_owned()
                        } else {
                            v["unit"].as_str().unwrap_or("").to_owned()
                        };
                        let value = v["value"]
                            .as_f64()
                            .ok_or_else(|| format!("`{k}`: value must be a number"))?;
                        out.push(SpecValue {
                            key: k,
                            value,
                            unit,
                            source_url: v["source_url"].as_str().unwrap_or("").to_owned(),
                            quote: v["quote"].as_str().unwrap_or("").to_owned(),
                            confidence: v["confidence"].as_f64().unwrap_or(0.5).clamp(0.0, 1.0),
                        });
                    }
                    Ok(out)
                };
                let spec = MachineSpec {
                    make: p.meta.make.clone().unwrap_or_default(),
                    model: p.meta.model.clone().unwrap_or_default(),
                    variant: p.meta.variant.clone(),
                    class: args["class"].as_str().unwrap_or("other").to_owned(),
                    values: parse("values", true)?,
                    extras: parse("extras", false)?,
                    notes: args["notes"].as_str().unwrap_or("").to_owned(),
                };
                vs_project::write_json(&p.path.join(SPEC_FILE), &spec)
                    .map_err(|e| e.to_string())?;
                Ok(text(format!(
                    "Saved {} values and {} extras.",
                    spec.values.len(),
                    spec.extras.len()
                )))
            }
            "apply_spec" => {
                let mut p = self.project(args)?;
                let spec: MachineSpec = vs_project::read_json(&p.path.join(SPEC_FILE))
                    .map_err(|_| "no spec yet: research and record it with set_spec")?;
                let Machine::Excavator { params } = self.machine(&p)? else {
                    return Err("apply_spec is for excavators; build custom equipment from the spec with set_custom_machine".into());
                };
                let (params, applied) = vs_research::apply::excavator_params(&spec, &params);
                let summary = self.save_machine(&mut p, &Machine::Excavator { params })?;
                Ok(text(format!("{summary}\n{}", pretty(&applied))))
            }
            "get_machine" => {
                let p = self.project(args)?;
                Ok(text(pretty(&self.machine(&p)?)))
            }
            "machine_fields" => Ok(text(pretty(&json!({
                "excavator": { "fields": excavator::FIELDS, "presets": excavator::PRESETS,
                    "other_params": ["front_guard (bool)", "paint, undercarriage, cylinder_paint, bucket_paint (sRGB 0-1)"] }
            })))),
            "set_machine_params" => {
                let mut p = self.project(args)?;
                let Machine::Excavator { params } = self.machine(&p)? else {
                    return Err("this project is custom equipment: use set_custom_machine".into());
                };
                let mut current = serde_json::to_value(&params).map_err(|e| e.to_string())?;
                let changes = args["params"]
                    .as_object()
                    .ok_or("`params` must be an object")?;
                for (k, v) in changes {
                    if current.get(k).is_none() {
                        return Err(format!("unknown parameter `{k}` (see machine_fields)"));
                    }
                    current[k] = v.clone();
                }
                let params: excavator::Params =
                    serde_json::from_value(current).map_err(|e| e.to_string())?;
                params.validate().map_err(|e| e.to_string())?;
                Ok(text(
                    self.save_machine(&mut p, &Machine::Excavator { params })?,
                ))
            }
            "use_preset" => {
                let mut p = self.project(args)?;
                let params = excavator::preset(s(args, "preset")?)
                    .ok_or("unknown preset (see machine_fields)")?;
                Ok(text(
                    self.save_machine(&mut p, &Machine::Excavator { params })?,
                ))
            }
            "set_custom_machine" => {
                let mut p = self.project(args)?;
                let m: CustomMachine = serde_json::from_value(args["machine"].clone())
                    .map_err(|e| format!("machine: {e}"))?;
                Self::check_branding(
                    &p,
                    m.parts
                        .iter()
                        .map(|x| x.name.clone())
                        .chain(m.materials.iter().map(|x| x.name.clone())),
                )?;
                m.validate().map_err(|e| e.to_string())?;
                Ok(text(
                    self.save_machine(&mut p, &Machine::Custom { params: m })?,
                ))
            }
            "render_view" => self.render(args),
            "knowledge_search" => {
                let hits = vs_knowledge::articles::search(
                    s(args, "query")?,
                    args["limit"].as_u64().unwrap_or(6) as usize,
                );
                Ok(text(pretty(&hits)))
            }
            "knowledge_article" => {
                let a = vs_knowledge::articles::get(s(args, "id")?)
                    .ok_or("no such article (use knowledge_search)")?;
                Ok(text(format!("# {}\n{}\n\n{}", a.title, a.summary, a.body)))
            }
            "knowledge_class" => {
                let c = vs_knowledge::classes::get(s(args, "id")?).ok_or("unknown class")?;
                Ok(text(pretty(&c)))
            }
            "typical_excavator" => {
                let w = args["operating_weight_t"]
                    .as_f64()
                    .ok_or("operating_weight_t is required")?;
                Ok(text(pretty(&vs_knowledge::classes::excavator_typical(w))))
            }
            "calc_cylinder" => {
                let n = |k: &str| args[k].as_f64().ok_or(format!("`{k}` is required"));
                let f = vs_knowledge::calc::cylinder_force(
                    n("bore_mm")?,
                    n("rod_mm")?,
                    n("pressure_mpa")?,
                );
                let mut out = json!({ "push_kn": f.push_kn, "pull_kn": f.pull_kn });
                if let Some(q) = args["flow_lpm"].as_f64() {
                    let (e, r) = vs_knowledge::calc::cylinder_speed(q, n("bore_mm")?, n("rod_mm")?);
                    out["extend_m_s"] = json!(e);
                    out["retract_m_s"] = json!(r);
                    out["hydraulic_kw"] = json!(vs_knowledge::calc::hydraulic_power_kw(
                        n("pressure_mpa")?,
                        q
                    ));
                }
                Ok(text(pretty(&out)))
            }
            other => Err(format!("unknown tool `{other}`")),
        }
    }

    fn render(&mut self, args: &Value) -> Result<Vec<Value>, String> {
        let p = self.project(args)?;
        let m = self.machine(&p)?;
        let (scene_json, kernel) = self.build(&m)?;
        let scene: vs_scene::Scene =
            serde_json::from_str(&scene_json).map_err(|e| e.to_string())?;
        let (w, h) = (
            args["width"].as_u64().unwrap_or(1280).clamp(64, 2560) as u32,
            args["height"].as_u64().unwrap_or(800).clamp(64, 2560) as u32,
        );
        let mut pose = scene.default_pose();
        if let Some(obj) = args["pose"].as_object() {
            for j in scene.joints() {
                if let Some(v) = obj.get(&j.name).and_then(|v| v.as_f64()) {
                    pose[j.node] = match j.kind {
                        vs_scene::JointKind::Angle => (v as f32).to_radians(),
                        vs_scene::JointKind::Distance => v as f32,
                    };
                }
            }
        }
        let mut camera = vs_render::Camera {
            yaw: (args["yaw_deg"].as_f64().unwrap_or(40.0) as f32).to_radians(),
            pitch: (args["pitch_deg"].as_f64().unwrap_or(16.0) as f32).to_radians(),
            ..Default::default()
        };
        if let Some(b) = scene.bounds(&pose) {
            camera.frame(b, w as f32 / h as f32);
        }
        camera.zoom(1.0 / args["zoom"].as_f64().unwrap_or(1.0).max(0.05) as f32);
        if self.renderer.is_none() {
            self.renderer = Some(
                vs_render::Renderer::headless().map_err(|e| format!("can't render here: {e}"))?,
            );
        }
        let r = self.renderer.as_mut().unwrap();
        let tris = scene.triangle_count();
        r.set_scene(scene);
        let rgba = r
            .render_rgba(w, h, &camera, &pose)
            .map_err(|e| e.to_string())?;
        let mut png = Vec::new();
        image::write_buffer_with_format(
            &mut std::io::Cursor::new(&mut png),
            &rgba,
            w,
            h,
            image::ExtendedColorType::Rgba8,
            image::ImageFormat::Png,
        )
        .map_err(|e| e.to_string())?;
        let data = base64::engine::general_purpose::STANDARD.encode(&png);
        Ok(vec![
            json!({ "type": "image", "data": data, "mimeType": "image/png" }),
            json!({ "type": "text", "text": format!("{w}x{h}, built on {kernel}, {tris} triangles.") }),
        ])
    }
}

fn photos(p: &Project) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(p.path.join("photos"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path().display().to_string())
        .collect();
    v.sort();
    v
}
