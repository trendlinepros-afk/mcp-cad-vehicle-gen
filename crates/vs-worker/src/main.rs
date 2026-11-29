//! `vs-worker`: the app's geometry worker.
//!
//! Reads one JSON request per line on stdin and answers one JSON line per
//! request on stdout. Requests:
//!
//! - `{"id": 1, "op": "hello"}` → `{"id": 1, "kernel": "opencascade 7.8.1"}`
//! - `{"id": 2, "op": "build", "machine": {...}}` → `{"id": 2, "scene": {...}}`
//!
//! Failures come back as `{"id": n, "error": "..."}`. The app kills and
//! restarts the worker if it crashes or exceeds its time budget, so nothing
//! that happens in OpenCascade can take the app down.

use std::io::{self, BufRead, Write};

use serde::Deserialize;
use serde_json::json;
use vs_occt::OcctKernel;
use vs_parts::Machine;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Op {
    Hello,
    Build { machine: Machine },
}

#[derive(Deserialize)]
struct Request {
    id: u64,
    #[serde(flatten)]
    op: Op,
}

fn handle(line: &str) -> serde_json::Value {
    let req: Request = match serde_json::from_str(line) {
        Ok(r) => r,
        Err(e) => return json!({ "id": null, "error": format!("bad request: {e}") }),
    };
    match req.op {
        Op::Hello => {
            json!({ "id": req.id, "kernel": format!("opencascade {}", vs_occt::version()) })
        }
        Op::Build { machine } => match machine.build(&mut OcctKernel::new()) {
            Ok(scene) => json!({ "id": req.id, "scene": scene }),
            Err(e) => json!({ "id": req.id, "error": e.to_string() }),
        },
    }
}

fn main() {
    let stdin = io::stdin();
    let mut out = io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let reply = handle(&line);
        if serde_json::to_writer(&mut out, &reply).is_err()
            || writeln!(out).is_err()
            || out.flush().is_err()
        {
            break; // the app went away
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hello_and_build() {
        let r = handle(r#"{"id": 1, "op": "hello"}"#);
        assert!(r["kernel"].as_str().unwrap().starts_with("opencascade 7"));
        let r =
            handle(r#"{"id": 2, "op": "build", "machine": {"family": "excavator", "params": {}}}"#);
        assert_eq!(r["id"], 2);
        assert!(r["scene"]["nodes"].as_array().unwrap().len() > 5, "{r}");
    }

    #[test]
    fn errors_are_replies() {
        let r = handle(
            r#"{"id": 3, "op": "build", "machine": {"family": "excavator", "params": {"boom_length": 99}}}"#,
        );
        assert!(r["error"].as_str().unwrap().contains("boom_length"));
        assert!(handle("not json")["error"].is_string());
    }
}
