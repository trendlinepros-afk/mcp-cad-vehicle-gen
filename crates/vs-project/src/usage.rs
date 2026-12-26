//! Claude API spend per project ("credit usage"), in USD at list prices.
//! Every API request the app makes for a project (spec research, the chat
//! box) is appended to `usage.json`.

use std::collections::BTreeMap;
use std::path::Path;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::{read_json, write_json, Result};

pub const USAGE_FILE: &str = "usage.json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UsageEntry {
    pub at: DateTime<Utc>,
    /// "research", "chat", ...
    pub source: String,
    /// The model that served the request.
    pub model: String,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_write_tokens: u64,
    pub cache_read_tokens: u64,
    pub web_searches: u64,
    pub usd: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Usage {
    #[serde(default)]
    pub entries: Vec<UsageEntry>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Summary {
    pub total_usd: f64,
    pub requests: usize,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub web_searches: u64,
    /// USD per source ("research", "chat").
    pub by_source: BTreeMap<String, f64>,
}

/// Spending limits the user set for this project (its own file, so writing
/// it never races with the spend log).
pub const LIMITS_FILE: &str = "spending.json";

/// Default limit for one chat message, USD at list prices.
pub const DEFAULT_CHAT_LIMIT_USD: f64 = 3.0;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Limits {
    #[serde(default)]
    chat_usd: Option<f64>,
}

/// The most Claude may spend answering one message in the app's chat (USD).
pub fn chat_limit(project: &Path) -> f64 {
    read_json::<Limits>(&project.join(LIMITS_FILE))
        .ok()
        .and_then(|l| l.chat_usd)
        .filter(|v| v.is_finite() && *v > 0.0)
        .unwrap_or(DEFAULT_CHAT_LIMIT_USD)
}

pub fn set_chat_limit(project: &Path, usd: f64) -> std::result::Result<f64, String> {
    if !(usd.is_finite() && usd > 0.0) {
        return Err("the chat limit must be a positive amount".into());
    }
    let limits = Limits {
        chat_usd: Some(usd),
    };
    write_json(&project.join(LIMITS_FILE), &limits).map_err(|e| e.to_string())?;
    Ok(usd)
}

pub fn load(project: &Path) -> Usage {
    read_json(&project.join(USAGE_FILE)).unwrap_or_default()
}

pub fn record(project: &Path, entry: UsageEntry) -> Result<()> {
    let mut u = load(project);
    u.entries.push(entry);
    write_json(&project.join(USAGE_FILE), &u)
}

pub fn summary(project: &Path) -> Summary {
    let u = load(project);
    let mut s = Summary::default();
    for e in &u.entries {
        s.total_usd += e.usd;
        s.requests += 1;
        s.input_tokens += e.input_tokens + e.cache_write_tokens + e.cache_read_tokens;
        s.output_tokens += e.output_tokens;
        s.web_searches += e.web_searches;
        *s.by_source.entry(e.source.clone()).or_insert(0.0) += e.usd;
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_limit_is_kept_and_checked() {
        let dir = std::env::temp_dir().join(format!("vs-limit-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(chat_limit(&dir), DEFAULT_CHAT_LIMIT_USD);
        assert_eq!(set_chat_limit(&dir, 0.5), Ok(0.5));
        assert_eq!(chat_limit(&dir), 0.5);
        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert!(set_chat_limit(&dir, bad).is_err());
        }
        assert_eq!(chat_limit(&dir), 0.5);
        std::fs::write(dir.join(LIMITS_FILE), r#"{"chat_usd":-4}"#).unwrap();
        assert_eq!(chat_limit(&dir), DEFAULT_CHAT_LIMIT_USD);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn sums_entries_by_source() {
        let dir = std::env::temp_dir().join(format!("vs-usage-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        for (src, usd) in [("research", 0.5), ("chat", 0.25), ("chat", 0.25)] {
            record(
                &dir,
                UsageEntry {
                    at: Utc::now(),
                    source: src.into(),
                    model: "m".into(),
                    input_tokens: 10,
                    output_tokens: 5,
                    cache_write_tokens: 0,
                    cache_read_tokens: 0,
                    web_searches: 0,
                    usd,
                },
            )
            .unwrap();
        }
        let s = summary(&dir);
        assert_eq!(s.requests, 3);
        assert!((s.total_usd - 1.0).abs() < 1e-9);
        assert!((s.by_source["chat"] - 0.5).abs() < 1e-9);
        let _ = std::fs::remove_dir_all(dir);
    }
}
