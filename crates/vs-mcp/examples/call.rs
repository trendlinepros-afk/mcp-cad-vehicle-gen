//! One MCP tool call from the command line, for testing the tools the way
//! an AI client uses them, with nothing but the tools:
//! `call <projects_dir> --list` prints the server's instructions and tools;
//! `call <projects_dir> <tool> '<json arguments>'` (or `@file.json`) calls one.
//! Pictures in the answer are written to <projects_dir>/_pictures and
//! their paths printed. Every call is appended to <projects_dir>/_calls.jsonl
//! (tool, ok, seconds, answer size, first line of a refusal).
use base64::Engine;
use serde_json::{json, Value};
use std::io::Write;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&a[0]);
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = vs_mcp::tools::Server::new(dir.clone());
    let rpc = |s: &mut vs_mcp::tools::Server, method: &str, params: Value| {
        vs_mcp::handle(
            s,
            &json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }),
        )
        .unwrap()
        .unwrap()
    };
    if a[1] == "--list" {
        let init = rpc(&mut s, "initialize", json!({}));
        println!("{}\n", init["instructions"].as_str().unwrap_or(""));
        for t in rpc(&mut s, "tools/list", json!({}))["tools"]
            .as_array()
            .unwrap()
        {
            println!(
                "## {}\n{}\narguments: {}\n",
                t["name"].as_str().unwrap(),
                t["description"].as_str().unwrap_or(""),
                t["inputSchema"]
            );
        }
        return;
    }
    let raw = a.get(2).cloned().unwrap_or("{}".into());
    let raw = match raw.strip_prefix('@') {
        Some(f) => std::fs::read_to_string(f).unwrap(),
        None => raw,
    };
    let args: Value = match serde_json::from_str(&raw) {
        Ok(v) => v,
        Err(e) => {
            println!("The arguments are not valid JSON: {e}");
            return;
        }
    };
    let t = std::time::Instant::now();
    let r = rpc(
        &mut s,
        "tools/call",
        json!({ "name": a[1], "arguments": args }),
    );
    let secs = t.elapsed().as_secs_f32();
    let ok = r["isError"] != true;
    let pics = dir.join("_pictures");
    std::fs::create_dir_all(&pics).unwrap();
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis();
    let mut first = String::new();
    for (i, c) in r["content"].as_array().unwrap().iter().enumerate() {
        if let Some(d) = c["data"].as_str() {
            let ext = if c["mimeType"] == "image/jpeg" {
                "jpg"
            } else {
                "png"
            };
            let f = pics.join(format!("{stamp}_{i}.{ext}"));
            std::fs::write(
                &f,
                base64::engine::general_purpose::STANDARD.decode(d).unwrap(),
            )
            .unwrap();
            println!("[picture: {}]", f.display());
        } else if let Some(text) = c["text"].as_str() {
            if first.is_empty() {
                first = text
                    .lines()
                    .next()
                    .unwrap_or("")
                    .chars()
                    .take(300)
                    .collect();
            }
            println!("{text}");
        }
    }
    if !ok {
        println!("(the tool refused this call)");
    }
    let mut log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("_calls.jsonl"))
        .unwrap();
    writeln!(
        log,
        "{}",
        json!({ "tool": a[1], "ok": ok, "seconds": secs, "bytes": serde_json::to_string(&r).unwrap().len(),
                "arguments_bytes": raw.len(), "refusal": if ok { Value::Null } else { json!(first) } })
    )
    .unwrap();
}
