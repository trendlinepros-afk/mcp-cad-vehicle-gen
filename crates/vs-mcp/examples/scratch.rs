//! Design a machine through the MCP tools and save renders:
//! `cargo run --release -p vs-mcp --example scratch -- machine.json out_dir`.
use base64::Engine;
use serde_json::{json, Value};

fn call(s: &mut vs_mcp::tools::Server, name: &str, args: Value) -> Value {
    vs_mcp::handle(
        s,
        &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } }),
    )
    .unwrap()
    .unwrap()
}

fn main() {
    let mut a = std::env::args().skip(1);
    let machine: Value =
        serde_json::from_str(&std::fs::read_to_string(a.next().unwrap()).unwrap()).unwrap();
    let out = std::path::PathBuf::from(a.next().unwrap());
    std::fs::create_dir_all(&out).unwrap();
    let dir = std::env::temp_dir().join(format!("vs-scratch-{}", std::process::id()));
    let mut s = vs_mcp::tools::Server::new(dir.clone());
    call(
        &mut s,
        "create_project",
        json!({ "name": "Scratch", "class": "excavator" }),
    );
    let r = call(
        &mut s,
        "set_custom_machine",
        json!({ "project": "scratch", "machine": machine }),
    );
    println!(
        "{}",
        r["content"][0]["text"].as_str().unwrap_or(&r.to_string())
    );
    if r["isError"] == true {
        return;
    }
    for (name, yaw, pitch) in [
        ("three_quarter", 35.0, 20.0),
        ("side", 90.0, 5.0),
        ("front", 0.0, 10.0),
    ] {
        let r = call(
            &mut s,
            "render_view",
            json!({ "project": "scratch", "yaw_deg": yaw, "pitch_deg": pitch, "width": 960, "height": 600 }),
        );
        let data = r["content"][0]["data"].as_str().unwrap();
        let png = base64::engine::general_purpose::STANDARD
            .decode(data)
            .unwrap();
        std::fs::write(out.join(format!("{name}.png")), png).unwrap();
    }
    let _ = std::fs::remove_dir_all(dir);
}
