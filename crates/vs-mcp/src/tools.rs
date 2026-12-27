//! The MCP tools. Each returns MCP content blocks (text and images).

use std::path::{Path, PathBuf};

use base64::Engine;
use serde_json::{json, Value};
use vs_parts::{custom::CustomMachine, excavator, Machine};
use vs_project::{MachineClass, Project, MACHINE_FILE, SPEC_FILE, TEXTURE_FILE};
use vs_research::{MachineSpec, SpecValue};
use vs_scene::texture::{MaterialTexture, TextureSet};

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
    let mut tools = vec![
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
        tool("add_photo", "Copy a reference photo (local file path) into the project.",
            json!({ "project": p, "path": { "type": "string" }, "view": { "type": "string", "description": "front, side, rear, three-quarter, detail..." }, "caption": { "type": "string" } }), &["project", "path"]),
        tool("add_photo_url", "Download a reference photo of the real machine from the web into the project (at least 400 px; prefer large, clear photos at varied angles: aim for 5 to 10 in all).",
            json!({ "project": p, "url": { "type": "string", "description": "Direct image URL." }, "page_url": { "type": "string" },
                    "view": { "type": "string" }, "caption": { "type": "string" } }), &["project", "url"]),
        tool("list_photos", "List the project's reference photos: name, size, and where each came from (user, research, claude) with its view.", json!({ "project": p }), &["project"]),
        tool("get_photo", "Look at one reference photo (downscaled to 1568 px). Study the photos before modelling and again before texturing.",
            json!({ "project": p, "name": { "type": "string", "description": "Photo name from list_photos." } }), &["project", "name"]),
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
        tool("get_machine", "The project's machine as you designed it (materials, parts, tracks, cylinders).", json!({ "project": p }), &["project"]),
        tool("set_machine_params", "Only for older projects made with the retired excavator generator: change their parameters. Every new model is designed from scratch with set_custom_machine.",
            json!({ "project": p, "params": { "type": "object" } }), &["project", "params"]),
        tool(
            "get_schema",
            "The format of anything you send, with notes and a worked example: custom_machine (read first), pieces (large ready-made pieces: booms, cabs, bodies, tracks...), details (small ready-made details: bolts, hoses, lights...), part, shape, detail, hinge, game_spec, game_numbers (every field name of its `machine`, `bed`, `hitch` and `tow`), texture.",
            json!({ "of": { "type": "string", "enum": SCHEMAS }, "full": { "type": "boolean" } }),
            &["of"],
        ),
        tool(
            "next_step",
            "What to do next on this project, from where it stands, and whether it is finished. Call it FIRST, after every stage, and when starting a new chat on an existing project; it names the tool to use. A machine is finished only when this says FINISHED.",
            json!({ "project": p }),
            &["project"],
        ),
        tool(
            "list_versions",
            "Every saved version of the machine (each save that passed the build rules), newest last: number, time, parts, triangles. Also says if the last change was refused.",
            json!({ "project": p }),
            &["project"],
        ),
        tool(
            "restore_version",
            "Bring back an earlier version of the machine (from list_versions). It is checked against the build rules again and saved as a new version, so nothing is lost.",
            json!({ "project": p, "version": { "type": "integer" } }),
            &["project", "version"],
        ),
        tool(
            "delete_project",
            "Remove a project (model, versions, photos, exports) from the projects. Its folder is moved to `_deleted` inside the projects folder, not destroyed. Only when the user asked for it: call without confirm to see what would go, then again with confirm set to the project's exact name.",
            json!({ "project": p, "confirm": { "type": "string", "description": "The project's name, to confirm." } }),
            &["project"],
        ),
        tool(
            "picture_set",
            "The standard pictures of the machine in the studio (soft sky, one sun, plain ground, reflections), 1920x1080 each: front three-quarter, rear three-quarter, side, a working pose, cab close-up, the operator's view from the seat camera, and the busiest joint (where parts, pins and cylinders meet: the area most likely to look wrong). Written to the pack's side folder `exports/<id>_source/pictures/`; small copies come back here to look at.",
            json!({ "project": p }),
            &["project"],
        ),
        tool(
            "piece_anchors",
            "Where other parts connect to a ready-made piece with the settings you chose: every pin centre, lug, mount and port, in the frame of the part the piece is in (its position and rotation_deg applied). Use these numbers for the positions of child parts, hinges and cylinder ends instead of estimating. Also gives the triangle count, for small details (tyre, work_light, seat...) too: add them up before you build.",
            json!({ "piece": { "type": "object", "description": "The piece exactly as it goes in a part's details: {kind, ...settings, position, rotation_deg}." } }),
            &["piece"],
        ),
        tool(
            "get_class_guide",
            "Typical sizes, proportions and numbers (weight, engine, hydraulics, tyres) for a kind of machine, what makes it look real, and the order to build it in. Free of charge; use it before designing and for the game block instead of guessing.",
            json!({ "class": { "type": "string", "description": "In plain words with the size, e.g. \"3.5 tonne mini excavator\", \"single-axle dump truck\", \"tandem dump trailer\"." } }),
            &["class"],
        ),
        tool(
            "review_machine",
            "The review loop; a machine isn't finished without it. Without `faults`: returns the pictures (studio and low sun) with the list of areas to judge and what the last pass found. With `faults`: records this pass's ten worst differences from the real machine. Fix them, then call again, saying in `fixed` how each earlier fault was put right; repeat until a pass finds nothing (at least two passes).",
            json!({ "project": p, "faults": { "type": "array", "maxItems": 10, "items": { "type": "object", "properties": {
                "area": { "type": "string", "enum": ["silhouette", "cab", "front", "wheels_tracks", "arm", "hoses", "handles_steps", "underside", "paint", "wear"] },
                "part": { "type": "string", "description": "The part's name in the model." },
                "fault": { "type": "string", "description": "What differs from the real machine and what it should be." },
                "cannot_fix": { "type": "boolean", "description": "Only for a fault you tried to put right and couldn't; needs `tried`." },
                "tried": { "type": "string", "description": "With cannot_fix: what you tried in the model (ready-made pieces and custom shapes) and how it failed." } },
                "required": ["area", "part", "fault"] } },
                "fixed": { "type": "array", "description": "For each fault of the last pass that this list leaves out: its part and how it was fixed.", "items": { "type": "object", "properties": {
                    "part": { "type": "string" }, "how": { "type": "string" } }, "required": ["part", "how"] } } }),
            &["project"],
        ),
        tool(
            "set_custom_machine",
            "Save the machine's first stage (replaces the project's machine; add the next stages with edit_custom_machine). Metres, X forward, Y left, Z up. machine: {materials: [...], parts: [...], tracks: [...], cylinders: [...], hoses: [...]}. A part is {name, parent?, position, rotation_deg, material, hinge?, shape?/shapes?, details: [ready-made pieces and details by kind]}. Before the first call read get_schema of `custom_machine` (format, rules and an example) and of `pieces` (the ready-made pieces). Every save is checked: nothing may pass through anything in any pose, everything is attached; a refusal says what and where.",
            json!({ "project": p, "machine": { "type": "object", "properties": {
                "materials": { "type": "array" }, "parts": { "type": "array" }, "tracks": { "type": "array" },
                "cylinders": { "type": "array" }, "hoses": { "type": "array" }, "condition": { "type": "number" } }, "required": ["materials", "parts"] } }),
            &["project", "machine"],
        ),
        tool(
            "edit_custom_machine",
            "Change part of the machine without resending all of it (for long builds). upsert_* replace items with the same name in place, or append new ones (a new part's parent must already exist or come earlier in the list); remove deletes parts, tracks, cylinders or hoses by name (remove a part's children too). The whole machine is rebuilt and checked against the hard rules; a change that breaks them is refused and nothing is saved. Same part format as set_custom_machine.",
            json!({ "project": p,
                "upsert_materials": { "type": "array" }, "upsert_parts": { "type": "array" },
                "upsert_tracks": { "type": "array" }, "upsert_cylinders": { "type": "array" }, "upsert_hoses": { "type": "array" },
                "remove": { "type": "array", "items": { "type": "string" } },
                "condition": { "type": "number" } }),
            &["project"],
        ),
        tool(
            "render_view",
            "Render the machine as a picture to compare with the photos. yaw 0 looks from the front (+X), 90 from the left; pitch is degrees above the horizon. pose sets joints by name (degrees, or metres for track travel). For a close-up give look_at (a part's name; the camera turns about its middle, `distance` in metres from it) or target [x,y,z] with distance; eye [x,y,z] looks out from a point (the operator's eyes; yaw_deg 0 = forward). show \"collision\": the game's convex collision shapes as the pack would export them, a colour per body over a ghost of the model (check a bucket's inside is empty, decks and floors flat).",
            json!({ "project": p, "yaw_deg": { "type": "number" }, "pitch_deg": { "type": "number" }, "zoom": { "type": "number" },
                    "width": { "type": "integer" }, "height": { "type": "integer" }, "pose": { "type": "object" },
                    "look_at": { "type": "string" }, "distance": { "type": "number" },
                    "target": { "type": "array", "items": { "type": "number" } }, "eye": { "type": "array", "items": { "type": "number" } },
                    "show": { "type": "string", "enum": ["model", "collision"] } }),
            &["project"],
        ),
        tool(
            "get_texture",
            "The texture step's current settings and the model's material slots (colour as sRGB, roughness, metallic, finish, wear). Texturing comes after the model is right.",
            json!({ "project": p }),
            &["project"],
        ),
        tool(
            "set_texture",
            "The texture step: paint and weather the finished model to match the photos. textures: \"own\" (the default: only the app's own procedural patterns, nothing downloaded; game packs need this) or \"library\" (also scanned CC0 textures from search_textures, per material in `library`). Per material slot (names from get_texture): color (sRGB 0-1, sampled from the photos under neutral light), roughness, metallic, finish (paint, bare_steel, cast_iron, glass, rubber, chrome, leather, fabric, plastic, floor_mat, tread_plate, screen), wear (0 clean..1 filthy), and layers {chips, rust, dust, mud, fade, streaks} (0 none, 1 normal, up to 3). condition sets overall age (0 new, 0.35 working, 0.7 worn, 1 derelict). Entries merge by name unless replace is true. Say what you based it on in notes.",
            json!({ "project": p, "condition": { "type": "number" }, "notes": { "type": "string" }, "replace": { "type": "boolean" },
                    "textures": { "type": "string", "enum": ["own", "library"] },
                    "materials": { "type": "array", "items": { "type": "object", "properties": {
                        "name": { "type": "string" },
                        "color": { "type": "array", "items": { "type": "number" } },
                        "roughness": { "type": "number" }, "metallic": { "type": "number" },
                        "finish": { "type": "string", "enum": ["paint", "bare_steel", "cast_iron", "glass", "rubber", "chrome", "leather", "fabric", "plastic", "floor_mat", "tread_plate", "screen"] },
                        "wear": { "type": "number" },
                        "library": { "type": "string", "description": "Only with textures \"library\": a scanned texture from search_textures, e.g. \"ambientcg:Leather026\" (empty string: the app's own pattern)." },
                        "layers": { "type": "object", "properties": {
                            "chips": { "type": "number" }, "rust": { "type": "number" }, "dust": { "type": "number" },
                            "mud": { "type": "number" }, "fade": { "type": "number" }, "streaks": { "type": "number" } } }
                    }, "required": ["name"] } } }),
            &["project"],
        ),
        tool(
            "check_rules",
            "Check the hard build rules on the current model: no part passes through another (at rest or at any joint limit) and every piece is attached to the machine like the real part. Every save already enforces them; use this to see where the model stands.",
            json!({ "project": p }),
            &["project"],
        ),
        tool(
            "search_textures",
            "Only for projects set to textures \"library\" (set_texture): search the free CC0 texture libraries (ambientCG ~2,000 and Poly Haven ~700 scanned PBR materials) for a surface's texture. Projects use their own procedural patterns by default (fabric weave, leather grain, tread plate, cast iron, floor mat, stipple, mill scale), and game packs must not contain downloaded textures.",
            json!({ "project": p, "query": { "type": "string" }, "source": { "type": "string", "enum": ["ambientcg", "polyhaven"] }, "limit": { "type": "integer" } }),
            &["project", "query"],
        ),
        tool(
            "bake_textures",
            "Finish the texture step: unwrap every part and bake real texture maps (colour, normal, occlusion/roughness/metal) from the library textures and the weathering settings, including edge wear, rust, dirt in crevices, mud, stitched seams and boot prints. Takes from seconds to a few minutes. Rebake after changing the model or texture settings.",
            json!({ "project": p }),
            &["project"],
        ),
        tool(
            "export_model",
            "Export the machine as a glTF binary (.glb) with its node hierarchy, joint limits and baked texture maps, ready to import into Unreal Engine. Returns the file path.",
            json!({ "project": p }),
            &["project"],
        ),
        tool(
            "get_game_spec",
            "The project's game block for Dirt Digger: what the game needs to drive, dig and light the machine (kind, controls, body masses, centre of mass, engine and gears or track drive, hydraulics, the lever on each cylinder and motor, seat, camera, exit, lamps, wheels, places like hitch and bed). Without one yet, returns a draft worked out from the model and the researched spec, each guess listed in `estimated`: check it, correct it and save it with set_game_spec. Also lists what's still missing and each cylinder's numbers.",
            json!({ "project": p }),
            &["project"],
        ),
        tool(
            "set_game_spec",
            "Save the game block (how the machine drives and works in Dirt Digger): merged into the saved block field by field. Start from get_game_spec's draft; get_schema of `game_spec` has every field with notes and an example; get_class_guide has typical numbers. Never invent a field.",
            json!({ "project": p, "game": { "type": "object" },
                    "replace": { "type": "boolean", "description": "Replace the whole block instead of merging these top-level fields into it." } }),
            &["project", "game"],
        ),
        tool(
            "check_game_pack",
            "Run the game's pack rules (the modding kit's checker, plus texture rules) on the machine as it would export, without writing anything. Lists every problem with the part or field and what to do, the values still missing from the game block, each cylinder's numbers and problems, and any make, model, downloaded texture or web address that would end up in the files.",
            json!({ "project": p }),
            &["project"],
        ),
        tool(
            "export_pack",
            "Export the machine as a Dirt Digger machine pack. Default: flat colours with clean material names and no pictures (the game puts grime, dust and scuffs on by rule, so baked dirt would show twice). textured: true bakes the app's own patterns into one shared set for the whole machine in the game's layers (base colour/roughness/metal/normal, wear, dirt; takes minutes); only for what flat colour can't do. The pack: one .zip (manifest, spec sheet, model, 512 px preview) in the project's exports folder, with a side folder `<id>_source/` beside it (report.json, track_shoe.glb for tracked machines). The pictures you reviewed show the worn, textured look; the default pack is clean and flat-coloured, so tell the user which one they have. Runs check_game_pack first and refuses with the list of problems if anything fails. The model: the game's axes, one object per moving body (fixed parts merged into the body they hang on, at most 24 with wheels, cylinder barrels and rods, and a tracked machine's shoe, sprocket, idler and roller, which the game lays round its moving tracks), named places at every pin, cylinder end, wheel, track end, seat, camera, exit and lamp, convex collision, clean flat-colour materials named for their finish. Returns the paths and the report.",
            json!({ "project": p, "textured": { "type": "boolean", "description": "Bake one shared set of pictures in the game's layers (default false: flat colours)." } }),
            &["project"],
        ),
        tool(
            "compare_photo",
            "Put a reference photo beside a render of the model from the given angle (and a blend of both). Match the camera first (yaw_deg, pitch_deg, zoom), then list and fix every difference.",
            json!({ "project": p, "photo": { "type": "string", "description": "Photo name from list_photos." },
                    "yaw_deg": { "type": "number" }, "pitch_deg": { "type": "number" }, "zoom": { "type": "number" }, "pose": { "type": "object" } }),
            &["project", "photo"],
        ),
        tool(
            "get_chat",
            "The conversation in the app's chat box, with details of any pins the messages refer to and the newest screenshots the user pasted (as images). Messages after your last reply are waiting for you: answer them with post_chat.",
            json!({ "project": p, "limit": { "type": "integer" } }),
            &["project"],
        ),
        tool(
            "post_chat",
            "Reply in the app's chat box (the user sees it there). Mention pins as #number.",
            json!({ "project": p, "text": { "type": "string" }, "pins": { "type": "array", "items": { "type": "integer" } } }),
            &["project", "text"],
        ),
        tool(
            "list_pins",
            "Pins the user (or Claude) dropped on the machine to mark issues: number, part, note, status, plan. Start here when the user mentions a pin or an issue.",
            json!({ "project": p }),
            &["project"],
        ),
        tool(
            "get_pin",
            "One pin with a close-up render of the spot (marker shown) and a wider context render, so you can see exactly what the user means.",
            json!({ "project": p, "pin": { "type": "string", "description": "Pin number or id." } }),
            &["project", "pin"],
        ),
        tool(
            "update_pin",
            "Write your plan to fix a pin's issue, change its status (open, planned, fixed, wont_fix) or edit its note. Set status planned with the plan, then fixed once the model is changed.",
            json!({ "project": p, "pin": { "type": "string" }, "plan": { "type": "string" }, "note": { "type": "string" },
                    "status": { "type": "string", "enum": ["open", "planned", "fixed", "wont_fix"] } }),
            &["project", "pin"],
        ),
        tool(
            "add_pin",
            "Drop a pin to point something out to the user: on a part (node name from get_machine/render text), at a point in that part's frame (local) or in world space (world); defaults to the part's centre.",
            json!({ "project": p, "part": { "type": "string" }, "note": { "type": "string" },
                    "local": { "type": "array", "items": { "type": "number" } }, "world": { "type": "array", "items": { "type": "number" } } }),
            &["project", "part", "note"],
        ),
        tool("knowledge_search", "Search the built-in machinery knowledge base (hydraulics, linkages, engines, drivetrains, machine types, wear, branding removal).",
            json!({ "query": { "type": "string" }, "limit": { "type": "integer" } }), &["query"]),
        tool("knowledge_article", "Read one knowledge-base article in full.", json!({ "id": { "type": "string" } }), &["id"]),
        tool("knowledge_class", "A machine class: what hinges on what, which actuator drives each joint, and the assemblies a realistic model needs.",
            json!({ "id": { "type": "string", "description": "excavator, dozer, wheel_loader, motor_grader, articulated_hauler, haul_truck, backhoe_loader, scraper" } }), &["id"]),
        tool("get_job", "The result of a call that answered with a job number because it takes long (baking, exporting, a picture set). Waits up to 20 s; call it again while it says still working.", json!({ "job": { "type": "integer" } }), &["job"]),
        tool("typical_excavator", "Typical excavator dimensions for an operating weight (approximate).", json!({ "operating_weight_t": { "type": "number" } }), &["operating_weight_t"]),
        tool("calc_cylinder", "Hydraulic cylinder push/pull force, extend/retract speed and hydraulic power.",
            json!({ "bore_mm": { "type": "number" }, "rod_mm": { "type": "number" }, "pressure_mpa": { "type": "number" }, "flow_lpm": { "type": "number" } }),
            &["bore_mm", "rod_mm", "pressure_mpa"]),
    ];
    attach_schemas(&mut tools);
    tools
}

/// What edit_custom_machine's lists hold (get_schema has each in full).
fn attach_schemas(tools: &mut [Value]) {
    for t in tools.iter_mut() {
        if t["name"] != "edit_custom_machine" {
            continue;
        }
        for k in ["materials", "parts", "tracks", "cylinders", "hoses"] {
            t["inputSchema"]["properties"][format!("upsert_{k}")] = json!({ "type": "array",
                "items": { "type": "object", "description": format!("one of the machine's {k} (get_schema of \"custom_machine\", or \"part\" for parts)") } });
        }
    }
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
    /// Who chat replies and pins are signed as: "claude (mcp)" or "claude (chat)".
    pub author: String,
    worker: Option<vs_build::Worker>,
    renderer: Option<vs_render::Renderer>,
}

/// New paint is a change too: a review pass looks at wear and colour.
fn painted_since_review(project: &Path) -> bool {
    let at = |f: &str| project.join(f).metadata().and_then(|m| m.modified()).ok();
    match (at(TEXTURE_FILE), at(crate::review::FILE)) {
        (Some(paint), Some(review)) => paint > review,
        _ => false,
    }
}

impl Server {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            author: "claude (mcp)".into(),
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
        // Only a folder directly inside the projects folder, whatever the
        // name says (no `..`, links or paths elsewhere on the disk).
        let none =
            || format!("no project `{name}` in the projects folder (list_projects shows them)");
        // The machine's own name does as well as its folder's.
        let path = if path.exists() || direct.is_absolute() {
            path
        } else {
            self.root.join(vs_project::slugify(name))
        };
        let real = path.canonicalize().map_err(|_| none())?;
        let root = self.root.canonicalize().map_err(|e| e.to_string())?;
        if real.parent() != Some(root.as_path()) {
            return Err(none());
        }
        Project::open(&real).map_err(|e| format!("no project `{name}`: {e}"))
    }

    /// The project's model. New projects have none: it is built from the
    /// photos and spec, never a stock machine.
    fn machine(&self, p: &Project) -> Result<Machine, String> {
        let file = p.path.join(MACHINE_FILE);
        if file.is_file() {
            return vs_project::read_json(&file).map_err(|e| e.to_string());
        }
        Err("No model yet. Design it from scratch from the photos and spec with set_custom_machine, part by part (then edit_custom_machine).".into())
    }

    /// The part-by-part machine and its built scene.
    fn custom_scene(
        &mut self,
        p: &Project,
    ) -> Result<(vs_parts::custom::CustomMachine, vs_scene::Scene), String> {
        let Machine::Custom { params } = self.machine(p)? else {
            return Err("game packs are made from part-by-part machines (set_custom_machine); this project uses the retired excavator generator".into());
        };
        let prepared = self.build_scene(p)?;
        Ok((params, prepared.scene))
    }

    /// The saved game block, or a draft from the model (true).
    fn game_spec(
        &self,
        p: &Project,
        m: &vs_parts::custom::CustomMachine,
        scene: &vs_scene::Scene,
    ) -> (vs_pack::GameSpec, bool) {
        let saved = vs_project::read_json::<vs_pack::GameSpec>(&p.path.join(vs_pack::GAME_FILE));
        // (Saved before the model had its wheels: those are drafted now.)
        let no_wheels = |s: &vs_pack::GameSpec| {
            s.wheels.is_empty()
                && vs_pack::missing(scene, m, s)
                    .iter()
                    .any(|w| w.starts_with("wheels"))
        };
        let saved = match saved {
            Ok(s) if !no_wheels(&s) => return (s, false),
            Ok(s) => Some(s),
            Err(_) => None,
        };
        let spec: Option<MachineSpec> = vs_project::read_json(&p.path.join(SPEC_FILE)).ok();
        let value = |k: &str| {
            spec.as_ref()
                .and_then(|s| s.values.iter().find(|v| v.key == k))
                .map(|v| v.value)
        };
        let known = vs_pack::draft::Known {
            // A truck's or a trailer's tonnes in a name are its gross weight.
            operating_weight_t: value("operating_weight").or_else(|| {
                let t = tonnes_in(&p.meta.name)?;
                Some(match p.meta.machine_class {
                    MachineClass::Truck => t * 0.48,
                    MachineClass::Trailer => t * 0.3,
                    _ => t,
                })
            }),
            engine_kw: value("engine_power"),
            fuel_l: value("fuel_tank_capacity"),
            class: format!("{:?}", p.meta.machine_class).to_lowercase(),
        };
        let banned = Self::banned(p);
        let draft = vs_pack::draft::draft(scene, m, &p.meta.name, &banned, &known);
        match saved {
            Some(mut s) => {
                s.wheels = draft.wheels;
                (s, false)
            }
            None => (draft, true),
        }
    }

    /// The real machine's make and model, which must never reach the files.
    fn banned(p: &Project) -> Vec<String> {
        let words = |s: &Option<String>| -> Vec<String> {
            s.iter()
                .flat_map(|s| s.split_whitespace())
                .map(|w| w.to_lowercase())
                .filter(|w| w.len() >= 2)
                .collect()
        };
        let mut out = words(&p.meta.make);
        out.extend(words(&p.meta.model));
        // Of the variant only series codes (letters with digits): its
        // other words are ordinary ones ("canopy", "long", a year).
        out.extend(words(&p.meta.variant).into_iter().filter(|w| {
            w.chars().any(|c| c.is_ascii_digit()) && w.chars().any(|c| c.is_alphabetic())
        }));
        out
    }

    /// Export to memory, check, and (with a preview) write the files.
    #[allow(clippy::type_complexity)]
    fn pack(
        &mut self,
        p: &Project,
        preview: Option<Vec<u8>>,
        textured: bool,
    ) -> Result<(Value, Option<(std::path::PathBuf, std::path::PathBuf)>), String> {
        let (m, scene) = self.custom_scene(p)?;
        // Pictures only when asked: three bakes (clean, wear, dirt) of the
        // app's own patterns, packed into one set.
        let layers = if textured {
            if vs_build::project::texture_set(&p.path)
                .is_some_and(|t| t.textures == vs_scene::texture::TextureSource::Library)
            {
                return Err("This project allows downloaded library textures; a game pack may only hold the app's own. set_texture with textures \"own\", then export again.".into());
            }
            let (maps, key_of) =
                vs_build::project::bake_layers(&p.path, &scene, &self.library(), &|_, _| {});
            Some(vs_pack::textures::TextureInput {
                maps: maps
                    .into_iter()
                    .map(|(k, l)| {
                        (
                            k,
                            vs_pack::textures::Layered {
                                size: l.size,
                                base: l.base,
                                wear: l.wear,
                                dirt: l.dirt,
                                normal: l.normal,
                                orm: l.orm,
                            },
                        )
                    })
                    .collect(),
                key_of,
            })
        } else {
            None
        };
        let (spec, draft) = self.game_spec(p, &m, &scene);
        let cylinders: Vec<Value> = vs_pack::cyl::report_with(&scene, &m, &spec.cylinders)
            .into_iter()
            .map(|(line, bad)| json!({ "cylinder": line, "problems": bad }))
            .collect();
        let writing = preview.is_some();
        let out = match vs_pack::export::export_with(
            &scene,
            &m,
            &spec,
            preview.unwrap_or_else(|| vs_pack::export::grey_png(512)),
            layers.as_ref(),
        ) {
            Ok(o) => o,
            Err(missing) => {
                return Ok((
                    json!({ "pass": false, "missing": missing.0, "game_block": if draft { "not saved yet: get_game_spec shows a draft" } else { "saved" }, "cylinders": cylinders }),
                    None,
                ))
            }
        };
        let check = vs_pack::check::check_zip(&out.zip);
        let mut files = vs_pack::export::files(&out.zip);
        files.extend(out.side.iter().cloned());
        let leaks = vs_pack::export::scan(&files, &Self::banned(p));
        let mut errors = check.errors.clone();
        errors.extend(
            leaks
                .iter()
                .map(|l| format!("must not be in the files: {l}")),
        );
        if draft {
            errors.push(
                "the game block is a draft: review it and save it with set_game_spec first".into(),
            );
        }
        let pass = errors.is_empty();
        let warnings = [check.warnings.clone(), vs_pack::numbers::unknown(&spec)].concat();
        let mut report = json!({
            "pass": pass,
            "errors": errors,
            "warnings": warnings,
            "notes": check.notes,
            "summary": check.summary,
            "cylinders": cylinders,
            "export": out.report,
        });
        // What this export holds: the version, when, how many triangles,
        // and whether a later change was refused (and so isn't in it).
        let latest = vs_project::versions::latest(&p.path);
        report["version"] = json!(latest.as_ref().map(|v| v.n));
        report["version_saved"] = json!(latest.as_ref().map(|v| v.time.to_rfc3339()));
        report["exported_at"] = json!(chrono::Utc::now().to_rfc3339());
        report["review"] =
            crate::review::Reviews::load(&p.path).summary(latest.as_ref().map(|v| v.n as u64));
        report["triangles"] = report["export"]["triangles"].clone();
        if let Some(r) = vs_project::versions::last_refused(&p.path) {
            report["warning"] = json!(format!(
                "The last change (at {}) was refused, so this is the version before it. Fix and save it to include it. Why: {}",
                r.time.format("%Y-%m-%d %H:%M UTC"),
                r.message.lines().take(4).collect::<Vec<_>>().join(" ")
            ));
        }
        if !writing || !pass {
            return Ok((report, None));
        }
        let dir = p.path.join("exports");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let zip = dir.join(format!("{}_pack.zip", spec.id));
        std::fs::write(&zip, &out.zip).map_err(|e| e.to_string())?;
        let side = dir.join(format!("{}_source", spec.id));
        std::fs::create_dir_all(&side).map_err(|e| e.to_string())?;
        for (name, bytes) in &out.side {
            std::fs::write(side.join(name), bytes).map_err(|e| e.to_string())?;
        }
        report["files"] = json!({ "zip_bytes": out.zip.len() });
        std::fs::write(
            side.join("report.json"),
            serde_json::to_vec_pretty(&report).unwrap(),
        )
        .map_err(|e| e.to_string())?;
        Ok((report, Some((zip, side))))
    }

    fn build(&mut self, m: &Machine) -> Result<(String, String), String> {
        let w = self.worker.get_or_insert_with(vs_build::Worker::default);
        let b = w.build(m)?;
        Ok((b.scene_json, b.kernel))
    }

    /// Build and apply the project's texture step, if it has run.
    /// Build, apply the texture step and unwrap; with the bake index when
    /// the project's baked maps match.
    fn build_scene(&mut self, p: &Project) -> Result<vs_build::project::Prepared, String> {
        let m = self.machine(p)?;
        let w = self.worker.get_or_insert_with(vs_build::Worker::default);
        vs_build::project::prepare(w, &p.path, &m)
    }

    fn library(&self) -> vs_texture::library::Library {
        vs_texture::library::Library::new(vs_texture::library::default_cache_dir())
    }

    /// Validate by building, then save; the app picks the change up live.
    /// Validate by building and checking the hard build rules, then save;
    /// the app picks the change up live. A model that breaks a rule (parts
    /// clipping, pieces not attached) is refused with what to fix.
    fn save_machine(&mut self, p: &mut Project, m: &Machine) -> Result<String, String> {
        let (scene, kernel) = self.build(m)?;
        let scene: vs_scene::Scene = serde_json::from_str(&scene).map_err(|e| e.to_string())?;
        let v = vs_scene::rules::check(&scene, &Default::default());
        if !v.is_empty() {
            vs_project::versions::refused(&p.path, &vs_scene::rules::report(&v));
            return Err(format!(
                "Not saved: the model breaks the hard build rules.\n{}\nFix every one, then save again: move or resize parts so nothing passes through anything else, attach every piece the way the real part is fastened (bracket, bolt, weld, hinge pin reaching the frame), and declare only real-life overlaps as contacts (a pin through a lug, a rod in its barrel, meshing links).",
                vs_scene::rules::report(&v)
            ));
        }
        vs_project::write_json(&p.path.join(MACHINE_FILE), m).map_err(|e| e.to_string())?;
        p.touch().map_err(|e| e.to_string())?;
        let version = vs_project::versions::save(
            &p.path,
            &serde_json::to_value(m).map_err(|e| e.to_string())?,
            &format!(
                "{} parts, {} triangles",
                scene.nodes.len(),
                scene.triangle_count()
            ),
            scene.nodes.len(),
            scene.triangle_count(),
        )
        .map_err(|e| e.to_string())?;
        let limits: Vec<String> = scene
            .joints()
            .iter()
            .map(|j| match j.kind {
                vs_scene::JointKind::Angle => format!(
                    "{} {:.0}..{:.0} deg",
                    j.name,
                    j.min.to_degrees(),
                    j.max.to_degrees()
                ),
                vs_scene::JointKind::Distance => {
                    format!("{} travel {:.0}..{:.0} m", j.name, j.min, j.max)
                }
            })
            .collect();
        let combo = combination_note(&scene);
        // Ranges that came out narrower than asked: say what is in the way.
        let mut stopped: Vec<String> = Vec::new();
        if let Machine::Custom { params } = m {
            for part in &params.parts {
                let (Some(h), Some(n)) = (
                    &part.hinge,
                    scene.nodes.iter().position(|n| n.name == part.name),
                ) else {
                    continue;
                };
                let vs_scene::Joint::Revolute { min, max, .. } = scene.nodes[n].joint else {
                    continue;
                };
                for (asked, got) in [(h.min_deg, min), (h.max_deg, max)] {
                    let asked = asked.to_radians();
                    if (asked - got).abs() > 1f32.to_radians() {
                        if let Some(why) =
                            vs_scene::rules::what_stops(&scene, n, asked, &Default::default())
                        {
                            stopped.push(format!(
                                "{} stops at {:.0} deg, not {:.0}: {why}",
                                part.name,
                                got.to_degrees(),
                                asked.to_degrees()
                            ));
                        }
                    }
                }
            }
        }
        let combo = if stopped.is_empty() {
            combo
        } else {
            format!(
                "\nNarrower than you asked (reshape or move these if the real machine goes further):\n- {}{combo}",
                stopped.join("\n- ")
            )
        };
        // Edges with no rounding: a warning, not a refusal.
        let sharp = match m {
            Machine::Custom { params } => vs_parts::custom::sharp_edges(params),
            _ => Vec::new(),
        };
        let sharp_note = if sharp.is_empty() {
            String::new()
        } else {
            format!(
                "\nWARNING, {} shape(s) with no rounding (real edges catch the light; give the part or shape a fillet, about 0.003-0.02 m, or extrude/plate an edge_radius):\n- {}{}",
                sharp.len(),
                sharp.iter().take(25).cloned().collect::<Vec<_>>().join("\n- "),
                if sharp.len() > 25 { format!("\n- ...and {} more", sharp.len() - 25) } else { String::new() }
            )
        };
        let total = scene.triangle_count();
        let sharp_note = if total <= 270_000 {
            sharp_note
        } else {
            let mut by: Vec<(usize, &str)> = scene
                .nodes
                .iter()
                .map(|n| {
                    let t = n.surfaces.iter().map(|s| s.mesh.indices.len() / 3).sum();
                    (t, n.name.as_str())
                })
                .collect();
            by.sort_unstable_by(|a, b| b.cmp(a));
            format!(
                "\nWARNING, {total} triangles: {} (a pack takes at most 300,000; aim at 250,000). Heaviest parts: {}. piece_anchors tells what each piece costs before you use it.{sharp_note}",
                if total > 300_000 { "TOO MANY" } else { "close to the limit" },
                by.iter()
                    .take(6)
                    .map(|(t, n)| format!("{n} {t}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        };
        Ok(format!(
            "Saved as version {version}. Passes the build rules (no clipping, everything attached). Built on {kernel}: {} parts, {} triangles, {} moving joints. Joint ranges (stopped before parts meet): {}.{combo}{sharp_note}",
            scene.nodes.len(),
            scene.triangle_count(),
            scene.joints().len(),
            limits.join(", ")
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
            // (The MCP server answers this itself; see `jobs`.)
            "get_job" => Err("nothing is running".into()),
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
                let photos: Vec<String> = vs_project::photos::list(&p.path)
                    .into_iter()
                    .map(|x| x.name)
                    .collect();
                Ok(text(pretty(&json!({
                    "path": p.path, "meta": p.meta, "photos": photos,
                    "has_spec": p.path.join(SPEC_FILE).is_file() && vs_project::read_json::<MachineSpec>(&p.path.join(SPEC_FILE)).is_ok(),
                    "has_machine": p.path.join(MACHINE_FILE).is_file(),
                    "textured": p.path.join(TEXTURE_FILE).is_file(),
                    "chat_waiting": vs_project::chat::load(&p.path).unanswered().len(),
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
                // A picture file and nothing else: no other file on the
                // disk is read into a project.
                let is_picture = src.extension().and_then(|e| e.to_str()).is_some_and(|e| {
                    matches!(
                        e.to_lowercase().as_str(),
                        "jpg" | "jpeg" | "png" | "webp" | "bmp" | "gif"
                    )
                });
                let meta = std::fs::metadata(&src)
                    .map_err(|e| format!("couldn't read {}: {e}", src.display()))?;
                if !is_picture || !meta.is_file() {
                    return Err("path: a picture file (jpg, png, webp, bmp or gif)".into());
                }
                if meta.len() > vs_project::photos::MAX_BYTES as u64 {
                    return Err("that picture is too large".into());
                }
                let bytes = std::fs::read(&src)
                    .map_err(|e| format!("couldn't read {}: {e}", src.display()))?;
                image::load_from_memory(&bytes)
                    .map_err(|_| "path: that file is not a readable picture".to_string())?;
                let stem = src
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "photo".into());
                let name = vs_project::photos::add(
                    &p.path,
                    &stem,
                    &bytes,
                    source("user", None, None, args),
                )
                .map_err(|e| e.to_string())?;
                Ok(text(format!("Added {name}.")))
            }
            "add_photo_url" => {
                let p = self.project(args)?;
                let url = s(args, "url")?;
                let bytes = fetch_image(url)?;
                vs_research::images::check_image(&bytes)?;
                let name = vs_project::photos::add(
                    &p.path,
                    "ref",
                    &bytes,
                    source("claude", Some(url), args["page_url"].as_str(), args),
                )
                .map_err(|e| e.to_string())?;
                Ok(text(format!("Added {name}.")))
            }
            "list_photos" => {
                let p = self.project(args)?;
                let list = vs_project::photos::list(&p.path);
                if list.is_empty() {
                    return Ok(text("No photos yet. The user can paste or browse photos in the app's Photos tab; you can add some with add_photo_url."));
                }
                Ok(text(pretty(&list)))
            }
            "get_photo" => {
                let p = self.project(args)?;
                let name = s(args, "name")?;
                let bytes = vs_project::photos::read(&p.path, name).map_err(|e| e.to_string())?;
                let (data, mime) = downscale(&bytes, 1568)?;
                let info = vs_project::photos::list(&p.path)
                    .into_iter()
                    .find(|x| x.name == name)
                    .map(|x| pretty(&x.source))
                    .unwrap_or_default();
                Ok(vec![
                    json!({ "type": "image", "data": data, "mimeType": mime }),
                    json!({ "type": "text", "text": format!("{name}\n{info}") }),
                ])
            }
            "get_texture" => {
                let p = self.project(args)?;
                let m = self.machine(&p)?;
                let (json, _) = self.build(&m)?;
                let scene: vs_scene::Scene =
                    serde_json::from_str(&json).map_err(|e| e.to_string())?;
                let slots: Vec<Value> = scene.materials.iter().map(|m| json!({
                    "name": m.name,
                    "color": m.base_color.map(vs_scene::texture::linear_to_srgb).map(|c| (c * 1000.0).round() / 1000.0),
                    "roughness": (m.roughness * 100.0).round() / 100.0, "metallic": (m.metallic * 100.0).round() / 100.0, "finish": m.finish, "wear": (m.wear * 100.0).round() / 100.0,
                })).collect();
                let current: Option<TextureSet> =
                    vs_project::read_json(&p.path.join(TEXTURE_FILE)).ok();
                let defaults: Vec<Value> = scene.materials.iter().map(|m| json!({
                    "material": m.name, "default_library_texture": vs_texture::library::default_for(m.finish),
                })).collect();
                let library = current
                    .as_ref()
                    .is_some_and(|c| c.textures != Default::default());
                Ok(text(pretty(&json!({
                    "library_defaults": if library { json!(defaults) } else { Value::Null },
                    "baked": vs_texture::bake::load_index(&vs_build::project::textures_dir(&p.path)).map(|i| json!({ "seconds": i.seconds, "sources": i.sources })),
                    "textured": current.is_some(),
                    "texture": current,
                    "model_materials": slots,
                    "condition_from_model": scene.condition,
                }))))
            }
            "set_texture" => {
                if args.get("texture").is_some() {
                    return Err("set_texture takes condition, textures and materials directly, not inside `texture`.".into());
                }
                let mut p = self.project(args)?;
                let m = self.machine(&p)?;
                let (json, _) = self.build(&m)?;
                let scene: vs_scene::Scene =
                    serde_json::from_str(&json).map_err(|e| e.to_string())?;
                let file = p.path.join(TEXTURE_FILE);
                let mut t: TextureSet = if args["replace"].as_bool() == Some(true) {
                    TextureSet::default()
                } else {
                    vs_project::read_json(&file).unwrap_or_default()
                };
                if let Some(c) = args["condition"].as_f64() {
                    t.condition = Some(c as f32);
                }
                if let Some(n) = args["notes"].as_str() {
                    t.notes = n.to_owned();
                }
                if let Some(src) = args.get("textures").filter(|v| !v.is_null()) {
                    t.textures = serde_json::from_value(src.clone())
                        .map_err(|_| "textures: \"own\" or \"library\"".to_string())?;
                }
                let incoming: Vec<MaterialTexture> =
                    serde_json::from_value(args.get("materials").cloned().unwrap_or(json!([])))
                        .map_err(|e| format!("materials: {e}"))?;
                for m in incoming {
                    match t.materials.iter_mut().find(|x| x.name == m.name) {
                        Some(x) => *x = m,
                        None => t.materials.push(m),
                    }
                }
                t.validate(&scene)?;
                vs_project::write_json(&file, &t).map_err(|e| e.to_string())?;
                p.touch().map_err(|e| e.to_string())?;
                Ok(text(format!(
                    "Texture saved ({} materials). The app shows it now; render_view to check against the photos.",
                    t.materials.len()
                )))
            }
            "get_chat" => {
                let p = self.project(args)?;
                let chat = vs_project::chat::load(&p.path);
                let n = args["limit"].as_u64().unwrap_or(20) as usize;
                let start = chat.messages.len().saturating_sub(n);
                let pins = vs_project::pins::load(&p.path).pins;
                let mut referenced: Vec<u32> = chat.messages[start..]
                    .iter()
                    .flat_map(|m| m.pins.clone())
                    .collect();
                referenced.sort();
                referenced.dedup();
                let pin_info: Vec<&vs_project::pins::Pin> = pins
                    .iter()
                    .filter(|x| referenced.contains(&x.number))
                    .collect();
                let mut out = text(pretty(&json!({
                    "messages": &chat.messages[start..],
                    "waiting_for_reply": chat.unanswered().len(),
                    "referenced_pins": pin_info,
                })));
                // The newest pasted screenshots, as images (each follows a
                // line naming it, so it can be matched to its message).
                let shots: Vec<&String> = chat.messages[start..]
                    .iter()
                    .flat_map(|m| m.images.iter())
                    .rev()
                    .take(4)
                    .collect();
                for name in shots.into_iter().rev() {
                    if let Ok((bytes, mime)) = vs_project::chat::read_image(&p.path, name) {
                        out.push(json!({ "type": "text", "text": format!("Screenshot {name}:") }));
                        out.push(json!({ "type": "image", "mimeType": mime,
                            "data": base64::engine::general_purpose::STANDARD.encode(&bytes) }));
                    }
                }
                Ok(out)
            }
            "post_chat" => {
                let p = self.project(args)?;
                let pins: Vec<u32> =
                    serde_json::from_value(args["pins"].clone()).unwrap_or_default();
                vs_project::chat::post(
                    &p.path,
                    vs_project::chat::Role::Assistant,
                    s(args, "text")?,
                    pins,
                    &self.author,
                )
                .map_err(|e| e.to_string())?;
                Ok(text("Posted in the app's chat."))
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
                    reference_images: serde_json::from_value(args["reference_images"].clone())
                        .unwrap_or_default(),
                };
                vs_project::write_json(&p.path.join(SPEC_FILE), &spec)
                    .map_err(|e| e.to_string())?;
                Ok(text(format!(
                    "Saved {} values and {} extras.",
                    spec.values.len(),
                    spec.extras.len()
                )))
            }
            "get_machine" => {
                let p = self.project(args)?;
                Ok(text(pretty(&self.machine(&p)?)))
            }
            "set_machine_params" => {
                let mut p = self.project(args)?;
                let Machine::Excavator { params } = self.machine(&p)? else {
                    return Err(
                        "this model was designed part by part: change it with edit_custom_machine"
                            .into(),
                    );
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
            "set_custom_machine" => {
                let mut p = self.project(args)?;
                // Sent as {machine: {machine: {..}}} or with the whole call
                // inside: take the machine out.
                let mut raw = &args["machine"];
                while raw["parts"].is_null() && raw["machine"].is_object() {
                    raw = &raw["machine"];
                }
                let m: CustomMachine = parse_at(raw, "machine")?;
                if m.parts.is_empty() {
                    let keys: Vec<&String> = raw
                        .as_object()
                        .map(|o| o.keys().collect())
                        .unwrap_or_default();
                    return Err(format!(
                        "machine.parts is missing or empty, so nothing was saved. machine must be {{materials: [...], parts: [...], tracks?, cylinders?, hoses?}}; it has {keys:?}"
                    ));
                }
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
            "edit_custom_machine" => {
                let mut p = self.project(args)?;
                let Machine::Custom { params: mut m } = self.machine(&p)? else {
                    return Err("this project has no part-by-part model yet: start it with set_custom_machine".into());
                };
                fn upsert<T: serde::de::DeserializeOwned>(
                    list: &mut Vec<T>,
                    items: &Value,
                    what: &str,
                    name: impl Fn(&T) -> &str,
                ) -> Result<(), String> {
                    let Some(arr) = items.as_array() else {
                        return Ok(());
                    };
                    for (i, v) in arr.iter().enumerate() {
                        let item: T = parse_at(v, &format!("{what}[{i}]"))?;
                        match list.iter().position(|x| name(x) == name(&item)) {
                            Some(i) => list[i] = item,
                            None => list.push(item),
                        }
                    }
                    Ok(())
                }
                upsert(
                    &mut m.materials,
                    &args["upsert_materials"],
                    "material",
                    |x| &x.name,
                )?;
                upsert(&mut m.parts, &args["upsert_parts"], "part", |x| &x.name)?;
                upsert(&mut m.tracks, &args["upsert_tracks"], "track", |x| &x.name)?;
                upsert(
                    &mut m.cylinders,
                    &args["upsert_cylinders"],
                    "cylinder",
                    |x| &x.name,
                )?;
                upsert(&mut m.hoses, &args["upsert_hoses"], "hose", |x| &x.name)?;
                if let Some(names) = args["remove"].as_array() {
                    for n in names.iter().filter_map(|v| v.as_str()) {
                        let before =
                            m.parts.len() + m.tracks.len() + m.cylinders.len() + m.hoses.len();
                        m.parts.retain(|x| x.name != n);
                        m.tracks.retain(|x| x.name != n);
                        m.cylinders.retain(|x| x.name != n);
                        m.hoses.retain(|x| x.name != n);
                        if m.parts.len() + m.tracks.len() + m.cylinders.len() + m.hoses.len()
                            == before
                        {
                            return Err(format!("nothing named `{n}` to remove"));
                        }
                    }
                }
                if let Some(c) = args["condition"].as_f64() {
                    m.condition = c as f32;
                }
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
            "get_game_spec" => {
                let p = self.project(args)?;
                let (m, scene) = self.custom_scene(&p)?;
                let (spec, draft) = self.game_spec(&p, &m, &scene);
                let missing = vs_pack::missing(&scene, &m, &spec);
                let cyl: Vec<String> = vs_pack::cyl::report_with(&scene, &m, &spec.cylinders)
                    .into_iter()
                    .map(|(line, bad)| {
                        if bad.is_empty() {
                            line
                        } else {
                            format!("{line} -- {}", bad.join("; "))
                        }
                    })
                    .collect();
                Ok(text(pretty(&json!({
                    "game": spec,
                    "draft": draft,
                    "missing": missing,
                    "cylinders": cyl,
                    "note": if draft { "A draft from the model: nothing is saved until set_game_spec." } else { "" },
                }))))
            }
            "set_game_spec" => {
                let p = self.project(args)?;
                let (m, scene) = self.custom_scene(&p)?;
                let (current, _) = self.game_spec(&p, &m, &scene);
                let mut v = serde_json::to_value(&current).map_err(|e| e.to_string())?;
                let new = args["game"].as_object().ok_or("`game` must be an object")?;
                if args["replace"].as_bool().unwrap_or(false) {
                    v = Value::Object(new.clone());
                } else {
                    for (k, x) in new {
                        v[k] = x.clone();
                    }
                }
                let spec: vs_pack::GameSpec = parse_at(&v, "game")?;
                Self::check_branding(&p, [spec.id.clone(), spec.name.clone()].into_iter())?;
                vs_project::write_json(&p.path.join(vs_pack::GAME_FILE), &spec)
                    .map_err(|e| e.to_string())?;
                let missing = vs_pack::missing(&scene, &m, &spec);
                if !missing.is_empty() {
                    let mut s = format!("Saved. Still missing: {}", missing.join("; "));
                    for u in vs_pack::numbers::unknown(&spec) {
                        s.push_str(&format!("\n- {u}"));
                    }
                    return Ok(text(s));
                }
                // The whole check, so that "saved" never reads as "good".
                let (report, _) = self.pack(&p, None, false)?;
                let list = |k: &str| -> Vec<String> {
                    report[k]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|x| format!("- {}", x.as_str().map_or(x.to_string(), str::to_owned)))
                        .collect()
                };
                let (errors, warnings) = (list("errors"), list("warnings"));
                Ok(text(match (errors.is_empty(), warnings.is_empty()) {
                    (true, true) => "Saved. Nothing missing, and the pack check passes: export_pack when the model is finished.".to_string(),
                    (true, false) => format!("Saved. Nothing missing; the pack check passes with warnings to clear:\n{}", warnings.join("\n")),
                    _ => format!("Saved, but the pack check fails:\n{}", [errors, warnings].concat().join("\n")),
                }))
            }
            "check_game_pack" => {
                let p = self.project(args)?;
                let (report, _) = self.pack(&p, None, false)?;
                Ok(text(pretty(&report)))
            }
            "export_pack" => {
                let p = self.project(args)?;
                let (rgba, _) = self.render_rgba(
                    &p,
                    512,
                    512,
                    None,
                    &json!({ "yaw_deg": 35.0, "pitch_deg": 16.0 }),
                )?;
                let mut png = Vec::new();
                image::write_buffer_with_format(
                    &mut std::io::Cursor::new(&mut png),
                    &rgba,
                    512,
                    512,
                    image::ExtendedColorType::Rgba8,
                    image::ImageFormat::Png,
                )
                .map_err(|e| e.to_string())?;
                let textured = args["textured"].as_bool() == Some(true);
                let (report, written) = self.pack(&p, Some(png), textured)?;
                match written {
                    Some((zip, dir)) => Ok(text(pretty(&json!({
                        "pack": zip.display().to_string(),
                        "side_folder": dir.display().to_string(),
                        "report": report,
                        "next": "Put the .zip in Documents\\Dirt Digger\\Mods, press RELOAD in MODS & MAPS > Installed and switch it on.",
                    })))),
                    None => Err(format!(
                        "Not exported: fix these first.\n{}",
                        pretty(&report)
                    )),
                }
            }
            "render_view" => self.render(args),
            "picture_set" => self.picture_set(args),
            "piece_anchors" => {
                let d: vs_parts::generators::PartDetail = parse_at(&args["piece"], "piece")?;
                let meshes = vs_parts::generators::expand(&d.kind)?;
                let tris: usize = meshes.iter().map(|(_, m)| m.indices.len() / 3).sum();
                let Some(anchors) = vs_parts::pieces::anchors(&d) else {
                    return Ok(text(format!(
                        "`{}` costs {tris} triangles. It is a small detail with no anchors: it sits where its position puts it.",
                        d.kind.name()
                    )));
                };
                let r = |v: f64| (v * 10000.0).round() / 10000.0;
                let list: serde_json::Map<String, Value> = anchors
                    .into_iter()
                    .map(|(n, p)| (n.to_string(), json!([r(p[0]), r(p[1]), r(p[2])])))
                    .collect();
                Ok(text(
                    serde_json::to_string(&json!({ "kind": d.kind.name(), "triangles": tris, "anchors_in_the_part": list }))
                        .unwrap_or_default(),
                ))
            }
            "get_class_guide" => Ok(text(vs_knowledge::guide::class_guide(s(args, "class")?))),
            "review_machine" => {
                let p = self.project(args)?;
                let version = vs_project::versions::latest(&p.path).map(|v| v.n as u64);
                let mut r = crate::review::Reviews::load(&p.path);
                if args.get("faults").is_none_or(|f| f.is_null()) {
                    let mut out = self.pictures(args, true)?;
                    out.push(
                        json!({ "type": "text", "text": crate::review::questions(&r, version.filter(|_| !painted_since_review(&p.path)), p.meta.machine_class) }),
                    );
                    return Ok(out);
                }
                let faults: Vec<crate::review::Fault> = parse_at(&args["faults"], "faults")?;
                if faults.len() > 10 {
                    return Err("At most ten faults a pass: the ten worst.".into());
                }
                if faults.iter().all(|f| f.cannot_fix) && r.passes.is_empty() {
                    return Err("A first pass with nothing to fix isn't believed: look again at each area in the list, beside the real machine, and name the worst differences.".into());
                }
                // Nothing is beyond fixing before it has been tried (faults
                // carried over from an earlier pass said so there).
                let untried: Vec<String> = faults
                    .iter()
                    .filter(|f| {
                        f.cannot_fix
                            && f.tried.as_deref().is_none_or(|t| t.trim().len() < 20)
                            && !r.passes.iter().any(|p| {
                                p.faults
                                    .iter()
                                    .any(|g| g.cannot_fix && g.part == f.part && g.fault == f.fault)
                            })
                    })
                    .map(|f| format!("[{}] {}: {}", f.area, f.part, f.fault))
                    .collect();
                if !untried.is_empty() {
                    return Err(format!(
                        "Marked cannot_fix without saying what was tried. Most things no ready-made piece covers can be drawn with custom shapes (extrude, loft, sweep, lathe, plate). Try it in the model; if it still can't be done, say in `tried` what you did and how it failed. If you haven't tried, leave cannot_fix out.\n- {}",
                        untried.join("\n- ")
                    ));
                }
                // Every fault of the last pass is either named again or
                // accounted for.
                let fixed: Vec<String> = args["fixed"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter(|f| f["how"].as_str().is_some_and(|h| h.trim().len() >= 8))
                            .filter_map(|f| f["part"].as_str().map(|s| s.trim().to_lowercase()))
                            .collect()
                    })
                    .unwrap_or_default();
                let unaccounted: Vec<String> = r
                    .dropped(&faults)
                    .into_iter()
                    .filter(|f| !fixed.contains(&f.part.trim().to_lowercase()))
                    .map(|f| format!("[{}] {}: {}", f.area, f.part, f.fault))
                    .collect();
                if !unaccounted.is_empty() {
                    return Err(format!(
                        "The last pass named these and this list leaves them out. Look at each in the new pictures: if it is fixed, add {{part, how}} to `fixed`; if not, list it again; if the tools can't fix it, list it with \"cannot_fix\": true and the reason.\n- {}",
                        unaccounted.join("\n- ")
                    ));
                }
                if r.passes
                    .last()
                    .is_some_and(|l| l.version == version && l.faults.iter().any(|f| !f.cannot_fix))
                    && !painted_since_review(&p.path)
                {
                    return Err(format!(
                        "The model hasn't changed since pass {} (still version {}). Fix that pass's faults first, then look at fresh pictures (review_machine without `faults`).",
                        r.passes.len(),
                        version.map(|v| v.to_string()).unwrap_or("?".into())
                    ));
                }
                let back = r.record(version, faults);
                r.save(&p.path)?;
                let open = r.open();
                let mut s = format!(
                    "Pass {} recorded with {} fault(s).",
                    r.passes.len(),
                    open.len()
                );
                if !back.is_empty() {
                    s.push_str(&format!(
                        "\nCAME BACK (named before, gone in a later pass, here again; fix the cause this time): {}",
                        back.iter().map(|f| format!("[{}] {}", f.area, f.part)).collect::<Vec<_>>().join(", ")
                    ));
                }
                if r.done(version) {
                    s.push_str("\nThe review is complete. next_step says what remains.");
                } else if open.iter().all(|f| f.cannot_fix) {
                    s.push_str(&format!("\nNothing open, but a machine needs {} passes: look once more (review_machine without `faults`).", crate::review::MIN_PASSES));
                } else {
                    s.push_str("\nFix them (edit_custom_machine; worst first), then call review_machine again without `faults` for fresh pictures.");
                }
                Ok(text(s))
            }
            "get_schema" => {
                let of = s(args, "of")?;
                let (schema, example) = schema_of(of)?;
                if let Some(doc) = schema.as_str() {
                    return Ok(text(doc));
                }
                let notes = match of {
                    "custom_machine" => CUSTOM_MACHINE_DOC,
                    "game_spec" => GAME_SPEC_DOC,
                    _ => "",
                };
                // The largest schemas run to tens of kilobytes: the notes
                // and the example are enough to write from.
                let big = matches!(of, "custom_machine" | "part" | "detail");
                let full = args.get("full").and_then(Value::as_bool).unwrap_or(false);
                let example = serde_json::to_string(&example).unwrap_or_default();
                Ok(text(if big && !full {
                    format!(
                        "{notes}\n\nEXAMPLE\n{example}\n\nMore: get_schema of `shape` (every shape type), `hinge`, `pieces` and `details` (ready-made parts in words). The complete JSON schema of `{of}` is long (tens of kB); ask for it with \"full\": true only if a save is refused for its format."
                    )
                } else {
                    format!(
                        "{notes}\n\nEXAMPLE\n{example}\n\nSCHEMA\n{}",
                        serde_json::to_string(&schema).unwrap_or_default()
                    )
                }))
            }
            "next_step" => {
                let p = self.project(args)?;
                Ok(text(self.next_step(&p)))
            }
            "list_versions" => {
                let p = self.project(args)?;
                let list = vs_project::versions::list(&p.path);
                let mut out = json!({ "versions": list });
                if let Some(r) = vs_project::versions::last_refused(&p.path) {
                    out["last_change_refused"] = json!({ "time": r.time, "why": r.message });
                }
                Ok(text(pretty(&out)))
            }
            "restore_version" => {
                let mut p = self.project(args)?;
                let n = args["version"]
                    .as_u64()
                    .ok_or("version: a number from list_versions")? as u32;
                let v = vs_project::versions::get(&p.path, n)
                    .ok_or_else(|| format!("no version {n}; list_versions shows them"))?;
                let m: Machine = parse_at(&v.machine, &format!("version {n}"))?;
                let msg = self.save_machine(&mut p, &m)?;
                Ok(text(format!(
                    "Version {n} ({}) restored. {msg}",
                    v.time.format("%Y-%m-%d %H:%M")
                )))
            }
            "delete_project" => {
                let p = self.project(args)?;
                let name = p.meta.name.clone();
                match args["confirm"].as_str() {
                    Some(c) if c == name => {
                        // Never destroyed from here: moved aside, so a
                        // wrong call can be undone by moving it back.
                        let bin = self.root.join(DELETED_DIR);
                        std::fs::create_dir_all(&bin).map_err(|e| e.to_string())?;
                        let folder = p
                            .path
                            .file_name()
                            .map(|f| f.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        let to = bin.join(format!(
                            "{folder}-{}",
                            chrono::Utc::now().format("%Y%m%d-%H%M%S")
                        ));
                        std::fs::rename(&p.path, &to).map_err(|e| e.to_string())?;
                        Ok(text(format!(
                            "Project `{name}` removed from the list. Its folder was moved to {} and can be moved back; tell the user to delete that folder themselves to free the space.",
                            to.display()
                        )))
                    }
                    _ => {
                        let versions = vs_project::versions::list(&p.path).len();
                        Ok(text(format!(
                            "Not removed yet. This would take `{name}` at {} out of the projects (the model, {versions} saved version(s), photos, research, textures and exports), moving its folder to `_deleted`. Ask the user; only if they say yes, call delete_project again with confirm: \"{name}\".",
                            p.path.display()
                        )))
                    }
                }
            }
            "compare_photo" => self.compare_photo(args),
            "check_rules" => {
                let p = self.project(args)?;
                let prepared = self.build_scene(&p)?;
                let v = vs_scene::rules::check(&prepared.scene, &Default::default());
                let mut out = vs_scene::rules::report(&v);
                out.push_str(&combination_note(&prepared.scene));
                // Hydraulic cylinders: real numbers and their checks.
                if let Ok(Machine::Custom { params }) = self.machine(&p) {
                    let game = vs_project::read_json::<vs_pack::GameSpec>(
                        &p.path.join(vs_pack::GAME_FILE),
                    )
                    .map(|g| g.cylinders)
                    .unwrap_or_default();
                    let cyl = vs_pack::cyl::report_with(&prepared.scene, &params, &game);
                    if !cyl.is_empty() {
                        out.push_str("\n\nCylinders:");
                        for (line, bad) in cyl {
                            out.push_str(&format!("\n- {line}"));
                            for b in bad {
                                out.push_str(&format!("\n  PROBLEM: {b}"));
                            }
                        }
                    }
                }
                Ok(text(out))
            }
            "search_textures" => {
                let p = self.project(args)?;
                let own = vs_build::project::texture_set(&p.path)
                    .is_none_or(|t| t.textures == vs_scene::texture::TextureSource::Own);
                if own {
                    return Err("This project uses its own textures only (textures: \"own\", the default): every finish gets the app's own procedural pattern and nothing is downloaded. Set textures: \"library\" with set_texture to allow library textures (not for game packs).".into());
                }
                let lib = self.library();
                let hits = lib.search(
                    s(args, "query")?,
                    args["source"].as_str(),
                    args["limit"].as_u64().unwrap_or(12) as usize,
                )?;
                if hits.is_empty() {
                    return Ok(text("No textures found; try a simpler word (leather, rubber, rust, painted metal, fabric, diamond plate)."));
                }
                Ok(text(pretty(&hits)))
            }
            "bake_textures" => {
                let p = self.project(args)?;
                self.machine(&p)?;
                let lib = self.library();
                let w = self.worker.get_or_insert_with(vs_build::Worker::default);
                let index = vs_build::project::bake(w, &p.path, &lib, &|_, _| {})?;
                Ok(text(format!(
                    "Baked {} texture sets in {:.0}s. {} The app shows them now; render_view to check.",
                    index.entries.iter().map(|e| &e.key).collect::<std::collections::BTreeSet<_>>().len(),
                    index.seconds,
                    if index.sources.is_empty() {
                        "Own textures only: every pattern is the app's own, nothing downloaded.".to_string()
                    } else {
                        format!(
                            "Downloaded library textures used (not allowed in game packs): {}.",
                            index.sources.iter().map(|(m, s)| format!("{m}={s}")).collect::<Vec<_>>().join(", ")
                        )
                    }
                )))
            }
            "export_model" => {
                let p = self.project(args)?;
                let w = self.worker.get_or_insert_with(vs_build::Worker::default);
                let path =
                    vs_build::project::export_glb(w, &p.path, &vs_project::slugify(&p.meta.name))?;
                Ok(text(format!(
                    "Exported {} (glTF binary: Unreal imports it with File > Import).",
                    path.display()
                )))
            }
            "list_pins" => {
                let p = self.project(args)?;
                let pins = vs_project::pins::load(&p.path).pins;
                if pins.is_empty() {
                    return Ok(text("No pins yet."));
                }
                Ok(text(pretty(&pins)))
            }
            "get_pin" => {
                let p = self.project(args)?;
                let id = s(args, "pin")?;
                let pin = vs_project::pins::load(&p.path)
                    .pins
                    .into_iter()
                    .find(|x| x.id == id || x.number.to_string() == id)
                    .ok_or_else(|| format!("no pin {id} (see list_pins)"))?;
                let mut out = text(pretty(&pin));
                // Start from the angle the pin was dropped from (it could see
                // the spot), else face the surface; then make sure nothing blocks it.
                let (yaw0, pitch0) = match &pin.view {
                    Some(v) => (v.yaw, v.pitch),
                    None => {
                        let n = glam::Vec3::from(pin.normal).normalize_or(glam::Vec3::Z);
                        (n.y.atan2(n.x), (n.z.asin() * 0.6 + 0.2).clamp(-0.05, 1.3))
                    }
                };
                let m = self.machine(&p)?;
                let (scene_json, _) = self.build(&m)?;
                let scene: vs_scene::Scene =
                    serde_json::from_str(&scene_json).map_err(|e| e.to_string())?;
                let world = scene.world_transforms(&scene.default_pose());
                let node = scene.nodes.iter().position(|n| n.name == pin.part);
                let size = node
                    .and_then(|i| part_radius(&scene, i))
                    .unwrap_or(1.0)
                    .clamp(0.4, 6.0);
                for (label, distance) in [
                    ("close-up", (size * 2.2).max(1.2)),
                    ("context", (size * 6.0).max(6.0)),
                ] {
                    let (yaw, pitch) = match node {
                        Some(i) => clear_view(
                            &scene,
                            &world,
                            i,
                            glam::Vec3::from(pin.local),
                            distance,
                            yaw0,
                            pitch0,
                        ),
                        None => (yaw0, pitch0),
                    };
                    let view = Some((
                        pin.part.clone(),
                        glam::Vec3::from(pin.local),
                        distance,
                        yaw,
                        pitch,
                    ));
                    match self.render_scene(&p, 900, 600, view, &json!({})) {
                        Ok(mut imgs) => {
                            out.push(json!({ "type": "text", "text": format!("{label}:") }));
                            out.append(&mut imgs);
                        }
                        Err(e) => out.push(json!({ "type": "text", "text": format!("({label} render unavailable: {e})") })),
                    }
                }
                Ok(out)
            }
            "update_pin" => {
                let p = self.project(args)?;
                let status = match args["status"].as_str() {
                    Some(st) => Some(
                        serde_json::from_value(json!(st)).map_err(|e| format!("status: {e}"))?,
                    ),
                    None => None,
                };
                let u = vs_project::pins::PinUpdate {
                    note: args["note"].as_str().map(str::to_owned),
                    status,
                    plan: args["plan"].as_str().map(str::to_owned),
                };
                let pin = vs_project::pins::update(&p.path, s(args, "pin")?, u)
                    .map_err(|e| e.to_string())?
                    .ok_or("no such pin (see list_pins)")?;
                Ok(text(format!("Updated pin {}.", pin.number)))
            }
            "add_pin" => {
                let p = self.project(args)?;
                let part = s(args, "part")?.to_owned();
                let m = self.machine(&p)?;
                let (scene_json, _) = self.build(&m)?;
                let scene: vs_scene::Scene =
                    serde_json::from_str(&scene_json).map_err(|e| e.to_string())?;
                let node = scene
                    .nodes
                    .iter()
                    .position(|n| n.name == part)
                    .ok_or_else(|| format!("no part named `{part}`"))?;
                let world = scene.world_transforms(&scene.default_pose());
                let vec3 = |k: &str| -> Option<glam::Vec3> {
                    let a = args[k].as_array()?;
                    Some(glam::Vec3::new(
                        a.first()?.as_f64()? as f32,
                        a.get(1)?.as_f64()? as f32,
                        a.get(2)?.as_f64()? as f32,
                    ))
                };
                let mut normal = glam::Vec3::Z;
                let local = if let Some(l) = vec3("local") {
                    l
                } else if let Some(w) = vec3("world") {
                    world[node].inverse().transform_point3(w)
                } else if let Some((l, n)) = surface_point(&scene, &world, node) {
                    normal = n;
                    l
                } else {
                    // Centre of the part's geometry.
                    let pts: Vec<glam::Vec3> = scene.nodes[node]
                        .surfaces
                        .iter()
                        .flat_map(|s| s.mesh.positions.iter().map(|q| glam::Vec3::from(*q)))
                        .collect();
                    if pts.is_empty() {
                        glam::Vec3::ZERO
                    } else {
                        let (mn, mx) = pts.iter().fold(
                            (glam::Vec3::splat(f32::MAX), glam::Vec3::splat(f32::MIN)),
                            |(a, b), q| (a.min(*q), b.max(*q)),
                        );
                        (mn + mx) * 0.5
                    }
                };
                let pin = vs_project::pins::add(
                    &p.path,
                    vs_project::pins::NewPin {
                        part,
                        local: local.to_array(),
                        world: world[node].transform_point3(local).to_array(),
                        normal: normal.to_array(),
                        note: s(args, "note")?.to_owned(),
                        author: self.author.clone(),
                        view: None,
                    },
                )
                .map_err(|e| e.to_string())?;
                Ok(text(format!("Dropped pin {}.", pin.number)))
            }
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
                let t = vs_knowledge::classes::excavator_typical(w);
                let mut v = serde_json::to_value(t).map_err(|e| e.to_string())?;
                if (t.operating_weight_t - w).abs() > 0.05 {
                    v["note"] = json!(format!(
                        "no figures for {w} t: these are for {} t, the nearest known. Use get_class_guide's table instead",
                        t.operating_weight_t
                    ));
                }
                Ok(text(pretty(&v)))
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
        let (w, h) = (
            args["width"].as_u64().unwrap_or(1280).clamp(64, 2560) as u32,
            args["height"].as_u64().unwrap_or(800).clamp(64, 2560) as u32,
        );
        self.render_scene(&p, w, h, None, args)
    }

    /// The first thing still to do, in the order the work goes.
    fn next_step(&mut self, p: &Project) -> String {
        let done = |s: &str| format!("NOT FINISHED. Next: {s}");
        let m = match self.machine(p) {
            Ok(Machine::Custom { params }) => params,
            Ok(_) => return done("this project uses the retired generator; design the machine from scratch with set_custom_machine."),
            Err(_) => {
                let photos = if vs_project::photos::list(&p.path).is_empty() {
                    " If the user has photos of the real machine, ask them to add them; without photos, work from get_class_guide and what you know of the real machine."
                } else {
                    " list_photos shows the user's reference photos: match them."
                };
                let stages = crate::review::stages(p.meta.machine_class);
                return done(&format!(
                    "the model, in stages. 1) get_class_guide for typical sizes and the order to build in. 2) get_schema of `pieces` for the ready-made pieces (boom, cab, tyres...): use them instead of drawing boxes. 3) set_custom_machine with the first stage only ({}), then add one stage at a time with edit_custom_machine ({}); each save is checked and kept. render_view after each stage.{photos}",
                    stages.0, stages.1
                ));
            }
        };
        if let Some(r) = vs_project::versions::last_refused(&p.path) {
            return done(&format!(
                "fix the change that was refused at {} and save it again (edit_custom_machine). Why: {}",
                r.time.format("%H:%M"),
                r.message.lines().take(6).collect::<Vec<_>>().join(" ")
            ));
        }
        let sharp = vs_parts::custom::sharp_edges(&m);
        if !sharp.is_empty() {
            return done(&format!(
                "round {} shape(s) with knife-sharp edges (fillet on the part or shape), largest first: {}",
                sharp.len(),
                sharp.iter().take(5).cloned().collect::<Vec<_>>().join("; ")
            ));
        }
        if !p.path.join(TEXTURE_FILE).is_file() {
            let last = crate::review::last_stage(p.meta.machine_class);
            return done(&format!("first make sure every stage of get_class_guide is in, the last one too ({last}). Then the texture step, so the review sees the machine as it will look: get_texture, then set_texture (each material's colour, finish and wear; condition for overall age), then bake_textures."));
        }
        let version = vs_project::versions::latest(&p.path).map(|v| v.n as u64);
        let reviews = crate::review::Reviews::load(&p.path);
        if !reviews.done(version) {
            let open = reviews.open();
            let latest_on_this = reviews.passes.last().is_some_and(|l| l.version == version)
                && !painted_since_review(&p.path);
            return done(&if reviews.passes.is_empty() {
                "the first review pass: review_machine shows the pictures and what to judge. A machine takes at least two passes; it is reviewed when a pass names nothing but faults marked cannot_fix.".to_string()
            } else if open.iter().any(|f| !f.cannot_fix) && latest_on_this {
                format!(
                    "fix the {} fault(s) of review pass {} (edit_custom_machine), worst first: {}. Then review_machine again.",
                    open.len(),
                    reviews.passes.len(),
                    open.iter().take(4).map(|f| format!("[{}] {}: {}", f.area, f.part, f.fault)).collect::<Vec<_>>().join("; ")
                )
            } else {
                format!(
                    "review pass {}: review_machine for fresh pictures of the changed model ({} pass(es) so far; at least {} and one that finds nothing).",
                    reviews.passes.len() + 1,
                    reviews.passes.len(),
                    crate::review::MIN_PASSES
                )
            });
        }
        if p.meta.machine_class == MachineClass::Dozer {
            let modified = |f: &Path| f.metadata().and_then(|m| m.modified()).ok();
            let made = modified(&p.path.join(MACHINE_FILE));
            let glb = std::fs::read_dir(p.path.join("exports"))
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path())
                .filter(|f| f.extension().is_some_and(|x| x == "glb"))
                .find(|f| modified(f) >= made);
            return match glb {
                None => done("export_model. (The game takes no dozers as packs, so a dozer needs no game block: its GLB is the result.)"),
                Some(f) => format!(
                    "FINISHED: reviewed in {} passes and exported. The model is {}. Tell the user that the game itself takes no dozers as packs, so there is a model but no pack.",
                    reviews.passes.len(),
                    f.display()
                ),
            };
        }
        if !p.path.join(vs_pack::GAME_FILE).is_file() {
            return done("the game block. get_game_spec drafts it; check every estimate against get_class_guide and the real machine, and save it with set_game_spec.");
        }
        match self.pack(p, None, false) {
            Ok((r, _)) if r["pass"] != json!(true) => {
                return done(&format!(
                    "fix what check_game_pack reports: {}",
                    serde_json::to_string(&r["errors"]).unwrap_or_default()
                ));
            }
            Ok((r, _)) if r["warnings"].as_array().is_some_and(|w| !w.is_empty()) => {
                return done(&format!(
                    "clear check_game_pack's warnings (a pack should pass with none): {}",
                    serde_json::to_string(&r["warnings"]).unwrap_or_default()
                ));
            }
            Err(e) => return done(&format!("the game pack can't be checked yet: {e}")),
            _ => {}
        }
        let (built_m, built) = match self.custom_scene(p) {
            Ok(x) => x,
            Err(e) => return done(&format!("fix the model so it builds: {e}")),
        };
        let (spec, _) = self.game_spec(p, &built_m, &built);
        let zip = p.path.join("exports").join(format!("{}_pack.zip", spec.id));
        let modified = |f: &Path| f.metadata().and_then(|m| m.modified()).ok();
        let machine_time = modified(&p.path.join(MACHINE_FILE));
        if modified(&zip).is_none_or(|z| machine_time.is_some_and(|m| m > z)) {
            return done("export_pack (the model changed since the last pack, or there is none).");
        }
        format!(
            "FINISHED: reviewed in {} passes, exported and checked. The pack is {}. Tell the user to put it in Documents\\Dirt Digger\\Mods, press RELOAD under MODS & MAPS > Installed, switch it on and spawn it from EQUIPMENT CATALOG > MODDED MACHINES.{} The default pack has clean flat colours (the game adds the dirt); export_pack with textured: true gives the worn look of the pictures. Any change to the model means reviewing and exporting again.",
            reviews.passes.len(),
            zip.display(),
            if spec.kind == vs_pack::spec::Kind::Trailer {
                " Tell them too that the game loads trailers only with its console setting gp.packs.trailers 1, which is off by default."
            } else {
                ""
            }
        )
    }

    /// The game's collision shapes as the pack would export them, a colour
    /// per body over a ghost of the model, with each body's shape count.
    fn collision(
        &mut self,
        p: &Project,
    ) -> Result<(vs_scene::Scene, Vec<(String, usize)>), String> {
        let (m, built) = self.custom_scene(p)?;
        let (spec, _) = self.game_spec(p, &m, &built);
        let out =
            vs_pack::export(&built, &m, &spec, vs_pack::export::grey_png(64)).map_err(|e| {
                format!(
                    "can't export to show collision; missing: {}",
                    e.0.join(", ")
                )
            })?;
        vs_pack::view::collision_scene(&out.zip)
    }

    /// For the app: the collision view of a project (by folder) as scene
    /// JSON, and a line naming the shapes per body.
    pub fn collision_scene_json(&mut self, project: &str) -> Result<(String, String), String> {
        let p = self.project(&json!({ "project": project }))?;
        let (scene, counts) = self.collision(&p)?;
        Ok((
            serde_json::to_string(&scene).map_err(|e| e.to_string())?,
            counts
                .iter()
                .map(|(b, n)| format!("{b} {n}"))
                .collect::<Vec<_>>()
                .join(", "),
        ))
    }

    /// The standard picture set (see the tool's description).
    fn picture_set(&mut self, args: &Value) -> Result<Vec<Value>, String> {
        self.pictures(args, false)
    }

    /// The standard pictures; for a review also two under a low sun.
    fn pictures(&mut self, args: &Value, review: bool) -> Result<Vec<Value>, String> {
        let p = self.project(args)?;
        let (m, built) = self.custom_scene(&p)?;
        let (spec, _) = self.game_spec(&p, &m, &built);
        let scene = self.build_scene(&p)?.scene;
        let pose = scene.default_pose();
        let world = scene.world_transforms(&pose);
        // World bounds of one node's own surfaces.
        let bounds_of = |i: usize| -> Option<(glam::Vec3, glam::Vec3)> {
            let mut lo = glam::Vec3::splat(f32::MAX);
            let mut hi = glam::Vec3::splat(f32::MIN);
            for s in &scene.nodes[i].surfaces {
                for q in &s.mesh.positions {
                    let w = world[i].transform_point3(glam::Vec3::from(*q));
                    lo = lo.min(w);
                    hi = hi.max(w);
                }
            }
            (lo.x <= hi.x).then_some((lo, hi))
        };
        let mut views: Vec<(&str, Value)> = vec![
            (
                "front_three_quarter",
                json!({ "yaw_deg": 35, "pitch_deg": 14, "zoom": 1.5 }),
            ),
            (
                "rear_three_quarter",
                json!({ "yaw_deg": 215, "pitch_deg": 16, "zoom": 1.5 }),
            ),
            (
                "side",
                json!({ "yaw_deg": 90, "pitch_deg": 4, "zoom": 1.45 }),
            ),
        ];
        // Working: every arm at the middle of its travel (a tipping body
        // nearly all the way), held back so that nothing digs into the ground.
        let lowest = |pose: &[f32]| -> f32 {
            let w = scene.world_transforms(pose);
            let mut z = f32::MAX;
            for (n, w) in scene.nodes.iter().zip(&w) {
                for q in n.surfaces.iter().flat_map(|s| &s.mesh.positions) {
                    z = z.min(w.transform_point3(glam::Vec3::from(*q)).z);
                }
            }
            z
        };
        let ground = lowest(&pose).min(0.0) - 0.01;
        let mut goal = pose.clone();
        let mut work = serde_json::Map::new();
        for j in scene.joints() {
            if j.kind == vs_scene::JointKind::Angle && j.max > j.min && j.max - j.min < 6.0 {
                let n = j.name.to_lowercase();
                let tips = p.meta.machine_class != MachineClass::Excavator
                    && ["bed", "dump", "box", "body"].iter().any(|w| n.contains(w));
                goal[j.node] = match (tips, j.max.abs() >= j.min.abs()) {
                    (false, _) => (j.min + j.max) * 0.5,
                    (true, true) => j.min + 0.9 * (j.max - j.min),
                    (true, false) => j.max - 0.9 * (j.max - j.min),
                };
            }
        }
        // (A machine that can't clear the ground on the way is shown as is.)
        let part_way = |t: f32| -> Vec<f32> {
            pose.iter()
                .zip(&goal)
                .map(|(a, b)| a + (b - a) * t)
                .collect()
        };
        let share = (2..=10)
            .rev()
            .map(|k| k as f32 / 10.0)
            .find(|t| lowest(&part_way(*t)) >= ground);
        let mut shown = part_way(share.unwrap_or(1.0));
        if share.is_none() {
            // Lift the boom until the rest clears the ground.
            if let Some(j) = scene
                .joints()
                .into_iter()
                .find(|j| j.name.to_lowercase().contains("boom"))
            {
                let clear = (1..=10).find_map(|k| {
                    let d = 0.05 * k as f32;
                    [0.5 - d, 0.5 + d].into_iter().find_map(|t| {
                        let mut q = shown.clone();
                        q[j.node] = j.min + (j.max - j.min) * t;
                        (lowest(&q) >= ground).then_some(q)
                    })
                });
                shown = clear.unwrap_or(shown);
            }
        }
        for j in scene.joints() {
            if goal[j.node] != pose[j.node] {
                work.insert(j.name.clone(), json!(shown[j.node].to_degrees()));
            }
        }
        views.push((
            "working",
            json!({ "yaw_deg": 50, "pitch_deg": 18, "zoom": 1.4, "pose": Value::Object(work) }),
        ));
        // Cab: the part named for it, else the body the seat is on.
        let cab = scene
            .nodes
            .iter()
            .position(|n| n.name.to_lowercase().contains("cab") && !n.surfaces.is_empty())
            .and_then(bounds_of);
        match (cab, &spec.seat) {
            (Some((lo, hi)), _) => views.push((
                "cab",
                json!({ "target": ((lo + hi) * 0.5).to_array(), "distance": ((hi - lo).length() * 1.6).max(1.2),
                        "yaw_deg": 30, "pitch_deg": 12 }),
            )),
            // No part named for it: around the seat.
            (None, Some(seat)) => {
                let c = seat.point.map(|x| x as f32);
                views.push((
                    "cab",
                    json!({ "target": [c[0], c[1], c[2] + 0.35], "distance": 3.4, "yaw_deg": 30, "pitch_deg": 14 }),
                ));
            }
            _ => {}
        }
        if let Some(seat) = &spec.seat {
            let c = seat.camera.map(|x| x as f32);
            views.push((
                "operator",
                json!({ "eye": c, "yaw_deg": 0, "pitch_deg": -26, "fov_deg": 88 }),
            ));
        }
        // The busiest hinge: one a cylinder works, with most parts close by.
        let origin = |i: usize| world[i].transform_point3(glam::Vec3::ZERO);
        // (A part's own origin may lie far down its hinge's axis: its pins say
        // where the joint really is, the highest one if there are several.)
        let joint_at = |i: usize| {
            m.parts
                .iter()
                .find(|p| p.name == scene.nodes[i].name)
                .into_iter()
                .flat_map(|p| &p.contacts)
                .filter_map(|c| match &c.kind {
                    vs_scene::rules::ContactKind::Pin { point, .. } => {
                        Some(world[i].transform_point3(glam::Vec3::from(*point)))
                    }
                    _ => None,
                })
                .max_by(|a, b| a.z.total_cmp(&b.z))
                .unwrap_or(origin(i))
        };
        let worked: Vec<usize> = m
            .cylinders
            .iter()
            .flat_map(|c| vs_pack::cyl::turns(&built, c))
            .collect();
        let mut hinges: Vec<_> = scene
            .joints()
            .into_iter()
            .filter(|j| j.kind == vs_scene::JointKind::Angle)
            .map(|j| {
                let o = joint_at(j.node);
                let n = (0..scene.nodes.len())
                    .filter(|&k| origin(k).distance(o) < 0.6)
                    .count();
                (worked.contains(&j.node), n, j)
            })
            .collect();
        hinges.sort_by_key(|h| std::cmp::Reverse((h.0, h.1)));
        // From where it can be seen. A joint often sits under or inside
        // something: try each end of its pin from a ring of directions.
        const AWAY: f32 = 1.6;
        let clear = |o: glam::Vec3, yaw: f32, pitch: f32| -> f32 {
            let (a, b) = (yaw.to_radians(), pitch.to_radians());
            let dir = glam::Vec3::new(a.cos() * b.cos(), a.sin() * b.cos(), b.sin());
            let eye = o + dir * AWAY;
            if eye.z < 0.1 {
                return 0.0;
            }
            let mut first = AWAY;
            for (n, w) in scene.nodes.iter().zip(&world) {
                for m in n.surfaces.iter().map(|s| &s.mesh) {
                    let at = |i: u32| w.transform_point3(glam::Vec3::from(m.positions[i as usize]));
                    for t in m.indices.chunks_exact(3) {
                        if let Some(d) = ray_hit(eye, -dir, [at(t[0]), at(t[1]), at(t[2])]) {
                            first = first.min(d);
                        }
                    }
                }
            }
            first
        };
        let mut best: Option<(f32, glam::Vec3, f32, f32, String)> = None;
        'search: for (_, _, j) in hinges.iter().take(4) {
            let o = joint_at(j.node);
            // How far the part reaches sideways close to its pin.
            let (mut lo, mut hi) = (o.y, o.y);
            for s in &scene.nodes[j.node].surfaces {
                for q in &s.mesh.positions {
                    let q = world[j.node].transform_point3(glam::Vec3::from(*q));
                    if glam::Vec2::new(q.x - o.x, q.z - o.z).length() < 0.15 {
                        lo = lo.min(q.y);
                        hi = hi.max(q.y);
                    }
                }
            }
            for (y, yaws) in [(hi, [60.0, 110.0, 30.0]), (lo, [300.0, 250.0, 330.0])] {
                let at = glam::Vec3::new(o.x, y, o.z);
                for (yaw, pitch) in yaws
                    .into_iter()
                    .flat_map(|y| [(y, 15.0), (y, -8.0), (y, 40.0)])
                {
                    let d = clear(at, yaw, pitch);
                    if best.as_ref().is_none_or(|b| d > b.0 + 0.05) {
                        best = Some((d, at, yaw, pitch, j.name.clone()));
                    }
                    if d > AWAY - 0.12 {
                        break 'search;
                    }
                }
            }
        }
        if let Some((_, o, yaw, pitch, name)) = best {
            views.push((
                "detail_busiest_joint",
                json!({ "target": o.to_array(), "distance": AWAY, "yaw_deg": yaw, "pitch_deg": pitch, "joint": name }),
            ));
        }
        if review || args["low_sun"] == json!(true) {
            views.push((
                "low_sun_front",
                json!({ "yaw_deg": 35, "pitch_deg": 14, "zoom": 1.5, "light": "low_sun" }),
            ));
            views.push((
                "low_sun_rear",
                json!({ "yaw_deg": 215, "pitch_deg": 16, "zoom": 1.5, "light": "low_sun" }),
            ));
        }
        let dir = p
            .path
            .join("exports")
            .join(format!("{}_source", spec.id))
            .join("pictures");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        // A review looks at the small copies only: render them at that size.
        let (w, h) = if review {
            (768u32, 432u32)
        } else {
            (1920u32, 1080u32)
        };
        let mut out = Vec::new();
        let mut names = Vec::new();
        for (name, mut a) in views {
            a["project"] = args["project"].clone();
            let (rgba, _) = self.render_rgba(&p, w, h, None, &a)?;
            let img = image::RgbaImage::from_raw(w, h, rgba).ok_or("render size")?;
            if !review {
                let file = dir.join(format!("{name}.png"));
                img.save(&file).map_err(|e| e.to_string())?;
            }
            // Small JPEGs in the answer: an AI must see them, and a tool
            // result has to stay small.
            let small = image::DynamicImage::ImageRgba8(image::imageops::resize(
                &img,
                768,
                432,
                image::imageops::FilterType::Triangle,
            ))
            .to_rgb8();
            let mut jpg = Vec::new();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 82)
                .encode_image(&small)
                .map_err(|e| e.to_string())?;
            out.push(json!({ "type": "text", "text": name }));
            out.push(json!({ "type": "image", "data": base64::engine::general_purpose::STANDARD.encode(&jpg), "mimeType": "image/jpeg" }));
            names.push(name);
        }
        if !review {
            out.push(json!({ "type": "text", "text": format!("{} pictures at 1920x1080 in {}", names.len(), dir.display()) }));
        }
        Ok(out)
    }

    /// Render with pins shown as markers. `focus`: (part, local point,
    /// distance, yaw, pitch) to look at a spot; otherwise frame the machine
    /// using yaw_deg / pitch_deg / zoom from `args`.
    fn render_scene(
        &mut self,
        p: &Project,
        w: u32,
        h: u32,
        focus: Option<(String, glam::Vec3, f32, f32, f32)>,
        args: &Value,
    ) -> Result<Vec<Value>, String> {
        let (rgba, info) = self.render_rgba(p, w, h, focus, args)?;
        // A JPEG: a tenth of the PNG's size in the answer, and an AI sees
        // the same.
        let rgb = image::RgbaImage::from_raw(w, h, rgba)
            .map(|i| image::DynamicImage::ImageRgba8(i).to_rgb8())
            .ok_or("the picture came out the wrong size")?;
        let mut jpg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 88)
            .encode_image(&rgb)
            .map_err(|e| e.to_string())?;
        let data = base64::engine::general_purpose::STANDARD.encode(&jpg);
        Ok(vec![
            json!({ "type": "image", "data": data, "mimeType": "image/jpeg" }),
            json!({ "type": "text", "text": info }),
        ])
    }

    /// Render to RGBA8 with pins as markers and baked maps when current.
    fn render_rgba(
        &mut self,
        p: &Project,
        w: u32,
        h: u32,
        focus: Option<(String, glam::Vec3, f32, f32, f32)>,
        args: &Value,
    ) -> Result<(Vec<u8>, String), String> {
        let prepared = self.build_scene(p)?;
        let (mut scene, kernel, mut baked) = (prepared.scene, prepared.kernel, prepared.baked);
        // The game's collision shapes, read back from the pack as it would export.
        let mut collision_note = String::new();
        if args["show"].as_str() == Some("collision") {
            let (s, counts) = self.collision(p)?;
            scene = s;
            baked = None;
            collision_note = format!(
                " Collision (each body a colour, the model ghosted, hinges at 0): {}.",
                counts
                    .iter()
                    .map(|(b, n)| format!("{b} {n}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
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
        let world = scene.world_transforms(&pose);
        // (Exported parts are named `Bucket` where the model says `bucket`.)
        let plain = |s: &str| s.replace(['_', ' '], "").to_lowercase();
        let node_of = |name: &str| {
            let by = |same: &dyn Fn(&str) -> bool| scene.nodes.iter().position(|n| same(&n.name));
            by(&|n| n == name).or_else(|| by(&|n| plain(n) == plain(name)))
        };
        let mut camera = vs_render::Camera::default();
        match &focus {
            Some((part, local, distance, yaw, pitch)) => {
                let node = node_of(part)
                    .ok_or_else(|| format!("the pinned part `{part}` no longer exists"))?;
                camera.target = world[node].transform_point3(*local);
                camera.distance = *distance;
                camera.yaw = *yaw;
                camera.pitch = *pitch;
            }
            None => {
                camera.yaw = (args["yaw_deg"].as_f64().unwrap_or(40.0) as f32).to_radians();
                camera.pitch = (args["pitch_deg"].as_f64().unwrap_or(16.0) as f32).to_radians();
                if let Some(b) = scene.bounds(&pose) {
                    camera.frame(b, w as f32 / h as f32);
                }
                camera.zoom(1.0 / args["zoom"].as_f64().unwrap_or(1.0).max(0.05) as f32);
            }
        }
        let v3 = |v: &Value| -> Option<glam::Vec3> {
            let a = v.as_array()?;
            Some(glam::Vec3::new(
                a.first()?.as_f64()? as f32,
                a.get(1)?.as_f64()? as f32,
                a.get(2)?.as_f64()? as f32,
            ))
        };
        if let Some(f) = args["fov_deg"].as_f64() {
            camera.fov = (f as f32).clamp(10.0, 100.0).to_radians();
        }
        if let Some(eye) = v3(&args["eye"]) {
            // Looking out from a point (the operator's eyes): yaw_deg is the
            // direction looked in (0 = forward, +X), pitch_deg up from level.
            let a = (args["yaw_deg"].as_f64().unwrap_or(0.0) as f32).to_radians();
            let b = (args["pitch_deg"].as_f64().unwrap_or(-8.0) as f32).to_radians();
            let f = glam::Vec3::new(a.cos() * b.cos(), a.sin() * b.cos(), b.sin());
            camera.distance = 1.0;
            camera.target = eye + f;
            camera.yaw = a + std::f32::consts::PI;
            camera.pitch = -b;
        } else if let Some(target) = v3(&args["target"]).or(v3(&args["look_at"])) {
            camera.target = target;
            camera.distance = args["distance"].as_f64().unwrap_or(3.0).max(0.2) as f32
        } else if let Some(part) = args["look_at"].as_str() {
            // A close-up: the camera turns about the middle of one part.
            let node = node_of(part).ok_or_else(|| {
                format!(
                    "look_at: no part `{part}`. Parts: {}",
                    scene
                        .nodes
                        .iter()
                        .map(|n| n.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            })?;
            let mut lo = glam::Vec3::splat(f32::MAX);
            let mut hi = glam::Vec3::splat(f32::MIN);
            for s in &scene.nodes[node].surfaces {
                for q in &s.mesh.positions {
                    let q = world[node].transform_point3(glam::Vec3::from(*q));
                    lo = lo.min(q);
                    hi = hi.max(q);
                }
            }
            if lo.x <= hi.x {
                camera.target = (lo + hi) * 0.5;
                let size = (hi - lo).length().max(0.1);
                camera.distance = args["distance"]
                    .as_f64()
                    .map(|d| d.max(0.2) as f32)
                    .unwrap_or(size * 1.6);
            }
        }
        // Pins as markers, coloured by status.
        let extent = scene
            .bounds(&pose)
            .map(|(a, b)| (b - a).length())
            .unwrap_or(5.0);
        let markers: Vec<vs_render::Marker> = vs_project::pins::load(&p.path)
            .pins
            .iter()
            .filter_map(|pin| {
                let node = node_of(&pin.part)?;
                Some(vs_render::Marker {
                    position: world[node].transform_point3(glam::Vec3::from(pin.local)),
                    color: match pin.status {
                        vs_project::pins::PinStatus::Open => [0.9, 0.08, 0.05],
                        vs_project::pins::PinStatus::Planned => [0.95, 0.55, 0.02],
                        vs_project::pins::PinStatus::Fixed => [0.1, 0.6, 0.15],
                        vs_project::pins::PinStatus::WontFix => [0.35, 0.35, 0.38],
                    },
                    radius: (extent * 0.006).max(0.03).min(camera.distance * 0.012),
                })
            })
            .collect();
        if self.renderer.is_none() {
            self.renderer = Some(
                vs_render::Renderer::headless().map_err(|e| format!("can't render here: {e}"))?,
            );
        }
        let r = self.renderer.as_mut().unwrap();
        let tris = scene.triangle_count();
        let part_names: Vec<String> = {
            let mut v: Vec<String> = scene.nodes.iter().map(|n| n.name.clone()).collect();
            v.dedup();
            v
        };
        r.set_scene(scene);
        r.set_markers(markers);
        // Baked maps (uploaded once per texture key).
        let textured = baked.is_some();
        if let Some(index) = &baked {
            for e in &index.entries {
                let Ok(key) = u64::from_str_radix(&e.key, 16) else {
                    continue;
                };
                if !r.has_texture(key) {
                    let load = |kind: &str| -> Option<Vec<u8>> {
                        let png = vs_build::project::read_map(&p.path, &e.key, kind).ok()?;
                        Some(image::load_from_memory(&png).ok()?.to_rgba8().into_raw())
                    };
                    if let (Some(a), Some(n), Some(o)) =
                        (load("albedo"), load("normal"), load("orm"))
                    {
                        let _ = r.upload_texture(
                            key,
                            &vs_render::SurfaceMaps {
                                size: e.size,
                                albedo: &a,
                                normal: &n,
                                orm: &o,
                            },
                        );
                    }
                }
                r.assign_texture(e.node, e.surface, key);
            }
        }
        r.enable_ao();
        r.set_lighting(match args["light"].as_str() {
            Some("low_sun") => vs_render::Lighting::LowSun,
            _ => vs_render::Lighting::Studio,
        });
        // Twice the size, then halved: smooth edges without a multisampled
        // target.
        let big = r
            .render_rgba(w * 2, h * 2, &camera, &pose)
            .map_err(|e| e.to_string())?;
        r.set_lighting(vs_render::Lighting::Studio);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h as usize {
            for x in 0..w as usize {
                for c in 0..4 {
                    let at = |dx: usize, dy: usize| {
                        big[((y * 2 + dy) * (w as usize * 2) + x * 2 + dx) * 4 + c] as u32
                    };
                    rgba[(y * w as usize + x) * 4 + c] =
                        ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8;
                }
            }
        }
        let mut names = part_names;
        names.sort();
        names.dedup();
        Ok((
            rgba,
            if collision_note.is_empty() {
                format!(
                    "{w}x{h}, built on {kernel}, {tris} triangles, {}. Parts: {}",
                    if textured {
                        "with baked textures"
                    } else {
                        "not baked (run bake_textures after the texture step)"
                    },
                    names.join(", ")
                )
            } else {
                format!("{w}x{h}.{collision_note}")
            },
        ))
    }

    /// The photo beside a render from the same angle, and the two blended,
    /// so differences jump out.
    fn compare_photo(&mut self, args: &Value) -> Result<Vec<Value>, String> {
        let p = self.project(args)?;
        let name = s(args, "photo")?;
        let bytes = vs_project::photos::read(&p.path, name).map_err(|e| e.to_string())?;
        let photo = image::load_from_memory(&bytes)
            .map_err(|e| e.to_string())?
            .to_rgba8();
        // Each panel at most 760 px wide; keep the photo's aspect.
        let pw = 760u32.min(photo.width());
        let ph =
            ((photo.height() as f32 * pw as f32 / photo.width() as f32).round() as u32).max(64);
        let photo = image::imageops::resize(&photo, pw, ph, image::imageops::FilterType::Triangle);
        let (rgba, info) = self.render_rgba(&p, pw, ph, None, args)?;
        let render = image::RgbaImage::from_raw(pw, ph, rgba).ok_or("render size mismatch")?;
        let mut out = image::RgbaImage::new(pw * 3, ph);
        image::imageops::overlay(&mut out, &photo, 0, 0);
        image::imageops::overlay(&mut out, &render, pw as i64, 0);
        for y in 0..ph {
            for x in 0..pw {
                let a = photo.get_pixel(x, y).0;
                let b = render.get_pixel(x, y).0;
                let px = [0, 1, 2].map(|c| ((a[c] as u16 + b[c] as u16) / 2) as u8);
                out.put_pixel(pw * 2 + x, y, image::Rgba([px[0], px[1], px[2], 255]));
            }
        }
        let mut jpg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 85)
            .encode_image(&image::DynamicImage::ImageRgba8(out).to_rgb8())
            .map_err(|e| e.to_string())?;
        Ok(vec![
            json!({ "type": "image", "data": base64::engine::general_purpose::STANDARD.encode(&jpg), "mimeType": "image/jpeg" }),
            json!({ "type": "text", "text": format!("Left: photo {name}. Middle: the model from yaw {}°, pitch {}°. Right: both blended. Adjust yaw_deg, pitch_deg and zoom until the camera matches, then list every difference in shape, proportion and detail and fix them (or pin them). {info}", args["yaw_deg"].as_f64().unwrap_or(40.0), args["pitch_deg"].as_f64().unwrap_or(16.0)) }),
        ])
    }
}

/// Radius of a part's geometry (half its bounding-box diagonal).
fn part_radius(scene: &vs_scene::Scene, node: usize) -> Option<f32> {
    let pts = scene.nodes[node]
        .surfaces
        .iter()
        .flat_map(|s| s.mesh.positions.iter().map(|q| glam::Vec3::from(*q)));
    let (mn, mx) = pts.fold(
        (glam::Vec3::splat(f32::MAX), glam::Vec3::splat(f32::MIN)),
        |(a, b), q| (a.min(q), b.max(q)),
    );
    (mn.x <= mx.x).then(|| (mx - mn).length() * 0.5)
}

/// A visible point on a part's surface (part frame) and its world normal:
/// rays toward the part's centre from the sides, front and above, keeping
/// the first that hits this part.
fn surface_point(
    scene: &vs_scene::Scene,
    world: &[glam::Mat4],
    node: usize,
) -> Option<(glam::Vec3, glam::Vec3)> {
    let pts: Vec<glam::Vec3> = scene.nodes[node]
        .surfaces
        .iter()
        .flat_map(|s| s.mesh.positions.iter().map(|q| glam::Vec3::from(*q)))
        .collect();
    if pts.is_empty() {
        return None;
    }
    let (mn, mx) = pts.iter().fold(
        (glam::Vec3::splat(f32::MAX), glam::Vec3::splat(f32::MIN)),
        |(a, b), q| (a.min(*q), b.max(*q)),
    );
    let centre = world[node].transform_point3((mn + mx) * 0.5);
    let reach = (mx - mn).length() + 20.0;
    for dir in [
        glam::Vec3::Y,
        glam::Vec3::NEG_Y,
        glam::Vec3::X,
        glam::Vec3::Z,
        glam::Vec3::NEG_X,
    ] {
        if let Some(hit) = scene.raycast(world, centre + dir * reach, -dir) {
            if hit.node == node {
                return Some((glam::Vec3::from(hit.local), glam::Vec3::from(hit.normal)));
            }
        }
    }
    None
}

/// The camera angle nearest (yaw, pitch) from which the point is not hidden
/// behind another part.
fn clear_view(
    scene: &vs_scene::Scene,
    world: &[glam::Mat4],
    node: usize,
    local: glam::Vec3,
    distance: f32,
    yaw: f32,
    pitch: f32,
) -> (f32, f32) {
    let target = world[node].transform_point3(local);
    let visible = |y: f32, p: f32| {
        let eye =
            target + distance * glam::Vec3::new(p.cos() * y.cos(), p.cos() * y.sin(), p.sin());
        match scene.raycast(world, eye, target - eye) {
            Some(hit) => {
                hit.node == node || glam::Vec3::from(hit.point).distance(target) < 0.05 * distance
            }
            None => true,
        }
    };
    for dp in [0.0f32, 0.35, -0.2, 0.7] {
        for dy in [
            0.0f32,
            0.5,
            -0.5,
            1.0,
            -1.0,
            1.6,
            -1.6,
            2.4,
            -2.4,
            std::f32::consts::PI,
        ] {
            let (y, p) = (yaw + dy, (pitch + dp).clamp(-0.1, 1.45));
            if visible(y, p) {
                return (y, p);
            }
        }
    }
    (yaw, pitch)
}

fn source(
    origin: &str,
    url: Option<&str>,
    page: Option<&str>,
    args: &Value,
) -> vs_project::photos::PhotoSource {
    vs_project::photos::PhotoSource {
        origin: origin.into(),
        url: url.map(str::to_owned),
        page_url: page.map(str::to_owned),
        view: args["view"].as_str().map(str::to_owned),
        caption: args["caption"].as_str().map(str::to_owned),
        added: chrono::Utc::now(),
    }
}

pub(crate) fn fetch_image(url: &str) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let parsed = reqwest::Url::parse(url).map_err(|_| "url: not a web link".to_string())?;
    vs_research::images::public_https(&parsed)?;
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) VehicleStudio/0.1")
        .redirect(vs_research::images::public_redirects())
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client
        .get(parsed)
        .send()
        .map_err(|e| format!("download failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("download failed: HTTP {}", resp.status()));
    }
    let max = vs_project::photos::MAX_BYTES as u64;
    if resp.content_length().is_some_and(|n| n > max) {
        return Err("image too large".into());
    }
    // Never read more than a photo may be, whatever the server sends.
    let mut bytes = Vec::new();
    resp.take(max + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("download failed: {e}"))?;
    if bytes.len() as u64 > max {
        return Err("image too large".into());
    }
    Ok(bytes)
}

/// Shrink a photo so its long side is at most `max` px (what Claude sees
/// best), as base64 JPEG.
pub fn downscale(bytes: &[u8], max: u32) -> Result<(String, &'static str), String> {
    let img = image::load_from_memory(bytes).map_err(|e| format!("not a readable image: {e}"))?;
    let img = if img.width().max(img.height()) > max {
        img.resize(max, max, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85)
        .encode_image(&img.to_rgb8())
        .map_err(|e| e.to_string())?;
    Ok((
        base64::engine::general_purpose::STANDARD.encode(&out),
        "image/jpeg",
    ))
}

/// How to describe a machine part by part (the set_custom_machine tool).
pub const SCHEMAS: [&str; 10] = [
    "custom_machine",
    "pieces",
    "details",
    "part",
    "shape",
    "detail",
    "hinge",
    "game_spec",
    "game_numbers",
    "texture",
];

/// The large ready-made pieces, in words (filled in from each module).
pub const PIECES_DOC: &str = "PIECES: large ready-made pieces, used like details: in a part's \"details\": [{\"kind\": K, ...settings, \"position\": [x,y,z], \"rotation_deg\": [rx,ry,rz], \"materials\": {role: material}}]. piece_anchors gives the exact points other parts connect to (pins, lugs, mounts) for the settings you chose. A role you leave out of `materials` takes the part's material, so map lenses, glass, rubber, keepers and bare steel to their own. Wheels (sprocket, idler, track_roller, tyre) have an inner and an outer face: on the machine's right side (-y) turn them with rotation_deg [0,0,180]. The pieces' defaults fit each other for a 3 to 4 tonne machine; scale the sizes together for another class.";

/// A format's schema (from the types themselves) and an example of it.
pub fn schema_of(of: &str) -> Result<(Value, Value), String> {
    use vs_parts::custom::{CustomPart, Hinge, Shape};
    let part = json!({ "name": "boom", "parent": "upper", "material": "paint", "fillet": 0.012,
        "shape": { "type": "plate", "path": [[0, 0], [1.2, 0.5], [2.4, 0.2]], "thickness": 0.28, "width": 0.3, "axis": "y", "edge_radius": 0.01 },
        "shapes": [ { "shape": { "type": "cylinder", "radius": 0.06, "length": 0.36, "axis": [0, 1, 0] }, "position": [0, 0, 0], "material": "steel" } ],
        "position": [0.3, 0.1, 0.9], "hinge": { "axis": "y", "min_deg": -55, "max_deg": 10 },
        "details": [ { "kind": "hose", "points": [[0.3, 0.05, 0.2], [1.2, 0.05, 0.55], [2.2, 0.05, 0.3]], "diameter": 0.02, "clamps": 2, "position": [0, 0, 0] } ] });
    let shape = json!({ "type": "rounded_box", "size": [1.2, 0.9, 0.6], "radius": 0.04 });
    let detail = json!({ "kind": "bolts", "size": 0.016, "count": 6, "pattern": "row", "spacing": 0.08, "along": "x", "position": [0, 0, 0.1] });
    let hinge = json!({ "axis": [0, 1, 0], "min_deg": -40, "max_deg": 60, "default_deg": 0 });
    let machine = json!({
        "materials": [ { "name": "paint", "color": [0.95, 0.68, 0.05], "roughness": 0.45 },
                       { "name": "steel", "color": [0.45, 0.45, 0.46], "metallic": 1, "roughness": 0.4, "finish": "bare_steel" } ],
        "parts": [ { "name": "frame", "shape": { "type": "rounded_box", "size": [2, 1.2, 0.4], "radius": 0.03 }, "position": [0, 0, 0.5], "material": "paint" },
                   { "name": "upper", "parent": "frame", "shape": { "type": "rounded_box", "size": [1.6, 1.2, 0.6], "radius": 0.05 }, "position": [0, 0, 0.5], "material": "paint",
                     "hinge": { "axis": "z", "min_deg": -180, "max_deg": 180 } },
                   part ] });
    let game = json!({ "id": "mini_excavator_35", "name": "3.5 t Mini Excavator", "kind": "tracked", "controls": "excavator",
        "bodies": { "Chassis": { "mass_kg": 1500, "parts": ["frame"] } },
        "cylinders": { "boom_cyl": { "bore": 0.075, "rod": 0.045, "lever": "boom" } },
        "system_pressure": 24500000, "pump_flow": 0.0015,
        "seat": { "point": [0.1, 0.35, 1.05], "camera": [0.15, 0.35, 1.75], "exit": [0.1, 1.3, 0.0] },
        "lamps": [ { "point": [0.4, 0.0, 1.9], "aim": [1, 0, -0.2], "kind": "work" } ] });
    let texture = json!({ "textures": "own", "condition": 0.3,
        "materials": [ { "name": "paint", "color": [0.95, 0.68, 0.05], "finish": "paint", "wear": 0.4 },
                       { "name": "seat", "finish": "fabric" } ] });
    let to = |s: schemars::Schema| serde_json::to_value(s).unwrap_or_default();
    Ok(match of {
        "custom_machine" => (to(schemars::schema_for!(CustomMachine)), machine),
        // Ready-made pieces and details are described in words (their
        // schema is `detail`'s).
        "pieces" => (
            json!(format!(
                "{PIECES_DOC}\n\n{}",
                vs_parts::pieces::pieces_doc()
            )),
            Value::Null,
        ),
        "details" => (json!(vs_parts::generators::DOC), Value::Null),
        "game_numbers" => (json!(vs_pack::numbers::doc()), Value::Null),
        "part" => (to(schemars::schema_for!(CustomPart)), part),
        "shape" => (to(schemars::schema_for!(Shape)), shape),
        "detail" => (
            to(schemars::schema_for!(vs_parts::generators::PartDetail)),
            detail,
        ),
        "hinge" => (to(schemars::schema_for!(Hinge)), hinge),
        "game_spec" => (to(schemars::schema_for!(vs_pack::GameSpec)), game),
        "texture" => (to(schemars::schema_for!(TextureSet)), texture),
        _ => return Err(format!("of: one of {}", SCHEMAS.join(", "))),
    })
}

/// Where delete_project moves a project's folder (inside the projects
/// folder; not a project itself).
pub const DELETED_DIR: &str = "_deleted";

/// A weight in a project's name: "3.5 t", "3.5 tonne", "20t".
fn tonnes_in(name: &str) -> Option<f64> {
    let low = name.to_lowercase().replace(',', ".");
    let words: Vec<&str> = low
        .split(|c: char| c.is_whitespace() || c == '-' || c == '_')
        .collect();
    let unit = |w: &str| matches!(w, "t" | "ton" | "tons" | "tonne" | "tonnes");
    for (i, w) in words.iter().enumerate() {
        // "3.5t" in one word, or "3.5" followed by the unit.
        let digits = w.trim_end_matches(|c: char| c.is_alphabetic());
        let rest = &w[digits.len()..];
        if let Ok(v) = digits.parse::<f64>() {
            let next = words.get(i + 1).copied().unwrap_or("");
            if (unit(rest) || (rest.is_empty() && unit(next))) && (0.3..=600.0).contains(&v) {
                return Some(v);
            }
        }
    }
    None
}

/// Joints moved together: where an arm reaches the rest of the machine.
fn combination_note(scene: &vs_scene::Scene) -> String {
    let c = vs_scene::rules::combination_clashes(scene, &Default::default());
    if c.is_empty() {
        return String::new();
    }
    format!(
        "\nWARNING, with joints moved together ({} place(s); a real machine leaves these to the operator, but the game shows them passing through, so add a stop or reshape if it can happen in normal work):\n- {}",
        c.len(),
        c.iter()
            .take(10)
            .map(|v| v.message.clone())
            .collect::<Vec<_>>()
            .join("\n- ")
    )
}

/// Distance along a ray to a triangle (either side of it).
fn ray_hit(o: glam::Vec3, d: glam::Vec3, [a, b, c]: [glam::Vec3; 3]) -> Option<f32> {
    let (e1, e2) = (b - a, c - a);
    let p = d.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-12 {
        return None;
    }
    let s = o - a;
    let u = s.dot(p) / det;
    let q = s.cross(e1);
    let v = d.dot(q) / det;
    let t = e2.dot(q) / det;
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && t > 1e-4).then_some(t)
}

/// Read `v` as a `T`, naming where it went wrong (`machine.parts[1].hinge.axis: ...`).
pub fn parse_at<T: serde::de::DeserializeOwned>(v: &Value, root: &str) -> Result<T, String> {
    serde_path_to_error::deserialize(v.clone()).map_err(|e| {
        let path = e.path().to_string();
        let at = if path == "." || path.is_empty() {
            root.to_string()
        } else {
            format!("{root}.{path}")
        };
        // A detail's own fields aren't in the path: say which piece it is.
        let ptr = format!(
            "/{}",
            path.replace('[', ".").replace(']', "").replace('.', "/")
        );
        let kind = v
            .pointer(&ptr)
            .and_then(|x| x["kind"].as_str())
            .map(|k| format!(" ({k})"))
            .unwrap_or_default();
        let e = e.into_inner().to_string();
        let hint = if e.contains("expected an array of length 3") {
            "; every point is [x, y, z]"
        } else {
            ""
        };
        format!("{at}{kind}: {e}{hint}")
    })
}

pub const CUSTOM_MACHINE_DOC: &str = "Design the machine from scratch, part by part, from the reference photos (every machine \
type, excavators included: there are no templates). Replaces the project's machine. Metres, X forward, Y left, Z up. \
materials: [{name, color (sRGB 0-1), roughness, metallic, opacity, wear, finish}]. \
parts (parents listed before children): {name, parent?, position (in the parent's frame), rotation_deg [x,y,z] (turned about \
the parent's X first, then its Y, then its Z: matrix Rz*Ry*Rx; the same for shapes, details and pieces; a part's own turns only its `shape`, not its `shapes`, details or the parts on it: \
turn those one by one), material, \
fillet (edge radius), shape?, shapes?: [{shape, position (offset in the part), rotation_deg, material?, fillet}], \
hinge?: {axis, min_deg, max_deg, default_deg}, spins_with?: {track, axis (default Y), radius}, \
contacts?: [{with, kind: pin{point (in this part's own frame),radius} | slides | meshes}] (real-life overlaps with ANOTHER part only)}. \
Shapes: box{size}; rounded_box{size, radius, crown, bulge} (smooth panels, hoods, roofs, cushions, counterweights); \
cylinder{radius, length, axis}; sphere{radius}; \
extrude{points (closed outline; axis x: (y, z), axis y: (x, z), axis z: (x, y)), thickness, axis, smooth, holes [[...]], edge_radius} (side plates, booms, brackets, ears with \
pin bores; smooth: true makes the outline a smooth curve through the points, give a point twice for a sharp corner); \
plate{path (open curve), thickness, width, axis, smooth (default true), edge_radius} (bent plate: bucket wrappers, fenders, \
hoods, curved panels, chutes); loft{sections [{at, points}], axis, smooth} (solids that taper or change shape along their \
length: booms, flared bucket sides, tanks, cab shells; same point count per section); \
tube{from, to, radius}; sweep{path [[x,y,z]...], radius, closed} (bent pipes, hoses, handrails, welts); \
lathe{profile [[radius, height]...], axis} (wheels, tyres, hubs, idlers, rollers, lenses, knobs, tanks, exhaust tips); \
bellows{bottom_radius, top_radius, height, folds, depth, axis} (joystick boots, gaiters). Use many shapes per part: \
real parts have plates, gussets, bosses, bolts, seams, lips and fillets; nothing may look blocky. Copy the photos' \
curves exactly: anything curved in the photos (bucket shells, fenders, hoods, cab glass, counterweights) must be curved in \
the model (plate, smooth extrude, loft, lathe, rounded_box), never facets or boxes. \
tracks: [{name, parent, rear [x,z], front [x,z], rear_radius, front_radius (pitch line), y, shoe_width, shoe_pitch, \
grouser_height?, style: steel | single_grouser (dozers: one tall bar a shoe) | rubber, material}]: a chain of shoes round the sprocket and idler that runs with a drive input named after the \
track; sprockets, idlers and rollers you model with spins_with that track. \
cylinders: [{name, from, from_point, to, to_point, radius, barrel_material, rod_material, fitting_material?}]: barrel and \
rod on pins between two parts, staying on both pins as the Y-axis hinges between them move (booms, sticks, buckets, loader \
arms, dump bodies). Model the lugs the pins pass through. A cylinder opens to less than twice its closed length; \
trunnion: 0.1-0.7 holds the barrel by pins on its sides that far from its closed end (dozer lift cylinders). \
hoses: [{name, from, to, diameter, material, fitting_material?, length?}]: flexible hoses across joints, bending with the machine; an end is \
{part, point, dir} (dir = the way the hose leaves its fitting there) or {cylinder, port: base | head}. A hose hangs as a loop from both \
dirs (length: the real hose's, a little over the longest gap between its ends; its slack loops out as they come together) and may pass through nothing at any joint angle. Game packs have no bending hoses: they are left out there; lines along one part \
are `hose` or `hose_run` details, which are kept. \
A part with no hinge of its own that must move with a linkage takes `follow` in place of a hinge (bucket links: see the \
pieces' notes under bucket_link). \
condition: 0 new .. 1 derelict. HARD RULES checked on every save: no part may pass through another at rest or at any \
hinge limit (hinge ranges stop where parts would meet), no piece inside a part may pass through another piece, and every \
piece must touch the machine the way the real part is fastened; a model that breaks them is refused with the list to fix.";

/// How to write the game block (the set_game_spec tool).
pub const GAME_SPEC_DOC: &str = "Save the project's game block for Dirt Digger (merged into the saved one, or a draft from \
get_game_spec; `replace` to write it whole). Points are in the machine's own coordinates, like its parts (X forward, Y left, \
Z up, metres; the machine stands on the ground at z = 0 with its middle at x = y = 0). Fields: id (4-40 of a-z 0-9 _ -), \
name (no make or model), kind (wheeled | tracked | trailer | attachment), controls (pickup, loader, truck, excavator, semi...), \
shelf, price, fuel_tank_l; bodies {Name: {mass_kg, parts: [part names]}} (left out: one per hinged part, fixed parts join \
the body they hang on; at most 24 with wheels and cylinder barrels and rods); com [x,y,z]; machine {engine, gears, brakes, \
suspension...: get_schema of `game_numbers` names every field for each kind of machine; other names do nothing}; motors {Body: {lever, deg_per_s, torque_nm, flow_m3s}} \
for a pin a motor turns (an excavator's swing); cylinders {cylinder name: {bore, rod, lever, reverse, pair}}; \
system_pressure (Pa, at most 35e6), pump_flow (m3/s); seat {point, camera, exit, body}; lamps [{point, aim, kind: head | tail \
| work | beacon, group, body, name}]; wheels [{part (the drawn wheel) or point (the game draws it), axle, steer, driven \
(true | \"4wd\"), frame, radius, width, duals, oscillate_deg}]; places {\"HITCH_Ball\": {point, body}, \"JACK_Side\", \
\"BED_Floor\", \"TOW_Ball\", \"COUPLER_Plate\", \"EDGE_L\"...}; sheet {further spec-sheet sections as the reference \
writes them, naming places and bodies: hitch, bed, tow (get_schema of `game_numbers` has these three), coupler, levers, actions, stations, tiedowns, ramps, winch, \
fifth_wheel, steering_wheel, deck}; static_tracks (default false: the game draws moving tracks from one shoe, sprocket, idler and roller that the export \
gives it; true: the belts as fixed mesh, which don't move); estimated [fields worked out rather than read off a spec sheet]. Never invent spec-sheet fields: anything with no \
field goes in the export's report. No dozers or dozer blades as machines.";

#[cfg(test)]
mod parse_tests {
    use super::*;

    #[test]
    fn every_schema_example_parses_as_its_type() {
        use vs_parts::custom::{CustomPart, Hinge, Shape};
        for of in SCHEMAS {
            let (schema, ex) = schema_of(of).unwrap();
            if matches!(of, "pieces" | "details" | "game_numbers") {
                assert!(schema.as_str().is_some_and(|s| s.len() > 100), "{of}");
                continue;
            }
            assert!(schema.is_object(), "{of}");
            let r = match of {
                "custom_machine" => parse_at::<CustomMachine>(&ex, of)
                    .map(|m| m.validate().map_err(|e| e.to_string()))
                    .and_then(|x| x),
                "part" => parse_at::<CustomPart>(&ex, of).map(|_| ()),
                "shape" => parse_at::<Shape>(&ex, of).map(|_| ()),
                "detail" => parse_at::<vs_parts::generators::PartDetail>(&ex, of).map(|_| ()),
                "hinge" => parse_at::<Hinge>(&ex, of).map(|_| ()),
                "game_spec" => parse_at::<vs_pack::GameSpec>(&ex, of).map(|_| ()),
                _ => parse_at::<TextureSet>(&ex, of).map(|_| ()),
            };
            assert!(r.is_ok(), "{of}: {r:?}");
        }
    }

    #[test]
    fn the_tool_list_stays_small_enough_to_send_every_time() {
        let s = serde_json::to_string(&list()).unwrap();
        // Every message a player sends carries this list: detail belongs
        // behind get_schema.
        assert!(s.len() < 30_000, "tools are {} bytes", s.len());
    }

    #[test]
    fn errors_name_the_path() {
        let e = parse_at::<CustomMachine>(
            &json!({ "materials": [{"name": "p", "color": [1, 1, 1]}],
                     "parts": [{"name": "a", "shape": {"type": "box", "size": [1, 1, 1]}, "material": "p"},
                               {"name": "b", "parent": "a", "shape": {"type": "box", "size": [1, 1, 1]}, "material": "p",
                                "hinge": {"axis": [1, 1], "min_deg": 0, "max_deg": 10}}] }),
            "machine",
        )
        .unwrap_err();
        assert!(e.starts_with("machine.parts[1].hinge.axis:"), "{e}");
    }
}
