//! The review loop: look at the pictures, name the ten worst differences
//! from the real machine, fix them, look again. The lists are kept with
//! the project, so a fault that comes back is noticed and the export
//! report can say how many passes were done and what is still open.

use std::path::Path;

use serde::{Deserialize, Serialize};
use vs_project::MachineClass;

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

/// What an area means on this class of machine: other words where the
/// usual ones name parts it does not have, None where it has nothing there.
fn on(class: MachineClass, area: &'static str, usual: &'static str) -> Option<&'static str> {
    use MachineClass::*;
    Some(match (class, area) {
        (Trailer, "silhouette") => "Overall proportions against the real machine: body length and height, deck height, tongue length, where the axles sit under the body, ground clearance. Shape before detail.",
        (Trailer, "cab") => return None,
        (Trailer, "front") => "The tongue: coupler, jack, safety chains, tool or pump box, headboard, and how the tongue rails meet the frame.",
        (Trailer, "arm") => "The body: floor, side sheets, posts and top rail, tailgate on its pivots with latches, the hoist with chrome rods, the rear hinge; ramps if it has them.",
        (Trailer, "wheels_tracks") => "Tyres and rims: round with no facets, real tread, standing on the ground, fenders close round them.",
        (Trailer, "wear") => "Wear only where it happens (floor, tail edge, coupler, treads, pin joints), not the same everywhere.",
        (Trailer, "hoses") => "Hoist hoses and the light cable leave a fitting and run along the frame in clamps; the plug hangs at the tongue; none pass through anything.",
        (Trailer, "handles_steps") => "Tie-down rings, tarp roller, fenders a person can stand on, steps.",
        (Truck, "silhouette") => "Overall proportions against the real machine: length, wheel base, overhangs, cab and body height, the gap between cab and body, ground clearance. Shape before detail.",
        (Truck, "front") => "The face of the truck: grille slats in front of a dark core, headlamps in their housings, bumper close under them, windscreen with its wipers, panel gaps.",
        (Truck, "wheels_tracks") => "Tyres and rims: round with no facets, real tread, duals as a pair behind, all standing on the ground, fenders close round them.",
        (Truck, "arm") => "The load body: floor, side sheets, posts and top rail, cab guard, tailgate on its pivots with latches, the hoist with chrome rods, the rear hinge.",
        (Truck, "hoses") => "Brake and hoist hoses, and the exhaust, run along the frame in clamps; none pass through anything.",
        (Truck, "underside") => "Frame rails, cross-members, axles with their differential, drive shaft, springs, tanks: nothing left as a bare box where the camera can see.",
        _ => usual,
    })
}

/// The stages to build in: the first, and the ones after it.
pub fn stages(class: MachineClass) -> (&'static str, &'static str) {
    use MachineClass::*;
    match class {
        Excavator => ("undercarriage", "body, cab, arm, tool, hoses and details"),
        Trailer => (
            "frame, tongue and wheels",
            "body or deck, tailgate or ramps, hoist, lamps and details",
        ),
        Truck => (
            "chassis, axles and wheels",
            "cab and hood, load body, hoist, lamps and details",
        ),
        Loader | Crane => (
            "chassis or undercarriage",
            "body, cab, arm or boom, tool, hoses and details",
        ),
        _ => (
            "skid or chassis",
            "housing, machinery, pipework, lamps and details",
        ),
    }
}

/// What the last stage holds.
pub fn last_stage(class: MachineClass) -> &'static str {
    match class {
        MachineClass::Trailer => {
            "lamps and their cable, jack, safety chains, tie-down rings, hoist hoses, bolts"
        }
        MachineClass::Truck => "lamps, mirrors, handles, steps, exhaust, tanks, hoses, mud flaps",
        _ => "hoses, lights, mirrors, handles, steps, exhaust, beacon",
    }
}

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
    /// With `cannot_fix`: what was tried in the model and how it failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tried: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pass {
    pub n: usize,
    pub time: chrono::DateTime<chrono::Utc>,
    /// The saved model version the pictures showed.
    pub version: Option<u64>,
    pub faults: Vec<Fault>,
}

/// Two texts speak of the same thing: a third of the shorter one's telling
/// words are in the other (big parts have many different faults in one area).
fn alike(a: &str, b: &str) -> bool {
    let words = |t: &str| -> std::collections::HashSet<String> {
        t.to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.len() > 3 && !["real", "should", "with", "than", "that"].contains(w))
            .map(|w| w.trim_end_matches('s').to_string())
            .collect()
    };
    let (a, b) = (words(a), words(b));
    let least = a.len().min(b.len());
    least == 0 || 3 * a.intersection(&b).count() >= least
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
        let same = |a: &Fault, b: &Fault| key(a) == key(b) && alike(&a.fault, &b.fault);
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
pub fn questions(r: &Reviews, version: Option<u64>, class: MachineClass) -> String {
    let mut s = String::from(
        "REVIEW. Look at every picture above beside what you know of the real machine (and the user's photos, if any). Be harsh: an approved machine took about three passes.\nGo through these areas in order:\n",
    );
    for (name, q) in AREAS {
        if let Some(q) = on(class, name, q) {
            s.push_str(&format!("- {name}: {q}\n"));
        }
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
        "\nThen call review_machine again with `faults`: the TEN WORST differences from the real machine, worst first, each {area, part, fault} with the part's name in the model and what it should be instead. Fewer than ten only if you truly cannot find more; an empty list means nothing is left to fix, and is believed only from the second pass on. Letters, a maker's name, a logo or a badge shaped or painted anywhere on the machine is always the first fault: remove it.",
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
            tried: None,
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
    fn another_fault_of_the_same_part_has_not_come_back() {
        assert!(alike("seat is too flat", "the seat cushion is still flat"));
        assert!(!alike(
            "console pods are pale grey; charcoal plastic on the real one",
            "left side of the house is one plain panel, the door is missing"
        ));
    }

    #[test]
    fn a_trailer_is_not_asked_about_a_cab() {
        let r = Reviews::default();
        let q = questions(&r, Some(1), MachineClass::Trailer).to_lowercase();
        for w in ["cab", "pedals", "stick", "blade", "bucket", "sprocket"] {
            let found = q.split(|c: char| !c.is_alphanumeric()).any(|x| x == w);
            assert!(!found, "a trailer has no {w}: {q}");
        }
        assert!(questions(&r, Some(1), MachineClass::Excavator).contains("Boom, stick"));
        let (a, b) = stages(MachineClass::Trailer);
        assert!(!format!("{a} {b} {}", last_stage(MachineClass::Trailer)).contains("arm"));
    }

    #[test]
    fn one_clean_pass_is_not_enough() {
        let mut r = Reviews::default();
        r.record(Some(1), vec![]);
        assert!(!r.done(Some(1)));
    }
}
