//! Render a custom machine (or one part's worth of it) to PNGs:
//! `cargo run --release -p vs-mcp --example shot -- machine.json out_prefix '[{"yaw_deg":35,"pitch_deg":18}, ...]'`.
//! Each view is the arguments of `render_view` (yaw_deg, pitch_deg, zoom,
//! target, distance, eye, fov_deg, pose, width, height). Prints the rule
//! report from saving the machine; writes out_prefix_<n>.jpg.
use base64::Engine;
use serde_json::{json, Value};

fn call(s: &mut vs_mcp::tools::Server, name: &str, args: Value) -> (bool, Value) {
    let r = vs_mcp::handle(
        s,
        &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } }),
    )
    .unwrap()
    .unwrap();
    (r["isError"] != true, r)
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let machine: Value = serde_json::from_str(&std::fs::read_to_string(&a[0]).unwrap()).unwrap();
    let views: Vec<Value> = a
        .get(2)
        .map(|v| serde_json::from_str(v).unwrap())
        .unwrap_or_else(|| vec![json!({ "yaw_deg": 35, "pitch_deg": 18 })]);
    let dir = std::env::temp_dir().join(format!("vs-shot-{}", std::process::id()));
    let mut s = vs_mcp::tools::Server::new(dir.clone());
    call(
        &mut s,
        "create_project",
        json!({ "name": "shot", "class": "other" }),
    );
    let (ok, r) = call(
        &mut s,
        "set_custom_machine",
        json!({ "project": "shot", "machine": machine }),
    );
    println!(
        "ok={ok}\n{}",
        r["content"][0]["text"].as_str().unwrap_or("")
    );
    if !ok {
        // Look at it anyway (this viewer only): the file a save would write.
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            let f = e.path().join("machine.json");
            if e.path().join("project.json").exists() {
                let m = json!({ "family": "custom", "params": machine });
                std::fs::write(f, m.to_string()).unwrap();
            }
        }
    }
    if ok && std::env::var("VS_REVIEW").is_ok() {
        // The review loop's pictures, as an AI gets them, with the time
        // and size of the answer.
        let t = std::time::Instant::now();
        let (_, r) = call(&mut s, "review_machine", json!({ "project": "shot" }));
        let size = serde_json::to_string(&r).unwrap().len();
        let mut name = String::new();
        for c in r["content"].as_array().unwrap() {
            if let Some(d) = c["data"].as_str() {
                std::fs::write(
                    format!("{}_{name}.jpg", a[1]),
                    base64::engine::general_purpose::STANDARD.decode(d).unwrap(),
                )
                .unwrap();
            } else {
                name = c["text"].as_str().unwrap_or("").to_string();
            }
        }
        println!(
            "review_machine: {:.1}s, {size} bytes\n{name}",
            t.elapsed().as_secs_f32()
        );
    } else {
        for (i, v) in views.iter().enumerate() {
            let mut args = v.clone();
            args["project"] = json!("shot");
            if args.get("width").is_none() {
                args["width"] = json!(1600);
                args["height"] = json!(1000);
            }
            let (_, r) = call(&mut s, "render_view", args);
            match r["content"][0]["data"].as_str() {
                Some(d) => std::fs::write(
                    format!("{}_{i}.jpg", a[1]),
                    base64::engine::general_purpose::STANDARD.decode(d).unwrap(),
                )
                .unwrap(),
                None => println!("view {i}: {}", r["content"][0]["text"]),
            }
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}
