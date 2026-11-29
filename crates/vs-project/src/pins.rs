//! Pins: marks on the machine ("this mirror faces the wrong way") that the
//! user, the in-app chat and Claude over MCP all see and work through.
//!
//! A pin is attached to a part by name, at a point in that part's own frame,
//! so it stays on the part when the machine moves or is rebuilt.

use std::path::Path;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{read_json, write_json, Result};

pub const PINS_FILE: &str = "pins.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PinStatus {
    #[default]
    Open,
    /// Someone (usually Claude) has written a plan to fix it.
    Planned,
    Fixed,
    WontFix,
}

/// The camera used when the pin was dropped, so "zoom to pin" can return there.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PinView {
    pub target: [f32; 3],
    pub distance: f32,
    pub yaw: f32,
    pub pitch: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pin {
    pub id: String,
    /// Short number shown on the marker (1, 2, 3...).
    pub number: u32,
    /// The part's node name, e.g. "boom" or "swing".
    pub part: String,
    /// Point in the part's frame.
    pub local: [f32; 3],
    /// World position when dropped (for reference; `local` is authoritative).
    pub world: [f32; 3],
    pub normal: [f32; 3],
    /// What's wrong, in the user's words.
    pub note: String,
    #[serde(default)]
    pub status: PinStatus,
    /// The plan to fix it, and later what was done.
    #[serde(default)]
    pub plan: String,
    /// "user", "claude (mcp)", "claude (chat)".
    pub author: String,
    #[serde(default)]
    pub view: Option<PinView>,
    pub created: DateTime<Utc>,
    pub updated: DateTime<Utc>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Pins {
    pub pins: Vec<Pin>,
}

/// What a new pin needs; id, number and times are filled in.
#[derive(Debug, Clone, Deserialize)]
pub struct NewPin {
    pub part: String,
    pub local: [f32; 3],
    pub world: [f32; 3],
    pub normal: [f32; 3],
    pub note: String,
    pub author: String,
    #[serde(default)]
    pub view: Option<PinView>,
}

/// Changes to a pin; absent fields are left alone.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct PinUpdate {
    pub note: Option<String>,
    pub status: Option<PinStatus>,
    pub plan: Option<String>,
}

pub fn load(project: &Path) -> Pins {
    read_json(&project.join(PINS_FILE)).unwrap_or_default()
}

fn save(project: &Path, pins: &Pins) -> Result<()> {
    write_json(&project.join(PINS_FILE), pins)
}

pub fn add(project: &Path, new: NewPin) -> Result<Pin> {
    let mut pins = load(project);
    let now = Utc::now();
    let pin = Pin {
        id: Uuid::new_v4().to_string(),
        number: pins.pins.iter().map(|p| p.number).max().unwrap_or(0) + 1,
        part: new.part,
        local: new.local,
        world: new.world,
        normal: new.normal,
        note: new.note.trim().to_owned(),
        status: PinStatus::Open,
        plan: String::new(),
        author: new.author,
        view: new.view,
        created: now,
        updated: now,
    };
    pins.pins.push(pin.clone());
    save(project, &pins)?;
    Ok(pin)
}

/// Apply an update to the pin with `id` (or number, as text). `None` if no such pin.
pub fn update(project: &Path, id: &str, u: PinUpdate) -> Result<Option<Pin>> {
    let mut pins = load(project);
    let Some(pin) = pins
        .pins
        .iter_mut()
        .find(|p| p.id == id || p.number.to_string() == id)
    else {
        return Ok(None);
    };
    if let Some(n) = u.note {
        pin.note = n;
    }
    if let Some(s) = u.status {
        pin.status = s;
    }
    if let Some(p) = u.plan {
        pin.plan = p;
    }
    pin.updated = Utc::now();
    let out = pin.clone();
    save(project, &pins)?;
    Ok(Some(out))
}

pub fn remove(project: &Path, id: &str) -> Result<bool> {
    let mut pins = load(project);
    let before = pins.pins.len();
    pins.pins
        .retain(|p| p.id != id && p.number.to_string() != id);
    let removed = pins.pins.len() != before;
    if removed {
        save(project, &pins)?;
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new(note: &str) -> NewPin {
        NewPin {
            part: "boom".into(),
            local: [1.0, 0.0, 0.2],
            world: [2.0, 0.0, 3.0],
            normal: [0.0, 0.0, 1.0],
            note: note.into(),
            author: "user".into(),
            view: None,
        }
    }

    #[test]
    fn add_update_remove() {
        let dir = tempfile::tempdir().unwrap();
        let a = add(dir.path(), new("hose kinks here ")).unwrap();
        let b = add(dir.path(), new("mirror faces forward")).unwrap();
        assert_eq!((a.number, b.number), (1, 2));
        assert_eq!(a.note, "hose kinks here");
        let u = update(
            dir.path(),
            "2",
            PinUpdate {
                status: Some(PinStatus::Planned),
                plan: Some("turn the mirror 180 degrees".into()),
                ..Default::default()
            },
        )
        .unwrap()
        .unwrap();
        assert_eq!(u.status, PinStatus::Planned);
        assert!(update(dir.path(), "nope", PinUpdate::default())
            .unwrap()
            .is_none());
        assert!(remove(dir.path(), &a.id).unwrap());
        let left = load(dir.path());
        assert_eq!(left.pins.len(), 1);
        // Numbers keep counting up after a removal.
        assert_eq!(add(dir.path(), new("x")).unwrap().number, 3);
    }
}
