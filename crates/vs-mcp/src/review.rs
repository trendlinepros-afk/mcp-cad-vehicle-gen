//! The review loop: look at the pictures, name the ten worst differences
//! from the real machine, fix them, look again. The lists are kept with
//! the project, so a fault that comes back is noticed and the export
//! report can say how many passes were done and what is still open.

use std::path::Path;

use serde::{Deserialize, Serialize};

pub const FILE: &str = "reviews.json";
/// Passes a machine needs before it counts as reviewed.
pub const MIN_PASSES: usize = 2;

/// What every pass looks at, in this order.
pub const AREAS: [(&str, &str); 10] = [
    ("silhouette", "Overall proportions against the real machine: length, height, track or wheel base, cab height, ground clearance, how far the arm or body reaches. Shape before detail."),
    ("cab", "Cab or canopy: pillars, roof, glass set in seals, door gap, and the interior behind it (seat, levers, pedals, screen)."),
    ("front", "The face of the machine: grille slats in front of a dark core, lamps, bumper or blade, panel gaps."),
    ("wheels_tracks", "Tyres and rims or shoes, sprockets, idlers and rollers: round with no facets, real tread, standing on the ground."),
    ("arm", "Boom, stick, links, bucket or body: plate shapes, bosses, pins with keepers, cylinders with glands and chrome rods."),
    ("hoses", "Hoses leave a fitting, follow the arm in clamps and cross each joint in one open loop; none pass through anything."),
    ("handles_steps", "Grab handles are tubes on standoffs clear of doors and glass; steps and treads where a person climbs."),
    ("underside", "Belly, frame and axles or track frames: nothing left as a bare box where the camera can see."),
    ("paint", "Paint is glossy with clean reflections; rubber, bare steel, cast steel and paint each read differently. Low sun shows facets and flat panels: any there?"),
    ("wear", "Wear only where it happens (teeth, cutting edge, treads, shoes, pin joints), not the same everywhere."),
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Fault {
    /// One of the review areas (silhouette, cab, front, wheels_tracks, arm,
    /// hoses, handles_steps, underside, paint, wear).
    pub area: String,
    /// The part of the machine it is on, by its name in the model.
    pub part: String,
    /// What is different from the real machine, and what it should be.
    pub fault: String,
    /// True for a fault the app's tools can't put right (say why in
    /// `fault`): it stays on the list and in the export report, but no
    /// longer holds the machine back.
    #[serde(default)]
    pub cannot_fix: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pass {
    pub n: usize,
    pub time: chrono::DateTime<chrono::Utc>,
    /// The saved model version the pictures showed.
    pub version: Option<u64>,
    pub faults: Vec<Fault>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Reviews {
    pub passes: Vec<Pass>,
}

impl Reviews {
    pub fn load(project: &Path) -> Self {
        vs_project::read_json(&project.join(FILE)).unwrap_or_default()
    }

    pub fn save(&self, project: &Path) -> Result<(), String> {
        vs_project::write_json(&project.join(FILE), self).map_err(|e| e.to_string())
    }

    /// Faults of the latest pass: what is still open.
    pub fn open(&self) -> &[Fault] {
        self.passes.last().map(|p| &p.faults[..]).unwrap_or(&[])
    }

    /// Reviewed: enough passes, the last one on the current model version
    /// and with nothing left.
    pub fn done(&self, version: Option<u64>) -> bool {
        self.passes.len() >= MIN_PASSES
            && self
                .passes
                .last()
                .is_some_and(|p| p.faults.iter().all(|f| f.cannot_fix) && p.version == version)
    }

    /// Faults of the last pass that this list doesn't name again: each
    /// needs a word on how it was fixed.
    pub fn dropped(&self, faults: &[Fault]) -> Vec<&Fault> {
        self.open()
            .iter()
            .filter(|f| !f.cannot_fix && !faults.iter().any(|g| key(g) == key(f)))
            .collect()
    }

    /// Record a pass. Returns the faults that were named in an earlier
    /// pass, left out of a later one (so counted as fixed) and are named
    /// again now.
    pub fn record(&mut self, version: Option<u64>, faults: Vec<Fault>) -> Vec<Fault> {
        let same = |a: &Fault, b: &Fault| key(a) == key(b);
        let mut back = Vec::new();
        for f in &faults {
            let mut seen = false;
            let mut gone = false;
            for p in &self.passes {
                let here = p.faults.iter().any(|g| same(f, g));
                if here && gone {
                    // Already came back once; still counts.
                    seen = true;
                } else if here {
                    seen = true;
                } else if seen {
                    gone = true;
                }
            }
            if seen && gone {
                back.push(f.clone());
            }
        }
        self.passes.push(Pass {
            n: self.passes.len() + 1,
            time: chrono::Utc::now(),
            version,
            faults,
        });
        back
    }

    /// For the export report.
    pub fn summary(&self, version: Option<u64>) -> serde_json::Value {
        serde_json::json!({
            "passes": self.passes.len(),
            "needed": MIN_PASSES,
            "reviewed": self.done(version),
            "open": self.open(),
            "last_pass_was_on_version": self.passes.last().and_then(|p| p.version),
        })
    }
}

fn key(f: &Fault) -> (String, String) {
    let norm = |s: &str| {
        s.to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect::<String>()
    };
    (norm(&f.area), norm(&f.part))
}

/// The questions, with what the earlier passes found.
pub fn questions(r: &Reviews, version: Option<u64>) -> String {
    let mut s = String::from(
        "REVIEW. Look at every picture above beside what you know of the real machine (and the user's photos, if any). Be harsh: an approved machine took about three passes.\nGo through these areas in order:\n",
    );
    for (name, q) in AREAS {
        s.push_str(&format!("- {name}: {q}\n"));
    }
    match r.passes.last() {
        None => s.push_str("\nThis is the first pass.\n"),
        Some(p) => {
            s.push_str(&format!(
                "\nPass {} (model version {}) named these; check each is really gone:\n",
                p.n,
                p.version.map(|v| v.to_string()).unwrap_or("?".into())
            ));
            for f in &p.faults {
                s.push_str(&format!("- [{}] {}: {}\n", f.area, f.part, f.fault));
            }
            if p.faults.is_empty() {
                s.push_str("- (none)\n");
            }
            if p.version == version && !p.faults.is_empty() {
                s.push_str("The model has not changed since that pass: fix those first.\n");
            }
        }
    }
    s.push_str(
        "\nThen call review_machine again with `faults`: the TEN WORST differences from the real machine, worst first, each {area, part, fault} with the part's name in the model and what it should be instead. Fewer than ten only if you truly cannot find more; an empty list means nothing is left to fix, and is believed only from the second pass on.",
    );
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(area: &str, part: &str) -> Fault {
        Fault {
            area: area.into(),
            part: part.into(),
            fault: "x".into(),
            cannot_fix: false,
        }
    }

    #[test]
    fn a_fault_that_comes_back_is_noticed() {
        let mut r = Reviews::default();
        assert!(r
            .record(Some(1), vec![f("arm", "boom"), f("cab", "roof")])
            .is_empty());
        assert!(!r.done(Some(1)));
        assert!(r.record(Some(2), vec![f("cab", "roof")]).is_empty());
        let back = r.record(Some(3), vec![f("Arm", "Boom ")]);
        assert_eq!(back.len(), 1);
        assert!(!r.done(Some(3)));
        r.record(Some(4), vec![]);
        assert!(r.done(Some(4)));
        // A later change needs another look.
        assert!(!r.done(Some(5)));
        assert_eq!(r.summary(Some(4))["passes"], 4);
    }

    #[test]
    fn one_clean_pass_is_not_enough() {
        let mut r = Reviews::default();
        r.record(Some(1), vec![]);
        assert!(!r.done(Some(1)));
    }
}
