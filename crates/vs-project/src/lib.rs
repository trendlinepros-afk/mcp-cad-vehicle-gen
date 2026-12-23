//! Vehicle Studio project storage.
//!
//! One folder per machine:
//!
//! ```text
//! <projects root>/<slug>/
//!   project.json   metadata (this crate's [`ProjectMeta`])
//!   spec.json      the machine spec Claude writes (class, dimensions, colours, parts)
//!   machine.json   the parametric machine the app builds (family + parameters)
//!   photos/        reference photos
//!   versions/      saved parameter-tree versions (text, git-friendly)
//!   exports/       Unreal exports and catalog renders
//!   cache/         content-hashed binary caches, safe to delete
//! ```
//!
//! Every write goes to a temporary file in the same folder and is then renamed
//! over the target, so a crash mid-write never leaves a half-written file.

pub mod chat;
pub mod photos;
pub mod pins;
pub mod runs;
pub mod usage;
pub mod versions;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use uuid::Uuid;

pub const PROJECT_FILE: &str = "project.json";
pub const SPEC_FILE: &str = "spec.json";
/// The parametric machine: generator family and its parameters.
pub const MACHINE_FILE: &str = "machine.json";
/// The texture step's result (vs_scene::texture::TextureSet).
pub const TEXTURE_FILE: &str = "texture.json";
pub const SUBDIRS: [&str; 4] = ["photos", "versions", "exports", "cache"];
/// Bumped when the on-disk layout changes incompatibly.
pub const FORMAT_VERSION: u32 = 1;

#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    #[error("I/O error at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("invalid JSON in {path}: {source}")]
    Json {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("invalid project name: {0}")]
    InvalidName(String),
    #[error("{path} was written by a newer Vehicle Studio (format {found}, this build reads up to {FORMAT_VERSION})")]
    NewerFormat { path: PathBuf, found: u32 },
}

pub type Result<T> = std::result::Result<T, ProjectError>;

pub(crate) fn io_err(path: &Path) -> impl FnOnce(std::io::Error) -> ProjectError + '_ {
    move |source| ProjectError::Io {
        path: path.to_owned(),
        source,
    }
}

/// Machine classes the part library knows (or will know).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MachineClass {
    Excavator,
    Dozer,
    Loader,
    Truck,
    Trailer,
    WashPlant,
    Crane,
    GeneratorSet,
    PumpSystem,
    Compressor,
    LightTower,
    Other,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectMeta {
    pub format_version: u32,
    pub id: Uuid,
    pub name: String,
    pub machine_class: MachineClass,
    /// The real machine this replicates. Used only to research its
    /// dimensions; never written into geometry, materials or exports.
    #[serde(default)]
    pub make: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    /// Year, series or configuration.
    #[serde(default)]
    pub variant: Option<String>,
    pub created: DateTime<Utc>,
    pub modified: DateTime<Utc>,
}

/// An open project: its folder and metadata.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub path: PathBuf,
    pub meta: ProjectMeta,
}

/// Write `bytes` to `path` atomically (temp file in the same folder + rename).
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let tmp = dir.join(format!(".{file_name}.{}.tmp", Uuid::new_v4().simple()));
    let result = (|| {
        let mut f = fs::File::create(&tmp).map_err(io_err(&tmp))?;
        f.write_all(bytes).map_err(io_err(&tmp))?;
        f.sync_all().map_err(io_err(&tmp))?;
        drop(f);
        fs::rename(&tmp, path).map_err(io_err(path))
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

pub fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let mut bytes = serde_json::to_vec_pretty(value).map_err(|source| ProjectError::Json {
        path: path.to_owned(),
        source,
    })?;
    bytes.push(b'\n');
    write_atomic(path, &bytes)
}

pub fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let bytes = fs::read(path).map_err(io_err(path))?;
    serde_json::from_slice(&bytes).map_err(|source| ProjectError::Json {
        path: path.to_owned(),
        source,
    })
}

/// Folder name for a project: lowercase ASCII letters, digits and dashes.
pub fn slugify(name: &str) -> String {
    let mut slug = String::new();
    for c in name.trim().chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
    }
    let slug = slug.trim_end_matches('-');
    slug.chars()
        .take(64)
        .collect::<String>()
        .trim_end_matches('-')
        .to_owned()
}

fn validate_name(name: &str) -> Result<&str> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 120 || name.chars().any(char::is_control) {
        return Err(ProjectError::InvalidName(
            "use 1 to 120 printable characters".into(),
        ));
    }
    if slugify(name).is_empty() {
        return Err(ProjectError::InvalidName(
            "include at least one letter or digit".into(),
        ));
    }
    Ok(name)
}

impl Project {
    /// Create a new project folder under `root`. If the slug is taken, a
    /// numeric suffix is added, so creating never overwrites a project.
    pub fn create(root: &Path, name: &str, machine_class: MachineClass) -> Result<Project> {
        let name = validate_name(name)?;
        fs::create_dir_all(root).map_err(io_err(root))?;
        let base = slugify(name);
        let mut path = root.join(&base);
        let mut n = 2;
        loop {
            match fs::create_dir(&path) {
                Ok(()) => break,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    path = root.join(format!("{base}-{n}"));
                    n += 1;
                }
                Err(e) => return Err(io_err(&path)(e)),
            }
        }
        for sub in SUBDIRS {
            let p = path.join(sub);
            fs::create_dir_all(&p).map_err(io_err(&p))?;
        }
        let now = Utc::now();
        let meta = ProjectMeta {
            format_version: FORMAT_VERSION,
            id: Uuid::new_v4(),
            name: name.to_owned(),
            machine_class,
            make: None,
            model: None,
            variant: None,
            created: now,
            modified: now,
        };
        write_json(&path.join(PROJECT_FILE), &meta)?;
        write_json(
            &path.join(SPEC_FILE),
            &serde_json::json!({ "class": machine_class, "dimensions": {}, "colours": {}, "parts": [] }),
        )?;
        Ok(Project { path, meta })
    }

    pub fn open(path: &Path) -> Result<Project> {
        let file = path.join(PROJECT_FILE);
        let meta: ProjectMeta = read_json(&file)?;
        if meta.format_version > FORMAT_VERSION {
            return Err(ProjectError::NewerFormat {
                path: file,
                found: meta.format_version,
            });
        }
        Ok(Project {
            path: path.to_owned(),
            meta,
        })
    }

    /// Update the modified time and save metadata.
    pub fn touch(&mut self) -> Result<()> {
        self.meta.modified = Utc::now();
        write_json(&self.path.join(PROJECT_FILE), &self.meta)
    }

    /// Set the real machine's make, model and variant (blank clears).
    pub fn set_identity(&mut self, make: &str, model: &str, variant: &str) -> Result<()> {
        let clean = |s: &str| {
            let s = s.trim();
            (!s.is_empty()).then(|| s.chars().take(120).collect::<String>())
        };
        self.meta.make = clean(make);
        self.meta.model = clean(model);
        self.meta.variant = clean(variant);
        self.touch()
    }

    pub fn rename(&mut self, name: &str) -> Result<()> {
        self.meta.name = validate_name(name)?.to_owned();
        self.touch()
    }
}

/// Result of scanning the projects root.
#[derive(Debug, Default, Serialize)]
pub struct Listing {
    /// Projects, most recently modified first.
    pub projects: Vec<Project>,
    /// Folders that look like projects but could not be read, with the reason.
    pub broken: Vec<(PathBuf, String)>,
}

/// List every project folder directly under `root`. A missing root is empty.
pub fn list(root: &Path) -> Result<Listing> {
    let mut listing = Listing::default();
    let entries = match fs::read_dir(root) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(listing),
        Err(e) => return Err(io_err(root)(e)),
    };
    for entry in entries {
        let entry = entry.map_err(io_err(root))?;
        let path = entry.path();
        if !path.join(PROJECT_FILE).is_file() {
            continue;
        }
        match Project::open(&path) {
            Ok(p) => listing.projects.push(p),
            Err(e) => listing.broken.push((path, e.to_string())),
        }
    }
    listing
        .projects
        .sort_by_key(|p| std::cmp::Reverse(p.meta.modified));
    Ok(listing)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs() {
        assert_eq!(
            slugify("  CAT 320 Excavator (20 t) "),
            "cat-320-excavator-20-t"
        );
        assert_eq!(slugify("Wash plant #2"), "wash-plant-2");
        assert_eq!(slugify("***"), "");
    }

    #[test]
    fn create_open_and_list() {
        let root = tempfile::tempdir().unwrap();
        let a = Project::create(root.path(), "20 t Excavator", MachineClass::Excavator).unwrap();
        let b = Project::create(root.path(), "20 t Excavator", MachineClass::Excavator).unwrap();
        assert_ne!(a.path, b.path, "a duplicate name must not overwrite");
        assert!(b.path.ends_with("20-t-excavator-2"));
        for sub in SUBDIRS {
            assert!(a.path.join(sub).is_dir());
        }
        assert_eq!(Project::open(&a.path).unwrap(), a);

        let mut a = a;
        a.rename("Big digger").unwrap();
        a.set_identity(" Acme ", "X20", "").unwrap();
        let back = Project::open(&a.path).unwrap();
        assert_eq!(back.meta.make.as_deref(), Some("Acme"));
        assert_eq!(back.meta.variant, None);
        let listing = list(root.path()).unwrap();
        assert_eq!(listing.projects.len(), 2);
        assert_eq!(listing.projects[0].meta.name, "Big digger");
        assert!(listing.broken.is_empty());
    }

    #[test]
    fn broken_projects_are_reported_not_fatal() {
        let root = tempfile::tempdir().unwrap();
        Project::create(root.path(), "Good", MachineClass::Dozer).unwrap();
        let bad = root.path().join("bad");
        fs::create_dir(&bad).unwrap();
        fs::write(bad.join(PROJECT_FILE), b"{ not json").unwrap();
        let listing = list(root.path()).unwrap();
        assert_eq!(listing.projects.len(), 1);
        assert_eq!(listing.broken.len(), 1);
    }

    #[test]
    fn newer_format_is_refused() {
        let root = tempfile::tempdir().unwrap();
        let mut p = Project::create(root.path(), "Future", MachineClass::Other).unwrap();
        p.meta.format_version = FORMAT_VERSION + 1;
        write_json(&p.path.join(PROJECT_FILE), &p.meta).unwrap();
        assert!(matches!(
            Project::open(&p.path),
            Err(ProjectError::NewerFormat { .. })
        ));
    }

    #[test]
    fn missing_root_lists_empty_and_bad_names_fail() {
        let root = tempfile::tempdir().unwrap();
        assert!(list(&root.path().join("nope")).unwrap().projects.is_empty());
        assert!(Project::create(root.path(), "   ", MachineClass::Other).is_err());
        assert!(Project::create(root.path(), "!!!", MachineClass::Other).is_err());
    }

    #[test]
    fn atomic_write_leaves_no_temp_files() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("x.json");
        write_json(&f, &serde_json::json!({"a": 1})).unwrap();
        write_json(&f, &serde_json::json!({"a": 2})).unwrap();
        let names: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, vec![std::ffi::OsString::from("x.json")]);
        let v: serde_json::Value = read_json(&f).unwrap();
        assert_eq!(v["a"], 2);
    }
}
