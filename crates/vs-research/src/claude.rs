//! The Messages API call that does the research: Claude Opus 5.5 with the
//! server-side web search and web fetch tools, reporting through a strict
//! `report_spec` tool so the result comes back as typed data.

use serde_json::{json, Value};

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
         - When you are done, call `report_spec` exactly once.\n\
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
        "name": "report_spec",
        "description": "Report the researched specification. Call once, at the end.",
        "strict": true,
        "input_schema": {
            "type": "object",
            "additionalProperties": false,
            "required": ["class", "notes", "values", "extras", "reference_images"],
            "properties": {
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

/// Research a machine. Takes minutes: Claude searches and reads several pages.
pub async fn research(
    api_key: &str,
    req: &ResearchRequest,
    model: &str,
    on_usage: &mut (dyn FnMut(vs_project::usage::UsageEntry) + Send),
) -> Result<MachineSpec, String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(900))
        .build()
        .map_err(|e| e.to_string())?;
    let ask = format!(
        "Machine: {} {}{}{}.\nFind its specifications and report them.",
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
    );
    let mut messages = vec![json!({ "role": "user", "content": ask })];
    let tools = json!([
        { "type": "web_search_20260209", "name": "web_search", "max_uses": 12 },
        { "type": "web_fetch_20260209", "name": "web_fetch", "max_uses": 14 },
        report_tool(),
    ]);
    let mut nudged = false;
    for _round in 0..8 {
        let body = json!({
            "model": model,
            "max_tokens": 16000,
            "thinking": { "type": "adaptive" },
            "output_config": { "effort": "high" },
            "fallbacks": "default",
            // Automatic caching: each round re-reads the growing conversation
            // (fetched pages, renders) at the cache-read price, not in full.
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
        on_usage(crate::cost::entry(&v, model, "research"));
        let content = v["content"].clone();
        if let Some(input) = content
            .as_array()
            .into_iter()
            .flatten()
            .find(|b| b["type"] == "tool_use" && b["name"] == "report_spec")
            .map(|b| b["input"].clone())
        {
            return parse_report(req, &input);
        }
        match v["stop_reason"].as_str().unwrap_or("") {
            // The server-side search loop paused: resend to let it continue.
            "pause_turn" => messages.push(json!({ "role": "assistant", "content": content })),
            "refusal" => return Err("Claude declined this request".into()),
            "max_tokens" => return Err("research ran out of output space before reporting".into()),
            _ if !nudged => {
                nudged = true;
                messages.push(json!({ "role": "assistant", "content": content }));
                messages.push(json!({ "role": "user", "content": "Call report_spec now with everything you found." }));
            }
            other => {
                return Err(format!(
                    "research ended without a report (stop reason `{other}`)"
                ))
            }
        }
    }
    Err("research did not finish".into())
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
        assert!(system_prompt().contains("report_spec"));
    }
}
