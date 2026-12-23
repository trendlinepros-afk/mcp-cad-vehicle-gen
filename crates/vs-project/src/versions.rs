//! Saved versions of the machine: every save that passed the build rules
//! keeps a numbered copy in `versions/`, so any earlier state can be
//! listed and brought back. A change that was refused is remembered until
//! the next good save, so an export can say it doesn't hold that change.

use std::path::Path;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::{read_json, write_json};

pub const DIR: &str = "versions";
const REFUSED: &str = "last_refused.json";
/// Oldest versions beyond this are dropped.
pub const KEEP: usize = 200;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Version {
    pub n: u32,
    pub time: DateTime<Utc>,
    /// What changed (the tool's summary).
    pub note: String,
    pub parts: usize,
    pub triangles: usize,
    pub machine: serde_json::Value,
}

/// A version without its machine, for listing.
#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    pub n: u32,
    pub time: DateTime<Utc>,
    pub note: String,
    pub parts: usize,
    pub triangles: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Refused {
    pub time: DateTime<Utc>,
    pub message: String,
}

fn file(project: &Path, n: u32) -> std::path::PathBuf {
    project.join(DIR).join(format!("{n:05}.json"))
}

fn numbers(project: &Path) -> Vec<u32> {
    let mut v: Vec<u32> = std::fs::read_dir(project.join(DIR))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            name.strip_suffix(".json")?.parse().ok()
        })
        .collect();
    v.sort();
    v
}

/// Keep a copy of the machine just saved; clears any refused change.
pub fn save(
    project: &Path,
    machine: &serde_json::Value,
    note: &str,
    parts: usize,
    triangles: usize,
) -> std::io::Result<u32> {
    std::fs::create_dir_all(project.join(DIR))?;
    let nums = numbers(project);
    // The same machine again: no new version.
    if let Some(&last) = nums.last() {
        if let Ok(v) = read_json::<Version>(&file(project, last)) {
            if &v.machine == machine {
                let _ = std::fs::remove_file(project.join(REFUSED));
                return Ok(last);
            }
        }
    }
    let n = nums.last().map_or(1, |l| l + 1);
    write_json(
        &file(project, n),
        &Version {
            n,
            time: Utc::now(),
            note: note.chars().take(300).collect(),
            parts,
            triangles,
            machine: machine.clone(),
        },
    )
    .map_err(std::io::Error::other)?;
    if nums.len() + 1 > KEEP {
        for old in &nums[..nums.len() + 1 - KEEP] {
            let _ = std::fs::remove_file(file(project, *old));
        }
    }
    let _ = std::fs::remove_file(project.join(REFUSED));
    Ok(n)
}

pub fn list(project: &Path) -> Vec<Entry> {
    numbers(project)
        .into_iter()
        .filter_map(|n| read_json::<Version>(&file(project, n)).ok())
        .map(|v| Entry {
            n: v.n,
            time: v.time,
            note: v.note,
            parts: v.parts,
            triangles: v.triangles,
        })
        .collect()
}

pub fn get(project: &Path, n: u32) -> Option<Version> {
    read_json(&file(project, n)).ok()
}

pub fn latest(project: &Path) -> Option<Entry> {
    list(project).pop()
}

/// Remember that a change was refused (cleared by the next good save).
pub fn refused(project: &Path, message: &str) {
    let _ = write_json(
        &project.join(REFUSED),
        &Refused {
            time: Utc::now(),
            message: message.chars().take(2000).collect(),
        },
    );
}

pub fn last_refused(project: &Path) -> Option<Refused> {
    read_json(&project.join(REFUSED)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_number_up_skip_repeats_and_clear_refusals() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path();
        let a = serde_json::json!({"parts": [1]});
        let b = serde_json::json!({"parts": [1, 2]});
        assert_eq!(save(p, &a, "first", 1, 10).unwrap(), 1);
        assert_eq!(save(p, &a, "same", 1, 10).unwrap(), 1);
        refused(p, "clipping");
        assert!(last_refused(p).is_some());
        assert_eq!(save(p, &b, "second", 2, 20).unwrap(), 2);
        assert!(last_refused(p).is_none());
        let l = list(p);
        assert_eq!(l.iter().map(|e| e.n).collect::<Vec<_>>(), vec![1, 2]);
        assert_eq!(get(p, 1).unwrap().machine, a);
    }
}
