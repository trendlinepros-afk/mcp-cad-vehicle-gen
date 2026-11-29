//! Reference photos: the images a machine is built from. Stored in the
//! project's `photos/` folder, with `photos/sources.json` recording where
//! each came from (pasted, browsed, or found by research with its URL).

use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::{io_err, read_json, write_atomic, write_json, ProjectError, Result};

pub const PHOTOS_DIR: &str = "photos";
pub const SOURCES_FILE: &str = "sources.json";
/// Largest photo accepted (bytes).
pub const MAX_BYTES: usize = 25 * 1024 * 1024;

pub type Timestamp = DateTime<Utc>;

/// The current time, for `PhotoSource::added`.
pub fn now() -> Timestamp {
    Utc::now()
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PhotoSource {
    /// "pasted", "file", "research" or "claude (mcp)".
    pub origin: String,
    /// Image URL when it came from the web.
    #[serde(default)]
    pub url: Option<String>,
    /// The page it was found on.
    #[serde(default)]
    pub page_url: Option<String>,
    /// Viewing angle, e.g. "front-left 3/4", "side", "rear", "bucket close-up".
    #[serde(default)]
    pub view: Option<String>,
    #[serde(default)]
    pub caption: Option<String>,
    pub added: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Photo {
    pub name: String,
    pub path: PathBuf,
    pub bytes: u64,
    pub source: Option<PhotoSource>,
}

fn dir(project: &Path) -> PathBuf {
    project.join(PHOTOS_DIR)
}

fn sources(project: &Path) -> std::collections::BTreeMap<String, PhotoSource> {
    read_json(&dir(project).join(SOURCES_FILE)).unwrap_or_default()
}

/// Image type from the file's first bytes (never trust the name).
pub fn sniff(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else if bytes.starts_with(b"GIF8") {
        Some("gif")
    } else if bytes.starts_with(b"BM") {
        Some("bmp")
    } else {
        None
    }
}

pub fn list(project: &Path) -> Vec<Photo> {
    let src = sources(project);
    let mut out: Vec<Photo> = std::fs::read_dir(dir(project))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            let name = path.file_name()?.to_string_lossy().into_owned();
            if name == SOURCES_FILE || name.starts_with('.') || !path.is_file() {
                return None;
            }
            Some(Photo {
                bytes: e.metadata().map(|m| m.len()).unwrap_or(0),
                source: src.get(&name).cloned(),
                name,
                path,
            })
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Save image bytes as a new photo; returns its file name. `stem` is a
/// prefix such as "photo" or "ref".
pub fn add(project: &Path, stem: &str, bytes: &[u8], source: PhotoSource) -> Result<String> {
    if bytes.len() > MAX_BYTES {
        return Err(ProjectError::InvalidName(format!(
            "photo is larger than {} MB",
            MAX_BYTES / 1024 / 1024
        )));
    }
    let ext = sniff(bytes).ok_or_else(|| {
        ProjectError::InvalidName("not a JPEG, PNG, WebP, GIF or BMP image".into())
    })?;
    let d = dir(project);
    std::fs::create_dir_all(&d).map_err(io_err(&d))?;
    let stem: String = stem
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    let stem = if stem.is_empty() {
        "photo".to_owned()
    } else {
        stem
    };
    let mut n = 1;
    let name = loop {
        let name = format!("{stem}-{n:02}.{ext}");
        if !d.join(&name).exists() {
            break name;
        }
        n += 1;
    };
    write_atomic(&d.join(&name), bytes)?;
    let mut src = sources(project);
    src.insert(name.clone(), source);
    write_json(&d.join(SOURCES_FILE), &src)?;
    Ok(name)
}

fn checked(project: &Path, name: &str) -> Result<PathBuf> {
    // Only plain file names inside photos/.
    if name.is_empty() || name.contains(['/', '\\']) || name.contains("..") || name == SOURCES_FILE
    {
        return Err(ProjectError::InvalidName(format!(
            "bad photo name `{name}`"
        )));
    }
    Ok(dir(project).join(name))
}

pub fn read(project: &Path, name: &str) -> Result<Vec<u8>> {
    let p = checked(project, name)?;
    std::fs::read(&p).map_err(io_err(&p))
}

pub fn remove(project: &Path, name: &str) -> Result<()> {
    let p = checked(project, name)?;
    std::fs::remove_file(&p).map_err(io_err(&p))?;
    let mut src = sources(project);
    if src.remove(name).is_some() {
        write_json(&dir(project).join(SOURCES_FILE), &src)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";

    #[test]
    fn add_list_read_remove() {
        let d = tempfile::tempdir().unwrap();
        let src = PhotoSource {
            origin: "pasted".into(),
            added: Utc::now(),
            ..Default::default()
        };
        let a = add(d.path(), "photo", PNG, src.clone()).unwrap();
        let b = add(d.path(), "photo", PNG, src).unwrap();
        assert_eq!((a.as_str(), b.as_str()), ("photo-01.png", "photo-02.png"));
        let l = list(d.path());
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].source.as_ref().unwrap().origin, "pasted");
        assert_eq!(read(d.path(), &a).unwrap(), PNG);
        remove(d.path(), &a).unwrap();
        assert_eq!(list(d.path()).len(), 1);
    }

    #[test]
    fn rejects_non_images_and_bad_names() {
        let d = tempfile::tempdir().unwrap();
        let src = PhotoSource {
            origin: "file".into(),
            added: Utc::now(),
            ..Default::default()
        };
        assert!(add(d.path(), "x", b"<html>", src).is_err());
        assert!(read(d.path(), "../project.json").is_err());
        assert!(remove(d.path(), "sources.json").is_err());
    }
}
