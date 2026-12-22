//! What a research run may spend, and when it has found enough.
//!
//! Each run gets the project's limit (`research.json`, $3 by default). The
//! cost of every API response is added as its `usage` arrives (cost.rs:
//! input, output, cache reads and writes, web searches). Before each
//! request the run checks that the next one still fits: if not, it stops
//! and keeps what it found.

use serde::{Deserialize, Serialize};

use crate::{memory::ResearchMemory, SPEC_KEYS};

/// Default spending limit for one research run, USD at list prices.
pub const DEFAULT_LIMIT_USD: f64 = 3.0;

/// The least a request is assumed to cost before one has been made.
pub const MIN_REQUEST_USD: f64 = 0.05;

/// Why a research run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    /// Every needed value has a source.
    AllFound,
    /// The next request would have gone over the limit.
    Budget,
    /// Claude said it had nothing more to find.
    Done,
    /// Everything was already found by an earlier run: no requests made.
    AlreadyComplete,
    /// The run used all its rounds.
    Rounds,
}

impl StopReason {
    /// A short line for the app, with the limit for [`StopReason::Budget`].
    pub fn describe(self, limit_usd: f64) -> String {
        match self {
            StopReason::AllFound => "stopped: all needed values found".into(),
            StopReason::Budget => format!("stopped at the ${limit_usd:.2} limit"),
            StopReason::Done => "finished: nothing more to find".into(),
            StopReason::AlreadyComplete => {
                "all needed values were already found; nothing new was read".into()
            }
            StopReason::Rounds => "stopped after the most rounds a run may take".into(),
        }
    }
}

/// Running cost of one research run against its limit.
#[derive(Debug, Clone, PartialEq)]
pub struct Budget {
    pub limit_usd: f64,
    pub spent_usd: f64,
    /// Cost of the latest request: the next one re-reads at least the same
    /// conversation, so it is the estimate for the next.
    pub last_request_usd: f64,
}

impl Budget {
    pub fn new(limit_usd: f64) -> Self {
        Budget {
            limit_usd: sanitize_limit(limit_usd),
            spent_usd: 0.0,
            last_request_usd: 0.0,
        }
    }

    /// Count a response's cost.
    pub fn add(&mut self, usd: f64) {
        let usd = if usd.is_finite() { usd.max(0.0) } else { 0.0 };
        self.spent_usd += usd;
        self.last_request_usd = usd;
    }

    /// What the next request is expected to cost.
    pub fn next_estimate(&self) -> f64 {
        self.last_request_usd.max(MIN_REQUEST_USD)
    }

    /// Whether the next request would take the run over its limit.
    pub fn next_would_exceed(&self) -> bool {
        self.spent_usd + self.next_estimate() > self.limit_usd + 1e-9
    }

    /// After a fresh start of the conversation the next request is small
    /// again (only the summary of what was found).
    pub fn conversation_restarted(&mut self) {
        self.last_request_usd = 0.0;
    }
}

/// A usable limit: finite and positive, else the default.
pub fn sanitize_limit(limit_usd: f64) -> f64 {
    if limit_usd.is_finite() && limit_usd > 0.0 {
        limit_usd
    } else {
        DEFAULT_LIMIT_USD
    }
}

/// The core spec keys a machine class needs: the run ends once each has
/// a value with a source. `class` is the project's or Claude's class name.
pub fn needed_keys(class: Option<&str>) -> Vec<&'static str> {
    let class = class.unwrap_or("").to_lowercase();
    let mut keys = vec!["overall_length", "overall_width", "overall_height"];
    let more: &[&'static str] = match class.as_str() {
        "excavator" | "compact_excavator" => &[
            "operating_weight",
            "boom_length",
            "stick_length",
            "bucket_capacity",
            "track_length",
            "track_gauge",
            "shoe_width",
            "tail_swing_radius",
        ],
        "wheeled_excavator" => &[
            "operating_weight",
            "boom_length",
            "stick_length",
            "bucket_capacity",
            "tail_swing_radius",
        ],
        "dozer" => &[
            "operating_weight",
            "track_length",
            "track_gauge",
            "shoe_width",
        ],
        "loader" | "wheel_loader" | "backhoe_loader" | "skid_steer" => {
            &["operating_weight", "bucket_capacity"]
        }
        "generator_set" => &["dry_weight", "rated_power_kva"],
        "pump_system" => &["dry_weight", "pump_flow", "pump_head"],
        "compressor" => &["dry_weight", "air_delivery"],
        "light_tower" => &["dry_weight", "mast_height"],
        "trailer" | "wash_plant" => &["dry_weight"],
        _ => &["operating_weight"],
    };
    keys.extend_from_slice(more);
    debug_assert!(keys.iter().all(|k| SPEC_KEYS.iter().any(|s| s.0 == *k)));
    keys
}

/// Needed keys that have no value with a source yet.
pub fn missing_keys<'a>(memory: &ResearchMemory, needed: &[&'a str]) -> Vec<&'a str> {
    needed
        .iter()
        .copied()
        .filter(|k| !memory.has_sourced(k))
        .collect()
}

/// Photos a run tries to have before it ends.
pub const WANTED_PHOTOS: usize = 5;

/// Whether the run has what it came for and should end now instead of
/// browsing on. A run that starts with every value already found (an
/// earlier run got them) is only after photos.
pub fn should_stop(memory: &ResearchMemory, needed: &[&str], started_complete: bool) -> bool {
    let values_done = missing_keys(memory, needed).is_empty();
    if started_complete {
        values_done && memory.reference_images.len() >= WANTED_PHOTOS
    } else {
        values_done
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SpecValue;

    fn value(key: &str, url: &str, quote: &str) -> SpecValue {
        SpecValue {
            key: key.into(),
            value: 1.0,
            unit: "m".into(),
            source_url: url.into(),
            quote: quote.into(),
            confidence: 1.0,
        }
    }

    #[test]
    fn budget_stops_before_the_request_that_would_go_over() {
        let mut b = Budget::new(3.0);
        // Nothing spent: the first request is assumed to cost the minimum.
        assert!(!b.next_would_exceed());
        assert_eq!(b.next_estimate(), MIN_REQUEST_USD);
        b.add(0.9);
        b.add(1.0);
        assert!((b.spent_usd - 1.9).abs() < 1e-12);
        // 1.9 + 1.0 = 2.9: still fits.
        assert!(!b.next_would_exceed());
        b.add(1.0);
        // 2.9 + 1.0 > 3.0: stop.
        assert!(b.next_would_exceed());
        // A fresh, small conversation fits again if room is left.
        let mut c = Budget::new(3.0);
        c.add(2.0);
        assert!(c.next_would_exceed());
        c.conversation_restarted();
        assert!(!c.next_would_exceed());
    }

    #[test]
    fn budget_ignores_bad_numbers_and_limits() {
        let mut b = Budget::new(f64::NAN);
        assert_eq!(b.limit_usd, DEFAULT_LIMIT_USD);
        assert_eq!(Budget::new(-1.0).limit_usd, DEFAULT_LIMIT_USD);
        assert_eq!(Budget::new(0.5).limit_usd, 0.5);
        b.add(f64::INFINITY);
        b.add(-2.0);
        assert_eq!(b.spent_usd, 0.0);
        // A tiny limit stops before the first request.
        assert!(Budget::new(0.01).next_would_exceed());
    }

    #[test]
    fn stop_message_names_the_limit() {
        assert_eq!(
            StopReason::Budget.describe(3.0),
            "stopped at the $3.00 limit"
        );
    }

    #[test]
    fn needed_keys_follow_the_class() {
        let ex = needed_keys(Some("excavator"));
        assert!(ex.contains(&"boom_length") && ex.contains(&"overall_length"));
        let gen = needed_keys(Some("generator_set"));
        assert!(gen.contains(&"rated_power_kva") && !gen.contains(&"boom_length"));
        assert!(needed_keys(None).contains(&"operating_weight"));
        for class in ["excavator", "dozer", "loader", "pump_system", "other"] {
            for k in needed_keys(Some(class)) {
                assert!(crate::unit_of(k).is_some(), "{k}");
            }
        }
    }

    #[test]
    fn stops_once_every_needed_value_has_a_source() {
        let needed = needed_keys(Some("generator_set"));
        let mut m = ResearchMemory::default();
        assert!(!should_stop(&m, &needed, false));
        m.merge_values(vec![
            value("overall_length", "https://a/spec.pdf", "Length 4200 mm"),
            value("overall_width", "https://a/spec.pdf", "Width 1500 mm"),
            value("overall_height", "https://a/spec.pdf", "Height 2100 mm"),
            value("dry_weight", "https://a/spec.pdf", "Dry weight 3.1 t"),
        ]);
        assert_eq!(missing_keys(&m, &needed), vec!["rated_power_kva"]);
        assert!(!should_stop(&m, &needed, false));
        // A value without a source or quote doesn't count.
        m.merge_values(vec![value("rated_power_kva", "", "")]);
        assert!(!should_stop(&m, &needed, false));
        m.merge_values(vec![value("rated_power_kva", "https://b", "Prime 100 kVA")]);
        assert!(missing_keys(&m, &needed).is_empty());
        assert!(should_stop(&m, &needed, false));
        // A run that began complete keeps going for photos.
        assert!(!should_stop(&m, &needed, true));
        for i in 0..WANTED_PHOTOS {
            m.merge_images(vec![crate::ReferenceImage {
                image_url: format!("https://img/{i}.jpg"),
                page_url: "https://p".into(),
                view: "side".into(),
                caption: String::new(),
            }]);
        }
        assert!(should_stop(&m, &needed, true));
    }
}
