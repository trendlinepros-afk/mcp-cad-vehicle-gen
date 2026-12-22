//! The Messages API call that does the research: Claude Opus 5.5 with the
//! server-side web search and web fetch tools, reporting through a strict
//! `record_findings` tool so results come back as typed data as they are found.
//! Each run has a spending limit and ends once the needed values are in
//! (budget.rs); what it found and read is kept in the project (memory.rs).

use serde_json::{json, Value};

use std::path::Path;

use crate::budget::{self, Budget, StopReason};
use crate::memory::{self, ResearchMemory};
use crate::{MachineSpec, ResearchRequest, SpecValue, SPEC_KEYS};

pub const DEFAULT_MODEL: &str = "claude-opus-5-5";
pub const API: &str = "https://api.anthropic.com/v1/messages";
pub const VERSION: &str = "2026-10-21";
// Server-side refusal fallback, routed by the API ("default").
pub const BETA: &str = "server-side-fallback-2026-07-01";

fn system_prompt() -> String {
    format!(
        "You research heavy-machinery specifications for a 3D modelling tool that builds exact replicas of real machines.\n\
         Find the machine's real dimensions from the manufacturer's spec sheet or brochure first (PDFs are best); use \
         dealer, rental or auction spec pages only for values the manufacturer doesn't publish, and give those lower confidence.\n\
         Rules:\n\
         - Every value needs the URL it came from and the exact text or table cell it was read from.\n\
         - Convert to the units listed (metres for lengths, tonnes for weight). Convert ft/in and lb carefully.\n\
         - If several configurations exist (boom, stick, shoe or counterweight options), use the standard configuration \
           unless the variant says otherwise, and say which one you used in `notes`.\n\
         - Never guess or estimate. Leave out anything you could not find. You may derive a value only by simple \
           arithmetic from published values; then quote both inputs and set confidence at most 0.6.\n\
         - Report values with a standard key below in `values`. Put anything else useful for modelling (enclosure door sizes, \
           radiator or flange dimensions, hose sizes, skid or trailer dimensions) in `extras` with a short snake_case key \
           and its unit.\n\
         - Also find 5 to 10 photographs of this exact model (or the closest series) to build the 3D replica from. \
           Cover different angles: front-left and front-right 3/4, both sides, rear, a high or top view, and close-ups of \
           the working end (bucket, blade or attachment), cab and undercarriage or wheels, plus at least two of the \
           operator's cab interior (seat, joysticks and consoles, display screen, floor) when the machine has a cab. \
           Prefer real photos over renders \
           or line drawings, large images (800 px or more), and pictures where the whole machine is visible. Give the direct \
           image file URL (as found in the fetched page, e.g. ending .jpg, .png or .webp, or an image CDN link), the page it \
           is on, and its viewing angle. Never invent URLs.\n\
         - Call `record_findings` as you go: after each page that gave you values or photos, record them right \
           away (only what is new). The run ends by itself once the core values are in, so record photos as soon as you \
           see them. Don't fetch a page or repeat a search listed as already done. Set `done` when nothing more is to be \
           found.\n\
         Keys and units:\n{}",
        SPEC_KEYS
            .iter()
            .map(|(k, u, d)| format!("  {k} [{u}]: {d}"))
            .collect::<Vec<_>>()
            .join("\n")
    )
}

fn report_tool() -> Value {
    let keys: Vec<&str> = SPEC_KEYS.iter().map(|k| k.0).collect();
    json!({
        "name": "record_findings",
        "description": "Record values and photos found so far (only new ones). Call after each useful page; set done when there is nothing more to find.",
        "strict": true,
        "input_schema": {
            "type": "object",
            "additionalProperties": false,
            "required": ["class", "notes", "values", "extras", "reference_images", "done"],
            "properties": {
                "done": { "type": "boolean" },
                "class": {
                    "type": "string",
                    "enum": ["excavator", "compact_excavator", "wheeled_excavator", "dozer", "wheel_loader",
                             "backhoe_loader", "skid_steer", "motor_grader", "scraper", "articulated_hauler",
                             "haul_truck", "telehandler", "crane", "generator_set", "pump_system", "compressor",
                             "light_tower", "other"]
                },
                "notes": { "type": "string" },
                "values": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "additionalProperties": false,
                        "required": ["key", "value", "unit", "source_url", "quote", "confidence"],
                        "properties": {
                            "key": { "type": "string", "enum": keys },
                            "value": { "type": "number" },
                            "unit": { "type": "string" },
                            "source_url": { "type": "string" },
                            "quote": { "type": "string" },
                            "confidence": { "type": "number" }
                        }
                    }
                },
                "reference_images": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "additionalProperties": false,
                        "required": ["image_url", "page_url", "view", "caption"],
                        "properties": {
                            "image_url": { "type": "string" },
                            "page_url": { "type": "string" },
                            "view": { "type": "string" },
                            "caption": { "type": "string" }
                        }
                    }
                },
                "extras": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "additionalProperties": false,
                        "required": ["key", "value", "unit", "source_url", "quote", "confidence"],
                        "properties": {
                            "key": { "type": "string" },
                            "value": { "type": "number" },
                            "unit": { "type": "string" },
                            "source_url": { "type": "string" },
                            "quote": { "type": "string" },
                            "confidence": { "type": "number" }
                        }
                    }
                }
            }
        }
    })
}

/// Where a run stands, for the app's status line.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Progress {
    pub spent_usd: f64,
    pub limit_usd: f64,
    /// Needed values found (with a source) and how many are needed.
    pub found: usize,
    pub needed: usize,
}

/// A finished run: the spec as found (kept even when the run stopped
/// early), why it ended and what it cost.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub spec: MachineSpec,
    pub stop: StopReason,
    pub spent_usd: f64,
    pub limit_usd: f64,
}

/// Rounds (API requests) one run may take; the budget usually ends it first.
const MAX_ROUNDS: usize = 30;

/// Once one request's input (fresh, cached and cache-written tokens) passes
/// this, the conversation restarts from what was found: the pages read so
/// far are dropped instead of being re-read on every request.
const CONTEXT_RESTART_TOKENS: u64 = 150_000;

/// Most tokens one fetched page may add to the conversation.
const FETCH_MAX_CONTENT_TOKENS: u64 = 25_000;

fn opening(req: &ResearchRequest, memory: &ResearchMemory, needed: &[&str]) -> String {
    let brief = memory.brief(needed);
    format!(
        "Machine: {} {}{}{}.\nFind its specifications and record them with record_findings.\n\
         The values this run needs most: {}.{}",
        req.make,
        req.model,
        req.variant
            .as_deref()
            .map(|v| format!(" ({v})"))
            .unwrap_or_default(),
        req.class
            .as_deref()
            .map(|c| format!(", a {c}"))
            .unwrap_or_default(),
        needed.join(", "),
        if brief.is_empty() {
            String::new()
        } else {
            format!("\n\nFrom earlier research of this machine:\n{brief}")
        }
    )
}

fn progress(budget: &Budget, memory: &ResearchMemory, needed: &[&str]) -> Progress {
    Progress {
        spent_usd: budget.spent_usd,
        limit_usd: budget.limit_usd,
        found: needed.len() - budget::missing_keys(memory, needed).len(),
        needed: needed.len(),
    }
}

/// Take in one `record_findings` call. Returns whether Claude said it is done.
fn record(memory: &mut ResearchMemory, req: &ResearchRequest, input: &Value) -> bool {
    if let Ok(found) = parse_report(req, input) {
        memory.merge_values(found.values);
        memory.merge_extras(found.extras);
        memory.merge_images(found.reference_images);
        if found.class != "other" || memory.class.is_none() {
            memory.class = Some(found.class);
        }
        if !found.notes.trim().is_empty() {
            memory.notes = found.notes;
        }
    }
    input["done"].as_bool().unwrap_or(false)
}

/// Research a machine. Takes minutes: Claude searches and reads several
/// pages. What it finds is kept in the project's `research.json` as it
/// arrives, so a run that stops early (limit, error) loses nothing and the
/// next run carries on from there.
pub async fn research(
    api_key: &str,
    project: &Path,
    req: &ResearchRequest,
    model: &str,
    on_usage: &mut (dyn FnMut(vs_project::usage::UsageEntry) + Send),
    on_progress: &mut (dyn FnMut(&Progress) + Send),
) -> Result<Outcome, String> {
    let mut memory = memory::load(project).for_request(req);
    let mut budget = Budget::new(memory.budget_usd);
    let needed = budget::needed_keys(memory.class.as_deref().or(req.class.as_deref()));
    let started_complete = budget::missing_keys(&memory, &needed).is_empty();
    let finish = |memory: &mut ResearchMemory, budget: &Budget, stop: StopReason| {
        memory.last_run = Some(memory::RunRecord {
            at: chrono::Utc::now(),
            spent_usd: budget.spent_usd,
            limit_usd: budget.limit_usd,
            stop,
        });
        let _ = memory::save(project, memory);
        Outcome {
            spec: memory.to_spec(req),
            stop,
            spent_usd: budget.spent_usd,
            limit_usd: budget.limit_usd,
        }
    };
    on_progress(&progress(&budget, &memory, &needed));
    if budget::should_stop(&memory, &needed, started_complete) {
        return Ok(finish(&mut memory, &budget, StopReason::AlreadyComplete));
    }
    memory::save(project, &memory)?;

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(900))
        .build()
        .map_err(|e| e.to_string())?;
    let mut messages = vec![json!({ "role": "user", "content": opening(req, &memory, &needed) })];
    let tools = json!([
        { "type": "web_search_20260209", "name": "web_search", "max_uses": 6 },
        { "type": "web_fetch_20260209", "name": "web_fetch", "max_uses": 6,
          "max_content_tokens": FETCH_MAX_CONTENT_TOKENS },
        report_tool(),
    ]);
    let mut nudged = false;
    let mut recorded_this_run = false;
    for _round in 0..MAX_ROUNDS {
        if budget.next_would_exceed() {
            return Ok(finish(&mut memory, &budget, StopReason::Budget));
        }
        let body = json!({
            "model": model,
            "max_tokens": 16000,
            "thinking": { "type": "adaptive" },
            "output_config": { "effort": "high" },
            "fallbacks": "default",
            // Automatic caching: each round re-reads the growing conversation
            // (fetched pages) at the cache-read price, not in full.
            "cache_control": { "type": "ephemeral" },
            "system": system_prompt(),
            "tools": tools,
            "messages": messages,
        });
        let resp = client
            .post(API)
            .header("x-api-key", api_key)
            .header("anthropic-version", VERSION)
            .header("anthropic-beta", BETA)
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("network error: {e}"))?;
        let status = resp.status();
        let v: Value = resp
            .json()
            .await
            .map_err(|e| format!("bad response: {e}"))?;
        if !status.is_success() {
            let msg = v["error"]["message"].as_str().unwrap_or("unknown error");
            return Err(match status.as_u16() {
                401 => "the Claude API key was rejected; check it in settings".into(),
                429 => format!("rate limited by the Claude API: {msg}"),
                _ => format!("Claude API error {status}: {msg}"),
            });
        }
        let usage = crate::cost::entry(&v, model, "research");
        let context_tokens =
            usage.input_tokens + usage.cache_read_tokens + usage.cache_write_tokens;
        budget.add(usage.usd);
        on_usage(usage);

        let content = v["content"].clone();
        memory.note_reads(&content);
        let calls: Vec<Value> = content
            .as_array()
            .into_iter()
            .flatten()
            .filter(|b| b["type"] == "tool_use" && b["name"] == "record_findings")
            .cloned()
            .collect();
        let mut done = false;
        for c in &calls {
            done |= record(&mut memory, req, &c["input"]);
            recorded_this_run = true;
        }
        memory::save(project, &memory)?;
        on_progress(&progress(&budget, &memory, &needed));

        if done {
            return Ok(finish(&mut memory, &budget, StopReason::Done));
        }
        if budget::should_stop(&memory, &needed, started_complete) {
            return Ok(finish(&mut memory, &budget, StopReason::AllFound));
        }
        match v["stop_reason"].as_str().unwrap_or("") {
            "refusal" => return Err("Claude declined this request".into()),
            "tool_use" if !calls.is_empty() => {
                let missing = budget::missing_keys(&memory, &needed);
                let reply = if missing.is_empty() {
                    "Recorded. All needed values are in; record any photos you have and set done."
                        .into()
                } else {
                    format!("Recorded. Still needed: {}.", missing.join(", "))
                };
                messages.push(json!({ "role": "assistant", "content": content }));
                messages.push(
                    json!({ "role": "user", "content": calls.iter().map(|c| json!({
                    "type": "tool_result", "tool_use_id": c["id"], "content": reply,
                })).collect::<Vec<_>>() }),
                );
            }
            // The server-side search loop paused: resend to let it continue.
            "pause_turn" => messages.push(json!({ "role": "assistant", "content": content })),
            "max_tokens" if !recorded_this_run => {
                return Err("research ran out of output space before recording anything".into())
            }
            _ if !nudged && !recorded_this_run => {
                nudged = true;
                messages.push(json!({ "role": "assistant", "content": content }));
                messages.push(json!({ "role": "user", "content": "Call record_findings now with everything you found, and set done." }));
            }
            // Ended its turn after recording: nothing more to find.
            _ => return Ok(finish(&mut memory, &budget, StopReason::Done)),
        }
        // Cap context growth: start over from the findings, without the
        // pages read so far. Safe only at a turn boundary (no pause).
        if context_tokens > CONTEXT_RESTART_TOKENS && v["stop_reason"] != "pause_turn" {
            messages = vec![json!({ "role": "user", "content": opening(req, &memory, &needed) })];
            budget.conversation_restarted();
        }
    }
    Ok(finish(&mut memory, &budget, StopReason::Rounds))
}

pub(crate) fn parse_report(req: &ResearchRequest, input: &Value) -> Result<MachineSpec, String> {
    let values: Vec<SpecValue> = serde_json::from_value(input["values"].clone())
        .map_err(|e| format!("malformed report: {e}"))?;
    let values = values
        .into_iter()
        .filter(|v| v.value.is_finite() && v.value > 0.0 && crate::unit_of(&v.key).is_some())
        .map(|mut v| {
            v.confidence = v.confidence.clamp(0.0, 1.0);
            v.unit = crate::unit_of(&v.key).unwrap_or("").to_owned();
            v
        })
        .collect();
    let extras: Vec<SpecValue> =
        serde_json::from_value(input["extras"].clone()).unwrap_or_default();
    let extras = extras
        .into_iter()
        .filter(|v| v.value.is_finite() && !v.key.trim().is_empty())
        .map(|mut v| {
            v.confidence = v.confidence.clamp(0.0, 1.0);
            v
        })
        .collect();
    Ok(MachineSpec {
        make: req.make.clone(),
        model: req.model.clone(),
        variant: req.variant.clone(),
        class: input["class"].as_str().unwrap_or("other").to_owned(),
        values,
        extras,
        notes: input["notes"].as_str().unwrap_or("").to_owned(),
        reference_images: serde_json::from_value(input["reference_images"].clone())
            .unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_parsing_cleans_values() {
        let req = ResearchRequest {
            make: "Acme".into(),
            model: "X20".into(),
            ..Default::default()
        };
        let input = json!({
            "class": "excavator",
            "notes": "standard boom",
            "values": [
                { "key": "boom_length", "value": 5.7, "unit": "m", "source_url": "https://x", "quote": "Boom 5700 mm", "confidence": 1.0 },
                { "key": "stick_length", "value": -1.0, "unit": "m", "source_url": "https://x", "quote": "?", "confidence": 1.0 },
                { "key": "track_gauge", "value": 2.38, "unit": "mm?", "source_url": "https://x", "quote": "Gauge 2380 mm", "confidence": 3.0 }
            ],
            "extras": [
                { "key": "radiator_core_width", "value": 1.1, "unit": "m", "source_url": "https://x", "quote": "core 1100 mm", "confidence": 0.9 }
            ]
        });
        let spec = parse_report(&req, &input).unwrap();
        assert_eq!(spec.values.len(), 2);
        assert_eq!(spec.get("boom_length"), Some(5.7));
        let gauge = &spec.values[1];
        assert_eq!(gauge.unit, "m");
        assert_eq!(gauge.confidence, 1.0);
        assert_eq!(spec.extras.len(), 1);
    }

    #[test]
    fn tool_schema_lists_every_key() {
        let t = report_tool();
        let keys = t["input_schema"]["properties"]["values"]["items"]["properties"]["key"]["enum"]
            .as_array()
            .unwrap()
            .len();
        assert_eq!(keys, SPEC_KEYS.len());
        assert!(system_prompt().contains("record_findings"));
    }
}
