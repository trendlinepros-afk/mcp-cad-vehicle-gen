//! What research has found and read so far, kept in the project's
//! `research.json` so a later run doesn't pay to read it again.
//!
//! The research runs on the API's server-side web search and fetch, so the
//! app never sees the fetches themselves and can't serve pages from a local
//! cache. Instead it keeps the conversation's results: every value found
//! (with its source URL and quote), the photos, the URLs fetched and the
//! queries searched. A later run starts from these, and is told which values
//! are still missing and which pages were already read.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::budget::{self, StopReason};
use crate::{MachineSpec, ReferenceImage, ResearchRequest, SpecValue};

pub const RESEARCH_FILE: &str = "research.json";

/// How one run ended, for the app.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunRecord {
    pub at: chrono::DateTime<chrono::Utc>,
    pub spent_usd: f64,
    pub limit_usd: f64,
    pub stop: StopReason,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResearchMemory {
    /// Spending limit for one research run, USD.
    #[serde(default = "default_limit")]
    pub budget_usd: f64,
    /// The make, model and variant the findings are for. Findings for
    /// another machine are dropped when a run starts.
    #[serde(default)]
    pub machine: String,
    #[serde(default)]
    pub class: Option<String>,
    /// Best value per standard key.
    #[serde(default)]
    pub values: Vec<SpecValue>,
    #[serde(default)]
    pub extras: Vec<SpecValue>,
    #[serde(default)]
    pub reference_images: Vec<ReferenceImage>,
    #[serde(default)]
    pub notes: String,
    /// Pages already fetched.
    #[serde(default)]
    pub read_urls: Vec<String>,
    /// Web searches already made.
    #[serde(default)]
    pub searches: Vec<String>,
    #[serde(default)]
    pub last_run: Option<RunRecord>,
}

fn default_limit() -> f64 {
    budget::DEFAULT_LIMIT_USD
}

impl Default for ResearchMemory {
    fn default() -> Self {
        ResearchMemory {
            budget_usd: default_limit(),
            machine: String::new(),
            class: None,
            values: Vec::new(),
            extras: Vec::new(),
            reference_images: Vec::new(),
            notes: String::new(),
            read_urls: Vec::new(),
            searches: Vec::new(),
            last_run: None,
        }
    }
}

pub fn path(project: &Path) -> PathBuf {
    project.join(RESEARCH_FILE)
}

/// The project's research memory (defaults when there is none or it is
/// unreadable).
pub fn load(project: &Path) -> ResearchMemory {
    vs_project::read_json(&path(project)).unwrap_or_default()
}

pub fn save(project: &Path, memory: &ResearchMemory) -> Result<(), String> {
    vs_project::write_json(&path(project), memory).map_err(|e| e.to_string())
}

/// Set the project's spending limit per research run.
pub fn set_budget(project: &Path, usd: f64) -> Result<ResearchMemory, String> {
    if !(usd.is_finite() && usd > 0.0) {
        return Err("the research limit must be a positive amount".into());
    }
    let mut m = load(project);
    m.budget_usd = usd;
    save(project, &m)?;
    Ok(m)
}

/// Identifies the machine findings belong to.
pub fn machine_key(req: &ResearchRequest) -> String {
    format!(
        "{}|{}|{}",
        req.make.trim().to_lowercase(),
        req.model.trim().to_lowercase(),
        req.variant.as_deref().unwrap_or("").trim().to_lowercase()
    )
}

fn sourced(v: &SpecValue) -> bool {
    !v.source_url.trim().is_empty() && !v.quote.trim().is_empty()
}

fn merge_by_key(into: &mut Vec<SpecValue>, new: Vec<SpecValue>) -> usize {
    let mut changed = 0;
    for v in new {
        match into.iter_mut().find(|o| o.key == v.key) {
            Some(old) => {
                // A sourced value beats an unsourced one; then confidence.
                let better = (sourced(&v), v.confidence) > (sourced(old), old.confidence);
                if better {
                    *old = v;
                    changed += 1;
                }
            }
            None => {
                into.push(v);
                changed += 1;
            }
        }
    }
    changed
}

fn push_unique(list: &mut Vec<String>, item: &str) {
    let item = item.trim();
    if !item.is_empty() && !list.iter().any(|x| x == item) {
        list.push(item.to_owned());
    }
}

impl ResearchMemory {
    /// Ready for a run on `req`: findings for a different machine are
    /// dropped (the limit is kept).
    pub fn for_request(mut self, req: &ResearchRequest) -> Self {
        let key = machine_key(req);
        if self.machine != key {
            self = ResearchMemory {
                budget_usd: self.budget_usd,
                machine: key,
                ..Default::default()
            };
        }
        self
    }

    /// Whether `key` has a value with a source URL and a quote.
    pub fn has_sourced(&self, key: &str) -> bool {
        self.values.iter().any(|v| v.key == key && sourced(v))
    }

    /// Keep the best value per key. Returns how many changed.
    pub fn merge_values(&mut self, values: Vec<SpecValue>) -> usize {
        merge_by_key(&mut self.values, values)
    }

    pub fn merge_extras(&mut self, extras: Vec<SpecValue>) -> usize {
        merge_by_key(&mut self.extras, extras)
    }

    pub fn merge_images(&mut self, images: Vec<ReferenceImage>) -> usize {
        let mut n = 0;
        for img in images {
            if img.image_url.trim().is_empty()
                || self
                    .reference_images
                    .iter()
                    .any(|o| o.image_url == img.image_url)
            {
                continue;
            }
            self.reference_images.push(img);
            n += 1;
        }
        n
    }

    /// Note the pages fetched and searches made in a response's content
    /// (the server-side tool calls), so later runs skip them.
    pub fn note_reads(&mut self, content: &Value) {
        for b in content.as_array().into_iter().flatten() {
            if b["type"] != "server_tool_use" {
                continue;
            }
            match b["name"].as_str() {
                Some("web_fetch") => {
                    if let Some(url) = b["input"]["url"].as_str() {
                        push_unique(&mut self.read_urls, url);
                    }
                }
                Some("web_search") => {
                    if let Some(q) = b["input"]["query"].as_str() {
                        push_unique(&mut self.searches, q);
                    }
                }
                _ => {}
            }
        }
    }

    /// The spec as found so far.
    pub fn to_spec(&self, req: &ResearchRequest) -> MachineSpec {
        MachineSpec {
            make: req.make.clone(),
            model: req.model.clone(),
            variant: req.variant.clone(),
            class: self
                .class
                .clone()
                .or_else(|| req.class.clone())
                .unwrap_or_else(|| "other".into()),
            values: self.values.clone(),
            extras: self.extras.clone(),
            notes: self.notes.clone(),
            reference_images: self.reference_images.clone(),
        }
    }

    /// What an earlier run left, for the opening message: values found,
    /// values still missing, pages read and searches made.
    pub fn brief(&self, needed: &[&str]) -> String {
        let mut s = String::new();
        if !self.values.is_empty() || !self.extras.is_empty() {
            s.push_str(
                "Already found (recorded; don't look these up again unless a needed value has no official source):\n",
            );
            for v in self.values.iter().chain(&self.extras) {
                s.push_str(&format!(
                    "  {} = {} {} ({})\n",
                    v.key, v.value, v.unit, v.source_url
                ));
            }
        }
        let missing = budget::missing_keys(self, needed);
        if !missing.is_empty() {
            s.push_str(&format!(
                "Still needed: {}. Look for these first.\n",
                missing.join(", ")
            ));
        }
        if !self.reference_images.is_empty() {
            s.push_str(&format!(
                "Photos already recorded: {}.\n",
                self.reference_images.len()
            ));
        }
        if !self.read_urls.is_empty() {
            s.push_str("Pages already read (don't fetch these again):\n");
            for u in &self.read_urls {
                s.push_str(&format!("  {u}\n"));
            }
        }
        if !self.searches.is_empty() {
            s.push_str("Searches already made (don't repeat them):\n");
            for q in &self.searches {
                s.push_str(&format!("  {q}\n"));
            }
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn req(model: &str) -> ResearchRequest {
        ResearchRequest {
            make: "Acme".into(),
            model: model.into(),
            class: Some("excavator".into()),
            ..Default::default()
        }
    }

    fn value(key: &str, v: f64, url: &str, confidence: f64) -> SpecValue {
        SpecValue {
            key: key.into(),
            value: v,
            unit: "m".into(),
            source_url: url.into(),
            quote: "quote".into(),
            confidence,
        }
    }

    #[test]
    fn findings_and_reads_survive_a_reload() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path();
        let mut m = load(p).for_request(&req("X20"));
        assert_eq!(m.budget_usd, budget::DEFAULT_LIMIT_USD);
        m.merge_values(vec![value("boom_length", 5.7, "https://a/spec.pdf", 1.0)]);
        m.note_reads(&json!([
            { "type": "server_tool_use", "name": "web_search", "input": { "query": "acme x20 spec sheet" } },
            { "type": "server_tool_use", "name": "web_fetch", "input": { "url": "https://a/spec.pdf" } },
            { "type": "server_tool_use", "name": "web_fetch", "input": { "url": "https://a/spec.pdf" } },
            { "type": "web_fetch_tool_result", "content": {} },
            { "type": "text", "text": "reading" }
        ]));
        save(p, &m).unwrap();

        let again = load(p).for_request(&req("X20"));
        assert_eq!(again.read_urls, vec!["https://a/spec.pdf"]);
        assert_eq!(again.searches, vec!["acme x20 spec sheet"]);
        assert!(again.has_sourced("boom_length"));
        let brief = again.brief(&budget::needed_keys(Some("excavator")));
        assert!(brief.contains("boom_length = 5.7"));
        assert!(brief.contains("(don't fetch these again):\n  https://a/spec.pdf"));
        assert!(brief.contains("Still needed: overall_length"));
        assert!(!brief.contains("Still needed: boom_length"));
        assert!(brief.contains("acme x20 spec sheet"));
    }

    #[test]
    fn another_machine_starts_fresh_but_keeps_the_limit() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path();
        let mut m = set_budget(p, 1.5).unwrap().for_request(&req("X20"));
        m.merge_values(vec![value("boom_length", 5.7, "https://a", 1.0)]);
        m.read_urls.push("https://a".into());
        save(p, &m).unwrap();
        let other = load(p).for_request(&req("X30"));
        assert!(other.values.is_empty() && other.read_urls.is_empty());
        assert_eq!(other.budget_usd, 1.5);
        assert!(set_budget(p, 0.0).is_err());
        assert!(set_budget(p, f64::NAN).is_err());
    }

    #[test]
    fn merging_keeps_the_best_value_per_key() {
        let mut m = ResearchMemory::default();
        m.merge_values(vec![value("boom_length", 5.6, "https://dealer", 0.6)]);
        // Better source replaces it.
        assert_eq!(
            m.merge_values(vec![value("boom_length", 5.7, "https://oem", 1.0)]),
            1
        );
        // A worse one doesn't.
        assert_eq!(
            m.merge_values(vec![value("boom_length", 5.5, "https://x", 0.5)]),
            0
        );
        // Nor does an unsourced one, whatever its confidence.
        assert_eq!(m.merge_values(vec![value("boom_length", 5.5, "", 1.0)]), 0);
        assert_eq!(m.values.len(), 1);
        assert_eq!(m.values[0].value, 5.7);
        let img = ReferenceImage {
            image_url: "https://i/1.jpg".into(),
            page_url: "https://p".into(),
            view: "side".into(),
            caption: String::new(),
        };
        assert_eq!(m.merge_images(vec![img.clone(), img]), 1);
        let spec = m.to_spec(&req("X20"));
        assert_eq!(spec.class, "excavator");
        assert_eq!(spec.get("boom_length"), Some(5.7));
    }
}
