//! Build a machine through the MCP tools, as Claude does, and export it as
//! a Dirt Digger pack:
//! `cargo run --release -p vs-mcp --example accept -- machine.json game.json out_dir [class]`.
//! Prints each tool's answer; writes the pack, its side folder and renders
//! into out_dir.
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

fn text(r: &Value) -> String {
    r["content"][0]["text"].as_str().unwrap_or("").to_string()
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let machine: Value = serde_json::from_str(&std::fs::read_to_string(&a[0]).unwrap()).unwrap();
    let game: Value = serde_json::from_str(&std::fs::read_to_string(&a[1]).unwrap()).unwrap();
    let out = std::path::PathBuf::from(&a[2]);
    let class = a.get(3).cloned().unwrap_or("excavator".into());
    std::fs::create_dir_all(&out).unwrap();
    let dir = std::env::temp_dir().join(format!("vs-accept-{}", std::process::id()));
    let mut s = vs_mcp::tools::Server::new(dir.clone());
    let name = game["name"].as_str().unwrap_or("Machine").to_string();
    let (_, r) = call(
        &mut s,
        "create_project",
        json!({ "name": name, "class": class }),
    );
    let project = text(&r)
        .lines()
        .find_map(|l| l.split('`').nth(1).map(str::to_owned))
        .unwrap_or_else(|| vs_project::slugify(&name));
    let project = if dir.join(&project).is_dir() {
        project
    } else {
        vs_project::slugify(&name)
    };
    let t = std::time::Instant::now();
    let (ok, r) = call(
        &mut s,
        "set_custom_machine",
        json!({ "project": project, "machine": machine }),
    );
    println!(
        "== set_custom_machine ({:.1}s) ok={ok}\n{}",
        t.elapsed().as_secs_f32(),
        text(&r)
    );
    if !ok {
        return;
    }
    let (ok, r) = call(
        &mut s,
        "set_game_spec",
        json!({ "project": project, "game": game, "replace": true }),
    );
    println!("== set_game_spec ok={ok}\n{}", text(&r));
    let (_, r) = call(&mut s, "check_game_pack", json!({ "project": project }));
    println!("== check_game_pack\n{}", text(&r));
    let (ok, r) = call(
        &mut s,
        "export_pack",
        json!({ "project": project, "textured": std::env::var("VS_TEXTURED").is_ok() }),
    );
    println!("== export_pack ok={ok}\n{}", text(&r));
    let (ok, r) = call(&mut s, "picture_set", json!({ "project": project }));
    println!(
        "== picture_set ok={ok}: {}",
        r["content"]
            .as_array()
            .map(|c| c
                .iter()
                .filter_map(|x| x["text"].as_str())
                .collect::<Vec<_>>()
                .join(", "))
            .unwrap_or_default()
    );
    // Copy the pack out (and the pictures).
    let exports = dir.join(&project).join("exports");
    if let Ok(rd) = std::fs::read_dir(&exports) {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().is_some_and(|x| x == "zip") {
                std::fs::copy(&p, out.join(p.file_name().unwrap())).unwrap();
            } else if p.is_dir() {
                let to = out.join(p.file_name().unwrap());
                std::fs::create_dir_all(&to).unwrap();
                for f in std::fs::read_dir(&p).unwrap().flatten() {
                    if f.path().is_dir() {
                        let sub = to.join(f.file_name());
                        std::fs::create_dir_all(&sub).unwrap();
                        for g in std::fs::read_dir(f.path()).unwrap().flatten() {
                            std::fs::copy(g.path(), sub.join(g.file_name())).unwrap();
                        }
                    } else {
                        std::fs::copy(f.path(), to.join(f.file_name())).unwrap();
                    }
                }
            }
        }
    }
    for (view, yaw, pitch, show) in [
        ("collision", 35.0, 30.0, "collision"),
        ("three_quarter", 35.0, 18.0, "model"),
        ("side", 90.0, 4.0, "model"),
        ("rear", 215.0, 18.0, "model"),
        ("front", 0.0, 8.0, "model"),
    ] {
        let (_, r) = call(
            &mut s,
            "render_view",
            json!({ "project": project, "yaw_deg": yaw, "pitch_deg": pitch, "width": 1280, "height": 800, "show": show }),
        );
        if show == "collision" {
            println!("== collision view: {}", r["content"][1]["text"]);
        }
        if let Some(d) = r["content"][0]["data"].as_str() {
            std::fs::write(
                out.join(format!("{view}.png")),
                base64::engine::general_purpose::STANDARD.decode(d).unwrap(),
            )
            .unwrap();
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}
