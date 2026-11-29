//! Interrupted-run markers. A long run (Claude building in the chat, spec
//! research) writes a marker when it starts, adds each step as it goes,
//! and removes it when it ends, however it ends. A marker still there when
//! the project is opened again means the app closed mid-run (power cut,
//! crash, closed window): the app offers to resume from the saved work.

use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::{read_json, write_json, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunKind {
    Chat,
    Research,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunMarker {
    pub kind: RunKind,
    pub started: DateTime<Utc>,
    pub updated: DateTime<Utc>,
    /// What was asked (the chat message, or the machine researched).
    pub request: String,
    /// Steps completed so far (tool names and short results), newest last.
    #[serde(default)]
    pub steps: Vec<String>,
}

fn file(project: &Path, kind: RunKind) -> PathBuf {
    project.join(match kind {
        RunKind::Chat => ".run-chat.json",
        RunKind::Research => ".run-research.json",
    })
}

/// A run began.
pub fn start(project: &Path, kind: RunKind, request: &str) -> Result<()> {
    let now = Utc::now();
    write_json(
        &file(project, kind),
        &RunMarker {
            kind,
            started: now,
            updated: now,
            request: request.to_owned(),
            steps: Vec::new(),
        },
    )
}

/// The run finished a step (kept to the last 200).
pub fn step(project: &Path, kind: RunKind, step: &str) -> Result<()> {
    let Some(mut m) = load(project, kind) else {
        return Ok(());
    };
    m.steps.push(step.chars().take(400).collect());
    if m.steps.len() > 200 {
        m.steps.drain(..m.steps.len() - 200);
    }
    m.updated = Utc::now();
    write_json(&file(project, kind), &m)
}

/// The run ended (done, failed or stopped on purpose): nothing to resume.
pub fn finish(project: &Path, kind: RunKind) {
    let _ = std::fs::remove_file(file(project, kind));
}

/// The marker of a run that hasn't ended, if any.
pub fn load(project: &Path, kind: RunKind) -> Option<RunMarker> {
    let f = file(project, kind);
    f.is_file().then(|| read_json(&f).ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markers_track_steps_and_vanish_when_the_run_ends() {
        let dir = tempfile::tempdir().unwrap();
        assert!(load(dir.path(), RunKind::Chat).is_none());
        start(dir.path(), RunKind::Chat, "build it").unwrap();
        step(dir.path(), RunKind::Chat, "set_custom_machine: saved").unwrap();
        step(dir.path(), RunKind::Chat, "render_view").unwrap();
        let m = load(dir.path(), RunKind::Chat).unwrap();
        assert_eq!(m.request, "build it");
        assert_eq!(m.steps, vec!["set_custom_machine: saved", "render_view"]);
        assert!(load(dir.path(), RunKind::Research).is_none());
        finish(dir.path(), RunKind::Chat);
        assert!(load(dir.path(), RunKind::Chat).is_none());
    }
}
