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
