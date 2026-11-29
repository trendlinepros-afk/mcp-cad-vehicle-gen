//! What a Claude API request cost, from its `usage` block, at list prices
//! (USD). Unknown models are priced as the app's default model.

use serde_json::Value;
use vs_project::usage::UsageEntry;

/// (input, output, cache read) USD per million tokens.
pub fn prices(model: &str) -> (f64, f64, f64) {
    let m = model.to_lowercase();
    if m.contains("fable-5-2") || m.contains("mythos-5-2") {
        (8.0, 40.0, 0.20)
    } else if m.contains("fable-5-1") || m.contains("mythos-5-1") {
        (10.0, 50.0, 0.25)
    } else if m.contains("fable-5") || m.contains("mythos-5") {
        (10.0, 50.0, 1.0)
    } else if m.contains("opus-5-5") {
        (4.0, 20.0, 0.20)
    } else if m.contains("opus-5") || m.contains("opus-4") {
        (5.0, 25.0, 0.50)
    } else if m.contains("sonnet-5-5") {
        (2.0, 10.0, 0.10)
    } else if m.contains("sonnet") {
        (2.0, 10.0, 0.20)
    } else if m.contains("haiku-5-5") {
        (0.10, 0.50, 0.01)
    } else {
        (4.0, 20.0, 0.20)
    }
}

/// Web search: USD per search.
pub const WEB_SEARCH_USD: f64 = 10.0 / 1000.0;

/// Turn one API response into a usage entry.
pub fn entry(response: &Value, requested_model: &str, source: &str) -> UsageEntry {
    let u = &response["usage"];
    let n = |v: &Value| v.as_u64().unwrap_or(0);
    let model = response["model"]
        .as_str()
        .unwrap_or(requested_model)
        .to_owned();
    let (pin, pout, pread) = prices(&model);
    let input = n(&u["input_tokens"]);
    let output = n(&u["output_tokens"]);
    let read = n(&u["cache_read_input_tokens"]);
    let write = n(&u["cache_creation_input_tokens"]);
    // 1-hour cache writes cost 2x input, 5-minute 1.25x.
    let w1h = n(&u["cache_creation"]["ephemeral_1h_input_tokens"]).min(write);
    let w5m = write - w1h;
    let searches = n(&u["server_tool_use"]["web_search_requests"]);
    let usd = (input as f64 * pin
        + output as f64 * pout
        + read as f64 * pread
        + w5m as f64 * pin * 1.25
        + w1h as f64 * pin * 2.0)
        / 1e6
        + searches as f64 * WEB_SEARCH_USD;
    UsageEntry {
        at: chrono::Utc::now(),
        source: source.into(),
        model,
        input_tokens: input,
        output_tokens: output,
        cache_write_tokens: write,
        cache_read_tokens: read,
        web_searches: searches,
        usd,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn prices_a_response() {
        let r = json!({
            "model": "claude-opus-5-5",
            "usage": {
                "input_tokens": 1_000_000, "output_tokens": 100_000,
                "cache_read_input_tokens": 1_000_000, "cache_creation_input_tokens": 0,
                "server_tool_use": { "web_search_requests": 3 }
            }
        });
        let e = entry(&r, "claude-opus-5-5", "research");
        // 4 + 2 + 0.2 + 0.03
        assert!((e.usd - 6.23).abs() < 1e-9, "{}", e.usd);
        assert_eq!(e.web_searches, 3);
    }
}
