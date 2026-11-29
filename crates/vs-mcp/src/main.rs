//! `vehicle-studio-mcp`: Model Context Protocol server over stdio.
//!
//! Claude Desktop or Claude Code start this process and call its tools. It
//! works on the same project folders as the app, so the app shows Claude's
//! changes live. No Claude API key is needed: in this mode Claude itself
//! does the research (with its own web tools) and writes the results here.

mod tools;

use std::io::{self, BufRead, Write};

use serde_json::{json, Value};

const SUPPORTED: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

pub const INSTRUCTIONS: &str = "Vehicle Studio builds game-ready, photo-accurate 3D replicas of machines and equipment \
(excavators, dozers, loaders, trucks, generator sets, pump systems, compressors, and anything motorised), with all branding removed.\n\
Workflow:\n\
1. create_project (choose the class; make/model are optional). Add the user's photos with add_photo.\n\
2. Study the photos. If the make and model are known, research the real specifications with your web tools (manufacturer \
spec sheets first) and record them with set_spec, giving each value's source URL and verbatim quote. Without a make and \
model, work from the photos and typical proportions (knowledge_* tools).\n\
3. Excavators: apply_spec, then refine with set_machine_params. Other equipment: compose it with set_custom_machine from \
CAD parts, using the spec's dimensions and the photos.\n\
4. render_view at the photos' viewing angles, compare with the photos, and iterate until they match.\n\
5. Pins: the user marks issues by dropping numbered pins on the machine. When they mention a pin or an issue, \
list_pins, then get_pin to see a close-up; write your fix plan with update_pin (status planned), make the change, \
render to check, and mark it fixed. You can drop pins yourself (add_pin) to point things out.\n\
Rules: never put brand names, logos or model numbers in part or material names; read knowledge_class / knowledge_search \
for how the machine really works (hinges, hydraulics, engines) and model every moving part so it can move.";

fn reply(out: &mut impl Write, id: &Value, result: Value) {
    let msg = json!({ "jsonrpc": "2.0", "id": id, "result": result });
    let _ = writeln!(out, "{msg}");
    let _ = out.flush();
}

fn error(out: &mut impl Write, id: &Value, code: i64, message: &str) {
    let msg = json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } });
    let _ = writeln!(out, "{msg}");
    let _ = out.flush();
}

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

fn main() {
    let mut server = tools::Server::new(tools::projects_root());
    let stdin = io::stdin();
    let mut out = io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let msg: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(e) => {
                error(&mut out, &Value::Null, -32700, &format!("parse error: {e}"));
                continue;
            }
        };
        let id = msg.get("id").cloned().unwrap_or(Value::Null);
        match handle(&mut server, &msg) {
            Some(Ok(result)) => reply(&mut out, &id, result),
            Some(Err((code, m))) => error(&mut out, &id, code, &m),
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            "apply_spec",
            "set_custom_machine",
            "render_view",
            "knowledge_search",
        ] {
            assert!(names.contains(&n), "missing {n}");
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
        let applied = c(&mut s, "apply_spec", json!({ "project": "benchmark-20t" }));
        assert!(applied["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("boom_length"));
        c(
            &mut s,
            "set_machine_params",
            json!({ "project": "benchmark-20t", "params": { "stick_length": 2.9 } }),
        );
        let m = c(&mut s, "get_machine", json!({ "project": "benchmark-20t" }));
        assert!(m["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("\"stick_length\": 2.9"));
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
