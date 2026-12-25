//! Print the anchors of an excavator-front piece:
//! `cargo run --release -p vs-parts --example arm_anchors -- '{"kind":"boom","length":2.4}'`.
fn main() {
    let arg = std::env::args().nth(1).expect("a detail as JSON");
    let d: vs_parts::generators::Detail = serde_json::from_str(&arg).expect("a detail");
    d.check().expect("valid sizes");
    let a = vs_parts::pieces_arm::anchors(&d).expect("an excavator-front piece");
    let map: serde_json::Map<String, serde_json::Value> = a
        .into_iter()
        .map(|(k, v)| (k.to_string(), serde_json::json!(v)))
        .collect();
    println!("{}", serde_json::Value::Object(map));
}
