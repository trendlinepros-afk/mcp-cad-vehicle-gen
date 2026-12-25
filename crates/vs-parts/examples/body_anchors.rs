//! Print a body piece's anchors and triangle counts:
//! `cargo run --release -p vs-parts --example body_anchors -- '{"kind":"house_shell"}'`.
use vs_parts::generators::{expand, Detail};

fn main() {
    let a = std::env::args().nth(1).expect("detail json");
    let d: Detail = serde_json::from_str(&a).expect("a detail");
    let parts = expand(&d).expect("valid settings");
    let tris: usize = parts.iter().map(|(_, m)| m.triangle_count()).sum();
    let roles: Vec<String> = parts
        .iter()
        .map(|(r, m)| format!("{r} {}", m.triangle_count()))
        .collect();
    let an: serde_json::Map<String, serde_json::Value> = vs_parts::pieces_body::anchors(&d)
        .unwrap_or_default()
        .into_iter()
        .map(|(n, p)| (n.to_string(), serde_json::json!(p)))
        .collect();
    println!(
        "{}",
        serde_json::json!({ "triangles": tris, "roles": roles, "anchors": an })
    );
}
