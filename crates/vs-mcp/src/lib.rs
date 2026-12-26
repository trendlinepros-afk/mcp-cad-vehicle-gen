//! Vehicle Studio's tool layer: the MCP server's tools, shared with the
//! app's chat box so Claude can do the same things over MCP (Claude Desktop,
//! Claude Code) or over the Claude API (in-app chat).

pub mod agent;
pub mod connect;
pub mod jobs;
pub mod review;
pub mod tools;

use serde_json::{json, Value};

pub const SUPPORTED: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

pub const INSTRUCTIONS: &str = "Vehicle Studio builds realistic, game-ready 3D machines (excavators, trucks, trailers, loaders and other equipment) \
and exports them as Dirt Digger machine packs. You design; the app builds, checks, pictures and exports.\n\
HOW TO WORK: create_project, then call next_step. Do what it says, then call next_step again, until it says FINISHED. \
In a new chat on an existing project, list_projects and next_step pick up where the last chat stopped; everything is saved as you go.\n\
The order next_step leads through:\n\
1. get_class_guide: typical sizes and numbers for the kind of machine, and the stages to build it in. Free; no research needed. \
If the user has photos of the real machine (list_photos), match them.\n\
2. Model in stages: set_custom_machine for the first stage, edit_custom_machine to add each next one (a small call each; \
one bad part never loses the rest). Use the ready-made pieces (get_schema of `pieces`) for booms, cabs, bodies, tyres, tracks, \
seats, hoses and the like: choose sizes, don't draw boxes. get_schema has every format with an example. render_view after each stage. Aim at 150 000 to 250 000 triangles (300 000 is the limit): weld beads and fine bolts add up.\n\
3. Texture (set_texture, bake_textures).\n\
4. review_machine: the pictures with a list of what to judge; answer with the ten worst differences from the real machine, \
fix them, and repeat. At least two passes; a machine is not finished while faults are open.\n\
5. The game block (get_game_spec, set_game_spec), check_game_pack, export_pack.\n\
RULES the app enforces on every save: no part passes through another in any pose; every part is attached the way the real one is \
(pins, bolts, welds). Pieces of ONE part sink 1 to 5 mm into each other; two DIFFERENT parts touch flush (1.5 mm at most) unless declared in `contacts`; hoses bend no tighter than six diameters. A refused save says what and where: fix that and save again.\n\
NEVER put a maker's name, logo, badge or model number in a name, material or text: packs are brand-free. \
Everything in a pack is made by the app: no downloaded textures or models. A dozer can be modelled and exported as GLB, but the game takes none as a pack (a small blade on an excavator is fine).\n\
Shape before detail: get the proportions right against the guide first; curved panels, layered depth (slats before a dark core, glass in a seal, \
doors with a gap), bevelled edges and glossy paint are what make it look real.";

pub fn handle(server: &mut tools::Server, msg: &Value) -> Option<Result<Value, (i64, String)>> {
    let method = msg["method"].as_str().unwrap_or("");
    // Notifications carry no id and get no reply.
    msg.get("id")?;
    Some(match method {
        "initialize" => {
            let asked = msg["params"]["protocolVersion"].as_str().unwrap_or("");
            let version = if SUPPORTED.contains(&asked) {
                asked
            } else {
                SUPPORTED[0]
            };
            Ok(json!({
                "protocolVersion": version,
                "capabilities": { "tools": { "listChanged": false } },
                "serverInfo": { "name": "vehicle-studio", "version": env!("CARGO_PKG_VERSION") },
                "instructions": INSTRUCTIONS,
            }))
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools::list() })),
        "tools/call" => {
            let name = msg["params"]["name"].as_str().unwrap_or("");
            let args = msg["params"]["arguments"].clone();
            Ok(match server.call(name, &args) {
                Ok(content) => json!({ "content": content, "isError": false }),
                Err(e) => json!({ "content": [{ "type": "text", "text": e }], "isError": true }),
            })
        }
        other => Err((-32601, format!("method not found: {other}"))),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn call(server: &mut tools::Server, id: u64, method: &str, params: Value) -> Value {
        handle(
            server,
            &json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }),
        )
        .unwrap()
        .unwrap()
    }

    fn tool(server: &mut tools::Server, name: &str, args: Value) -> (bool, String) {
        let r = call(
            server,
            9,
            "tools/call",
            json!({ "name": name, "arguments": args }),
        );
        (
            r["isError"] != json!(true),
            r["content"][0]["text"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
        )
    }

    #[test]
    fn projects_stay_inside_the_projects_folder_and_delete_moves_aside() {
        let base = std::env::temp_dir().join(format!("vs-mcp-paths-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("projects");
        let outside = base.join("elsewhere");
        std::fs::create_dir_all(&root).unwrap();
        // A real project outside the projects folder.
        let mut other = tools::Server::new(outside.clone());
        assert!(
            tool(
                &mut other,
                "create_project",
                json!({ "name": "Other", "class": "truck" })
            )
            .0
        );
        let stray = std::fs::read_dir(&outside)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();

        let mut s = tools::Server::new(root.clone());
        assert!(
            tool(
                &mut s,
                "create_project",
                json!({ "name": "Mine", "class": "truck" })
            )
            .0
        );
        let mine = std::fs::read_dir(&root)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let folder = mine.file_name().unwrap().to_string_lossy().into_owned();
        assert!(tool(&mut s, "get_project", json!({ "project": folder })).0);
        // Absolute paths and `..` to a project elsewhere are refused.
        for bad in [
            stray.display().to_string(),
            format!(
                "../elsewhere/{}",
                stray.file_name().unwrap().to_string_lossy()
            ),
            "..".to_string(),
            ".".to_string(),
        ] {
            let (ok, msg) = tool(&mut s, "get_project", json!({ "project": bad }));
            assert!(!ok, "{bad}: {msg}");
            let (ok, _) = tool(
                &mut s,
                "delete_project",
                json!({ "project": bad, "confirm": "Other" }),
            );
            assert!(!ok, "{bad}");
        }
        assert!(stray.is_dir());
        // Without the name nothing happens; with it the folder is moved,
        // not destroyed.
        assert!(tool(&mut s, "delete_project", json!({ "project": folder })).0);
        assert!(mine.is_dir());
        let (ok, msg) = tool(
            &mut s,
            "delete_project",
            json!({ "project": folder, "confirm": "Mine" }),
        );
        assert!(ok, "{msg}");
        assert!(!mine.exists());
        let kept: Vec<_> = std::fs::read_dir(root.join(tools::DELETED_DIR))
            .unwrap()
            .collect();
        assert_eq!(kept.len(), 1);
        let (_, list) = tool(&mut s, "list_projects", json!({}));
        assert!(!list.contains("Mine"), "{list}");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn only_public_https_pictures_are_fetched() {
        for bad in [
            "127.0.0.1",
            "10.1.2.3",
            "192.168.1.10",
            "172.16.0.1",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "::1",
            "fc00::1",
            "fe80::1",
            "::ffff:10.0.0.1",
        ] {
            assert!(
                !vs_research::images::is_public(bad.parse().unwrap()),
                "{bad}"
            );
        }
        for good in ["93.184.216.34", "2606:2800:220:1:248:1893:25c8:1946"] {
            assert!(
                vs_research::images::is_public(good.parse().unwrap()),
                "{good}"
            );
        }
        for url in [
            "http://example.com/a.jpg",
            "https://127.0.0.1/a.jpg",
            "https://localhost/a.jpg",
            "file:///etc/passwd",
        ] {
            assert!(tools::fetch_image(url).is_err(), "{url}");
        }
    }

    #[test]
    fn handshake_and_tool_listing() {
        let dir = std::env::temp_dir().join(format!("vs-mcp-test-{}", std::process::id()));
        let mut s = tools::Server::new(dir.clone());
        let init = call(
            &mut s,
            1,
            "initialize",
            json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "t", "version": "1" } }),
        );
        assert_eq!(init["protocolVersion"], "2025-06-18");
        assert!(handle(
            &mut s,
            &json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })
        )
        .is_none());
        let tools = call(&mut s, 2, "tools/list", json!({}));
        let names: Vec<&str> = tools["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        for n in [
            "create_project",
            "set_spec",
            "set_custom_machine",
            "edit_custom_machine",
            "render_view",
            "knowledge_search",
        ] {
            assert!(names.contains(&n), "missing {n}");
        }
        for gone in ["apply_spec", "use_preset", "machine_fields"] {
            assert!(!names.contains(&gone), "{gone} is a template path");
        }
        for t in tools["tools"].as_array().unwrap() {
            assert_eq!(t["inputSchema"]["type"], "object", "{}", t["name"]);
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn end_to_end_without_an_api_key() {
        let dir = std::env::temp_dir().join(format!("vs-mcp-e2e-{}", std::process::id()));
        let mut s = tools::Server::new(dir.clone());
        let c = |s: &mut tools::Server, name: &str, args: Value| {
            let r = call(
                s,
                9,
                "tools/call",
                json!({ "name": name, "arguments": args }),
            );
            assert_eq!(r["isError"], false, "{name}: {r}");
            r
        };
        // Excavator: Claude researched the spec itself and records it.
        c(
            &mut s,
            "create_project",
            json!({ "name": "Benchmark 20t", "class": "excavator", "make": "Acme", "model": "X20" }),
        );
        c(
            &mut s,
            "set_spec",
            json!({
                "project": "benchmark-20t", "class": "excavator", "notes": "standard boom",
                "values": [
                    { "key": "operating_weight", "value": 20.1, "source_url": "https://example.com/x20.pdf", "quote": "20 100 kg", "confidence": 1.0 },
                    { "key": "boom_length", "value": 5.7, "source_url": "https://example.com/x20.pdf", "quote": "Boom 5.7 m", "confidence": 1.0 },
                    { "key": "shoe_width", "value": 0.6, "source_url": "https://example.com/x20.pdf", "quote": "600 mm shoes", "confidence": 1.0 }
                ]
            }),
        );
        // No stock model: the excavator starts empty and is designed part by
        // part.
        let none = call(
            &mut s,
            10,
            "tools/call",
            json!({ "name": "get_machine", "arguments": { "project": "benchmark-20t" } }),
        );
        assert_eq!(none["isError"], true);
        c(
            &mut s,
            "set_custom_machine",
            json!({ "project": "benchmark-20t", "machine": {
                "materials": [{ "name": "paint", "color": [0.9, 0.7, 0.1] }],
                "parts": [{ "name": "car_body", "shape": { "type": "rounded_box", "size": [2.6, 2.0, 0.6], "radius": 0.04 }, "position": [0, 0, 0.7], "material": "paint" }]
            }}),
        );
        c(
            &mut s,
            "edit_custom_machine",
            json!({ "project": "benchmark-20t",
                "upsert_parts": [{ "name": "upper", "parent": "car_body", "shape": { "type": "rounded_box", "size": [2.4, 2.0, 0.8], "radius": 0.05 },
                    "position": [0, 0, 0.7], "material": "paint", "hinge": { "axis": [0, 0, 1], "min_deg": -180, "max_deg": 180 } }] }),
        );
        let m = c(&mut s, "get_machine", json!({ "project": "benchmark-20t" }));
        let m = m["content"][0]["text"].as_str().unwrap();
        assert!(m.contains("\"upper\"") && m.contains("\"car_body\""), "{m}");
        // Generic equipment without make or model.
        c(
            &mut s,
            "create_project",
            json!({ "name": "Pump skid", "class": "pump_system" }),
        );
        c(
            &mut s,
            "set_custom_machine",
            json!({ "project": "pump-skid", "machine": {
                "materials": [{ "name": "paint", "color": [0.1, 0.2, 0.6] }],
                "parts": [{ "name": "skid", "shape": { "type": "box", "size": [3.0, 1.2, 0.2] }, "position": [0, 0, 0.1], "material": "paint" }]
            }}),
        );
        // Hard rules: a floating part or two parts passing through each
        // other are refused; resting the part on the skid passes.
        let floating = call(
            &mut s,
            11,
            "tools/call",
            json!({ "name": "set_custom_machine", "arguments": { "project": "pump-skid", "machine": {
                "materials": [{ "name": "paint", "color": [0.1, 0.2, 0.6] }],
                "parts": [
                    { "name": "skid", "shape": { "type": "box", "size": [3.0, 1.2, 0.2] }, "position": [0, 0, 0.1], "material": "paint" },
                    { "name": "pump", "shape": { "type": "box", "size": [0.8, 0.6, 0.6] }, "position": [0, 0, 0.9], "material": "paint" }
                ]
            }}}),
        );
        assert_eq!(floating["isError"], true, "{floating}");
        assert!(floating["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("float"));
        let clipping = call(
            &mut s,
            12,
            "tools/call",
            json!({ "name": "set_custom_machine", "arguments": { "project": "pump-skid", "machine": {
                "materials": [{ "name": "paint", "color": [0.1, 0.2, 0.6] }],
                "parts": [
                    { "name": "skid", "shape": { "type": "box", "size": [3.0, 1.2, 0.2] }, "position": [0, 0, 0.1], "material": "paint" },
                    { "name": "pump", "shape": { "type": "box", "size": [0.8, 0.6, 0.6] }, "position": [0, 0, 0.35], "material": "paint" },
                    { "name": "motor", "shape": { "type": "box", "size": [0.8, 0.6, 0.6] }, "position": [0.5, 0, 0.5], "material": "paint" }
                ]
            }}}),
        );
        assert_eq!(clipping["isError"], true, "{clipping}");
        assert!(clipping["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("passes through"));
        c(
            &mut s,
            "set_custom_machine",
            json!({ "project": "pump-skid", "machine": {
                "materials": [{ "name": "paint", "color": [0.1, 0.2, 0.6] }],
                "parts": [
                    { "name": "skid", "shape": { "type": "box", "size": [3.0, 1.2, 0.2] }, "position": [0, 0, 0.1], "material": "paint" },
                    { "name": "pump", "shape": { "type": "box", "size": [0.8, 0.6, 0.6] }, "position": [0, 0, 0.5], "material": "paint" }
                ]
            }}),
        );
        // Branding never gets into names.
        let r = call(
            &mut s,
            10,
            "tools/call",
            json!({ "name": "set_custom_machine", "arguments": { "project": "benchmark-20t", "machine": {
                "materials": [{ "name": "Acme yellow", "color": [1, 0.8, 0] }],
                "parts": [{ "name": "body", "shape": { "type": "sphere", "radius": 1 }, "material": "Acme yellow" }]
            }}}),
        );
        assert_eq!(r["isError"], true);
        let k = c(
            &mut s,
            "knowledge_search",
            json!({ "query": "bucket cylinder linkage" }),
        );
        assert!(!k["content"][0]["text"].as_str().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }
}
