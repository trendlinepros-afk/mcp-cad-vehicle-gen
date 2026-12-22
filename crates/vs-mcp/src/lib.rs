//! Vehicle Studio's tool layer: the MCP server's tools, shared with the
//! app's chat box so Claude can do the same things over MCP (Claude Desktop,
//! Claude Code) or over the Claude API (in-app chat).

pub mod agent;
pub mod tools;

use serde_json::{json, Value};

pub const SUPPORTED: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

pub const INSTRUCTIONS: &str = "Vehicle Studio builds game-ready, photo-accurate 3D replicas of machines and equipment \
(excavators, dozers, loaders, trucks, generator sets, pump systems, compressors, and anything motorised), with all branding removed. \
The replica must be near-identical to the photos; only branding is removed. No visible part may pass through another.\n\
Workflow (model first, then texture):\n\
1. Reference: create_project (choose the class; make/model are optional). list_photos and get_photo to study the user's photos. \
If the make and model are known, research the real specifications with your web tools (manufacturer spec sheets first), record \
them with set_spec (each value with its source URL and verbatim quote), and add 5 to 10 clear photos of the real machine at varied \
angles with add_photo_url. Without a make and model, work from the photos and typical proportions (knowledge_* tools).\n\
2. Model: design every machine from scratch, part by part, from the photos and spec: set_custom_machine to lay it out, then \
edit_custom_machine to add and refine parts. There are no templates or stock models for any machine type, excavators included; \
nothing is imported. Take dimensions from the spec and proportions from the photos; build each real part with its real \
details (plates, gussets, lugs, pins, bosses, seams, hoses, lights, glass, interior), crawler tracks and hydraulic cylinders \
as components, and give every moving part its hinge. render_view at the photos' angles, compare, and iterate until they match.\n\
3. Texture: once the shape is right, get_texture and set_texture: sample each material's colour from the photos, set its finish, \
keep textures \"own\" (the default: the app's own patterns for fabric, leather, tread plate, cast iron, floor mat; nothing \
downloaded, which game packs require), and weather it (chips, rust, dust, mud, fade, streaks, overall condition) to match what the photos show. Then bake_textures \
and render to check. compare_photo puts each photo beside the model from the same angle: use it to match shape and finish.\n\
5. Export: export_model writes a .glb (hierarchy, joints, baked maps) for Unreal.\n\
6. Dirt Digger: to put the machine in the game, get_game_spec (a draft from the model and spec when there's none: check \
every estimate against the real machine), correct and save it with set_game_spec, run check_game_pack until it passes \
with no warnings, then export_pack. The game ages paint itself, so keep paint clean; never put dozers or dozer blades \
in a pack as the machine; no make, model, downloaded texture or web address may reach the files.\n\
4. Pins and chat: the user marks issues by dropping numbered pins and talks to you in the app's chat box. get_chat shows waiting \
messages and the pins they mention; get_pin shows a close-up of a pin. Write your plan with update_pin (status planned), make the \
change, render to check, mark it fixed, and reply with post_chat. You can drop pins yourself (add_pin) to point things out.\n\
HARD BUILD RULES (enforced on every save, bake and export; a model that breaks them is refused): \
(1) no clipping: no part may pass through another, at rest or anywhere in its range of motion; joint ranges stop where parts \
would meet, as real end stops and cylinder strokes do; the only allowed overlaps are real ones: a child's hinge pin through \
its parent, and declared contacts (pin through a lug or bearing, rod sliding in its barrel, meshing links or gears). \
This holds inside a single part too: no piece of a part may go in one side of another piece and out the other (a shaft out \
the top of its grip, a bracket through a panel, a rail through a post); pieces may only sink into what they are fixed to, \
short round pins may cross plates and lugs, and faces of different materials may not lie in the same plane (they flicker). \
(2) everything attaches: every piece must touch the machine, directly or through other pieces, the way the real part is \
fastened: lights on brackets, glass in its frame, steps on brackets, doors on hinge pins that reach the frame. check_rules \
shows where a model stands. Read knowledge_article \"components/designing-from-scratch\" and \
\"components/assembly-and-attachment-rules\" before building.\n\
Rules: never put brand names, logos or model numbers in part or material names; read knowledge_class / knowledge_search for how \
the machine really works (hinges, hydraulics, engines) and model every moving part so it can move.";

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
