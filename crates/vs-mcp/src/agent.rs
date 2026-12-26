//! The app's chat box over the Claude API: the same tools as the MCP
//! server, driven by a tool-use loop. Reads the conversation from the
//! project's chat.json, answers what's waiting, and posts the reply there.

use std::path::Path;

use serde_json::{json, Value};
use vs_project::chat::{self, ChatMessage, Role};
use vs_project::pins::Pin;
use vs_project::Project;

use crate::tools::Server;

/// Tools the chat assistant doesn't need: it works on the open project
/// and its reply is posted for it.
const HIDDEN: &[&str] = &["list_projects", "create_project", "get_chat", "post_chat"];
const MAX_ROUNDS: usize = 40;
/// Older screenshots are dropped from the request to keep it small.
const KEEP_IMAGES: usize = 4;
/// Screenshots the user pasted (newest first) kept in a request.
const KEEP_SHOTS: usize = 8;

fn pin_line(p: &Pin) -> String {
    format!(
        "#{} on `{}` ({:?}): {}{}",
        p.number,
        p.part,
        p.status,
        p.note,
        if p.plan.is_empty() {
            String::new()
        } else {
            format!(" | plan: {}", p.plan)
        }
    )
}

fn system(project: &Project, pins: &[Pin]) -> String {
    let m = &project.meta;
    let photos = vs_project::photos::list(&project.path).len();
    let has_model = project.path.join(vs_project::MACHINE_FILE).is_file();
    let textured = project.path.join(vs_project::TEXTURE_FILE).is_file();
    let pins_text = if pins.is_empty() {
        "none".to_string()
    } else {
        pins.iter().map(pin_line).collect::<Vec<_>>().join("\n")
    };
    format!(
        "{}\n\nYou are the assistant in Vehicle Studio's chat box. The open project is at `{}`: pass exactly \
that path as `project` to every tool. Project: \"{}\", class {:?}, make {:?}, model {:?} (make and model are for \
research only, never for names). {photos} reference photos; model built: {has_model}; textured: {textured}.\n\
Pins on the machine:\n{pins_text}\n\
The app shows your changes live. Look before you change things (get_pin, get_photo, render_view), and render to \
check after. Reply briefly and concretely: what you changed, what you found, what the user should check. \
Refer to pins as #number.",
        crate::INSTRUCTIONS,
        project.path.display(),
        m.name,
        m.machine_class,
        m.make,
        m.model,
    )
}

/// The chat as API messages: alternating roles, starting with the user,
/// with the pins each user message mentions spelled out and its pasted
/// screenshots attached as images.
fn history(msgs: &[ChatMessage], pins: &[Pin], project: &Path) -> Vec<Value> {
    use base64::Engine;
    let mut out: Vec<(Role, Vec<Value>)> = Vec::new();
    for m in msgs.iter().rev().take(30).rev() {
        let mut text = m.text.clone();
        if m.role == Role::User && !m.pins.is_empty() {
            let lines: Vec<String> = m
                .pins
                .iter()
                .filter_map(|n| pins.iter().find(|p| p.number == *n))
                .map(pin_line)
                .collect();
            if !lines.is_empty() {
                text.push_str(&format!("\n\n[Pins referred to]\n{}", lines.join("\n")));
            }
        }
        let mut blocks = Vec::new();
        if !text.trim().is_empty() {
            blocks.push(json!({ "type": "text", "text": text }));
        }
        for name in &m.images {
            match chat::read_image(project, name) {
                Ok((bytes, mime)) => blocks.push(json!({ "type": "image", "source": {
                    "type": "base64", "media_type": mime,
                    "data": base64::engine::general_purpose::STANDARD.encode(&bytes) } })),
                Err(_) => blocks.push(json!({ "type": "text", "text": "[screenshot missing]" })),
            }
        }
        if blocks.is_empty() {
            continue;
        }
        match out.last_mut() {
            Some((r, b)) if *r == m.role => b.extend(blocks),
            _ => out.push((m.role, blocks)),
        }
    }
    while out.first().is_some_and(|(r, _)| *r == Role::Assistant) {
        out.remove(0);
    }
    out.into_iter()
        .map(|(r, b)| {
            json!({ "role": if r == Role::User { "user" } else { "assistant" }, "content": b })
        })
        .collect()
}

fn tool_defs() -> Vec<Value> {
    let mut v: Vec<Value> = crate::tools::list()
        .into_iter()
        .filter(|t| !HIDDEN.contains(&t["name"].as_str().unwrap_or("")))
        .map(|t| {
            json!({
                "name": t["name"], "description": t["description"], "input_schema": t["inputSchema"],
            })
        })
        .collect();
    v.push(json!({ "type": "web_search_20260209", "name": "web_search", "max_uses": 10 }));
    v.push(json!({ "type": "web_fetch_20260209", "name": "web_fetch", "max_uses": 10 }));
    if let Some(last) = v.last_mut() {
        last["cache_control"] = json!({ "type": "ephemeral" });
    }
    v
}

/// A few words on what a tool call is about, for the activity log.
fn summarize(name: &str, args: &Value) -> String {
    let names = |key: &str| -> Vec<String> {
        args[key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|x| x["name"].as_str().or(x.as_str()).map(str::to_owned))
            .collect()
    };
    let list = |v: Vec<String>| {
        if v.len() > 6 {
            format!("{} and {} more", v[..6].join(", "), v.len() - 6)
        } else {
            v.join(", ")
        }
    };
    let s = match name {
        "set_custom_machine" => format!(
            "{} parts",
            args["machine"]["parts"]
                .as_array()
                .map(|a| a.len())
                .unwrap_or(0)
        ),
        "edit_custom_machine" => {
            let mut bits = Vec::new();
            for (key, verb) in [
                ("upsert_parts", "parts"),
                ("upsert_tracks", "tracks"),
                ("upsert_cylinders", "cylinders"),
                ("upsert_hoses", "hoses"),
                ("remove", "remove"),
            ] {
                let n = names(key);
                if !n.is_empty() {
                    bits.push(format!("{verb} {}", list(n)));
                }
            }
            bits.join("; ")
        }
        "render_view" | "compare_photo" => {
            let mut s = args["photo"]
                .as_str()
                .map(|p| format!("{p} "))
                .unwrap_or_default();
            if let Some(y) = args["yaw_deg"].as_f64() {
                s.push_str(&format!("yaw {y:.0}"));
            }
            s
        }
        "get_photo" => args["name"].as_str().unwrap_or("").to_owned(),
        "knowledge_article" => args["id"].as_str().unwrap_or("").to_owned(),
        "knowledge_search" => args["query"].as_str().unwrap_or("").to_owned(),
        _ => String::new(),
    };
    if s.trim().is_empty() {
        String::new()
    } else {
        format!(" ({})", s.trim())
    }
}

/// MCP content blocks to API tool_result content.
fn to_api_content(blocks: Vec<Value>) -> Vec<Value> {
    blocks
        .into_iter()
        .map(|b| match b["type"].as_str() {
            Some("image") => json!({ "type": "image", "source": {
                "type": "base64", "media_type": b["mimeType"], "data": b["data"] } }),
            _ => json!({ "type": "text", "text": b["text"].as_str().unwrap_or("") }),
        })
        .collect()
}

/// Replace all but the newest `KEEP_IMAGES` renders (tool results) and
/// `KEEP_SHOTS` pasted screenshots with a note.
fn trim_images(messages: &mut [Value]) {
    let (mut seen, mut shots) = (0, 0);
    for m in messages.iter_mut().rev() {
        // get_mut, never m["..."] on a mutable Value: indexing inserts a
        // null key, which the API rejects as an extra input.
        let Some(blocks) = m.get_mut("content").and_then(|c| c.as_array_mut()) else {
            continue;
        };
        for b in blocks.iter_mut().rev() {
            // Screenshots pasted into the chat sit at the top level; they're
            // counted apart from renders, so a run's renders never push out
            // what the user pasted.
            if b["type"] == "image" {
                shots += 1;
                if shots > KEEP_SHOTS {
                    *b = json!({ "type": "text", "text": "[older image omitted]" });
                }
                continue;
            }
            let Some(inner) = b.get_mut("content").and_then(|c| c.as_array_mut()) else {
                continue;
            };
            for c in inner.iter_mut().rev() {
                if c["type"] == "image" {
                    seen += 1;
                    if seen > KEEP_IMAGES {
                        *c = json!({ "type": "text", "text": "[older image omitted]" });
                    }
                }
            }
        }
    }
}

/// What the chat says when a message reaches its spending limit.
fn limit_note(limit_usd: f64, spent_usd: f64) -> String {
    format!(
        "I stopped here because this message reached its ${limit_usd:.2} spending limit (about \
${spent_usd:.2} spent on your Claude API key). Everything saved so far is kept. Send \"carry on\" to \
continue with a new ${limit_usd:.2}, or change the limit under the chat box first."
    )
}

/// Answer the chat's waiting messages, spending no more than the project's
/// chat limit per call (checked before each request). `progress` hears about each step
/// ("render_view", ...). Returns the posted reply.
pub fn respond(
    api_key: &str,
    model: &str,
    server: &mut Server,
    project_path: &Path,
    progress: &mut dyn FnMut(&str),
) -> Result<ChatMessage, String> {
    let project = Project::open(project_path).map_err(|e| e.to_string())?;
    let convo = chat::load(project_path);
    if convo.unanswered().is_empty() {
        return Err("nothing waiting for a reply".into());
    }
    let pins = vs_project::pins::load(project_path).pins;
    let mut messages = history(&convo.messages, &pins, project_path);
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(900))
        .build()
        .map_err(|e| e.to_string())?;
    let tools = tool_defs();
    let system = json!([{ "type": "text", "text": system(&project, &pins), "cache_control": { "type": "ephemeral" } }]);
    let previous_author = std::mem::replace(&mut server.author, "claude (chat)".into());
    // Mark the run so it can be resumed if the app closes before it ends.
    use vs_project::runs::{self, RunKind};
    let request = convo
        .unanswered()
        .iter()
        .map(|m| m.text.clone())
        .collect::<Vec<_>>()
        .join("\n");
    let _ = runs::start(project_path, RunKind::Chat, &request);
    let mut budget = vs_research::budget::Budget::new(vs_project::usage::chat_limit(project_path));
    let result = (|| {
        let mut reply = String::new();
        for _ in 0..MAX_ROUNDS {
            if budget.next_would_exceed() {
                let note = limit_note(budget.limit_usd, budget.spent_usd);
                reply = if reply.trim().is_empty() {
                    note
                } else {
                    format!("{}\n\n{note}", reply.trim_end())
                };
                break;
            }
            trim_images(&mut messages);
            let body = json!({
                "model": model,
                "max_tokens": 16000,
                "thinking": { "type": "adaptive" },
                "output_config": { "effort": "high" },
                "fallbacks": "default",
                // Automatic caching: each round re-reads the growing conversation
                // (fetched pages, renders) at the cache-read price, not in full.
                "cache_control": { "type": "ephemeral" },
                "system": system,
                "tools": tools,
                "messages": messages,
            });
            progress("thinking");
            let resp = client
                .post(vs_research::claude::API)
                .header("x-api-key", api_key)
                .header("anthropic-version", vs_research::claude::VERSION)
                .header("anthropic-beta", vs_research::claude::BETA)
                .json(&body)
                .send()
                .map_err(|e| format!("network error: {e}"))?;
            let status = resp.status();
            let v: Value = resp.json().map_err(|e| format!("bad response: {e}"))?;
            if !status.is_success() {
                let msg = v["error"]["message"].as_str().unwrap_or("unknown error");
                return Err(match status.as_u16() {
                    401 => "the Claude API key was rejected; check it in settings".to_string(),
                    429 => format!("rate limited by the Claude API: {msg}"),
                    _ => format!("Claude API error {status}: {msg}"),
                });
            }
            // Credit usage for this project.
            let used = vs_research::cost::entry(&v, model, "chat");
            budget.add(used.usd);
            let _ = vs_project::usage::record(project_path, used);
            let content = v["content"].as_array().cloned().unwrap_or_default();
            // Claude's notes between steps go in the activity log.
            for b in &content {
                if b["type"] == "text" {
                    if let Some(note) = b["text"].as_str().map(str::trim).filter(|s| !s.is_empty())
                    {
                        if content.iter().any(|c| c["type"] == "tool_use") {
                            let _ =
                                runs::step(project_path, RunKind::Chat, &format!("note: {note}"));
                        }
                    }
                }
                if b["type"] == "server_tool_use" {
                    let q = b["input"]["query"]
                        .as_str()
                        .or(b["input"]["url"].as_str())
                        .unwrap_or("");
                    let _ = runs::step(
                        project_path,
                        RunKind::Chat,
                        &format!("{}: {q}", b["name"].as_str().unwrap_or("web")),
                    );
                }
            }
            for b in &content {
                if b["type"] == "text" {
                    if let Some(t) = b["text"].as_str() {
                        reply = t.to_owned();
                    }
                }
            }
            messages.push(json!({ "role": "assistant", "content": content }));
            let calls: Vec<&Value> = content.iter().filter(|b| b["type"] == "tool_use").collect();
            if !calls.is_empty() {
                let mut results = Vec::new();
                for c in calls {
                    let name = c["name"].as_str().unwrap_or("");
                    progress(name);
                    let mut args = c["input"].clone();
                    // The assistant works on the open project only.
                    if args.get("project").is_some() {
                        args["project"] = json!(project_path.display().to_string());
                    }
                    let r = match server.call(name, &args) {
                        Ok(blocks) => {
                            let first = blocks
                                .iter()
                                .find_map(|b| b["text"].as_str())
                                .unwrap_or("done")
                                .lines()
                                .next()
                                .unwrap_or("")
                                .to_owned();
                            let _ = runs::step(
                                project_path,
                                RunKind::Chat,
                                &format!("{name}{}: {first}", summarize(name, &args)),
                            );
                            json!({ "type": "tool_result", "tool_use_id": c["id"], "content": to_api_content(blocks) })
                        }
                        Err(e) => {
                            let line = e.lines().next().unwrap_or("").to_owned();
                            let _ = runs::step(
                                project_path,
                                RunKind::Chat,
                                &format!("{name}{} failed: {line}", summarize(name, &args)),
                            );
                            json!({ "type": "tool_result", "tool_use_id": c["id"], "content": e, "is_error": true })
                        }
                    };
                    results.push(r);
                }
                messages.push(json!({ "role": "user", "content": results }));
                continue;
            }
            match v["stop_reason"].as_str().unwrap_or("") {
                "pause_turn" => continue,
                "refusal" => return Err("Claude declined this request".into()),
                _ => break,
            }
        }
        if reply.trim().is_empty() {
            reply = "Done.".into();
        }
        Ok(reply)
    })();
    server.author = previous_author;
    // The run ended (even with an error): nothing left to resume. The reply
    // is saved first, so a power cut never loses it.
    let posted = result.and_then(|reply| {
        chat::post(
            project_path,
            Role::Assistant,
            &reply,
            vec![],
            "claude (chat)",
        )
        .map_err(|e| e.to_string())
    });
    runs::finish(project_path, RunKind::Chat);
    posted
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(role: Role, text: &str, pins: Vec<u32>) -> ChatMessage {
        ChatMessage {
            id: String::new(),
            role,
            text: text.into(),
            pins,
            images: Vec::new(),
            author: String::new(),
            at: chrono::Utc::now(),
        }
    }

    #[test]
    fn history_alternates_and_spells_out_pins() {
        let pin: Pin = serde_json::from_value(json!({
            "id": "a", "number": 2, "part": "boom", "local": [0,0,0], "world": [0,0,0], "normal": [0,0,1],
            "note": "weld seam missing", "author": "user", "created": "2026-01-01T00:00:00Z", "updated": "2026-01-01T00:00:00Z"
        }))
        .unwrap();
        let h = history(
            &[
                msg(Role::Assistant, "hello", vec![]),
                msg(Role::User, "look at #2", vec![2]),
                msg(Role::User, "and the bucket", vec![]),
            ],
            &[pin],
            std::path::Path::new("."),
        );
        assert_eq!(h.len(), 1);
        assert_eq!(h[0]["role"], "user");
        let t = h[0]["content"][0]["text"].as_str().unwrap().to_owned()
            + h[0]["content"][1]["text"].as_str().unwrap();
        assert!(t.contains("weld seam missing") && t.contains("and the bucket"));
    }

    #[test]
    fn a_message_over_its_limit_stops_before_spending() {
        let root = std::env::temp_dir().join(format!("vs-chat-limit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let p = Project::create(&root, "Limit", vs_project::MachineClass::Truck).unwrap();
        // Less than any request is assumed to cost: no request may be made
        // (this test has no key and no network).
        vs_project::usage::set_chat_limit(&p.path, 0.01).unwrap();
        chat::post(&p.path, Role::User, "build it", vec![], "user").unwrap();
        let mut server = Server::new(root.clone());
        let reply = respond("no-key", "m", &mut server, &p.path, &mut |step| {
            panic!("made a request: {step}")
        })
        .unwrap();
        assert!(
            reply.text.contains("$0.01 spending limit"),
            "{}",
            reply.text
        );
        assert!(vs_project::usage::load(&p.path).entries.is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn tools_are_api_shaped() {
        let defs = tool_defs();
        assert!(defs.iter().any(|d| d["name"] == "get_pin"));
        assert!(!defs.iter().any(|d| d["name"] == "post_chat"));
        for d in defs.iter().filter(|d| d.get("type").is_none()) {
            assert_eq!(d["input_schema"]["type"], "object");
        }
    }

    #[test]
    fn trimming_adds_no_fields_to_blocks() {
        let mut msgs = vec![
            json!({ "role": "user", "content": [{ "type": "text", "text": "build it" }] }),
            json!({ "role": "assistant", "content": [{ "type": "text", "text": "ok" }, { "type": "tool_use", "id": "t", "name": "x", "input": {} }] }),
            json!({ "role": "user", "content": "plain" }),
        ];
        let before = msgs.clone();
        trim_images(&mut msgs);
        assert_eq!(msgs, before);
    }

    #[test]
    fn renders_never_push_out_pasted_screenshots() {
        let img = json!({ "type": "image", "source": {} });
        let mut msgs = vec![json!({ "role": "user", "content": vec![img.clone(); 10] })];
        msgs.extend((0..6).map(|_| json!({ "role": "user", "content": [{ "type": "tool_result", "content": [img.clone()] }] })));
        trim_images(&mut msgs);
        let shots = msgs[0]["content"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|b| b["type"] == "image")
            .count();
        assert_eq!(shots, KEEP_SHOTS);
    }

    #[test]
    fn old_images_are_trimmed() {
        let img = json!({ "type": "image", "source": {} });
        let mut msgs: Vec<Value> = (0..6)
            .map(|_| json!({ "role": "user", "content": [{ "type": "tool_result", "content": [img.clone()] }] }))
            .collect();
        trim_images(&mut msgs);
        let kept = msgs
            .iter()
            .filter(|m| m["content"][0]["content"][0]["type"] == "image")
            .count();
        assert_eq!(kept, KEEP_IMAGES);
    }
}
