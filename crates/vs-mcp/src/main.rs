//! `vehicle-studio-mcp`: Model Context Protocol server over stdio.
//!
//! Claude Desktop or Claude Code start this process and call its tools. It
//! works on the same project folders as the app, so the app shows Claude's
//! changes live. No Claude API key is needed: in this mode Claude itself
//! does the research (with its own web tools) and writes the results here.

use std::io::{self, BufRead, Write};

use serde_json::{json, Value};
use vs_mcp::{jobs::Desk, tools};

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

fn main() {
    let mut server = Desk::new(tools::projects_root());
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
        match server.handle(&msg) {
            Some(Ok(result)) => reply(&mut out, &id, result),
            Some(Err((code, m))) => error(&mut out, &id, code, &m),
            None => {}
        }
    }
    // The client has gone: a bake or export under way still gets written.
    server.finish();
}
