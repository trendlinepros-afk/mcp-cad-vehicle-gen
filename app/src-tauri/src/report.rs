//! "Report a problem": a plain text file the user can read before deciding
//! whether to give it to anyone. Nothing is sent. Everything written goes
//! through [`Scrubber`], which takes out the user's name, folders, projects,
//! web addresses beyond the site, e-mail addresses and keys.

use std::path::{Path, PathBuf};

use regex::{NoExpand, Regex};

/// Crashes of the app itself, kept on this PC for the next report.
const CRASH_FILE: &str = "crash.log";
const CRASH_MAX: u64 = 64 * 1024;

pub struct Scrubber(Vec<(Regex, String)>);

impl Scrubber {
    pub fn new(projects_root: &Path, home: Option<&Path>, user: Option<&str>) -> Self {
        let mut rules = Vec::new();
        let mut rule = |pattern: String, with: &str| {
            if let Ok(r) = Regex::new(&pattern) {
                rules.push((r, with.to_string()));
            }
        };
        // Keys first, whatever they are next to.
        rule(r"sk-[A-Za-z0-9_-]{6,}".into(), "<key removed>");
        rule(
            r"(?i)\b(bearer|x-api-key|authorization)\b[\s:=]+\S+".into(),
            "<key removed>",
        );
        rule(
            r"[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(\.[A-Za-z0-9-]+)+".into(),
            "<e-mail>",
        );
        // The site is enough; the rest can name a search or a file.
        rule(r"(https?://[^/\s\x22'<>]+)[^\s\x22'<>]*".into(), "");
        // A path as it may be written: either slash, once or doubled.
        let any_slash = |p: &Path| {
            p.to_string_lossy()
                .split(['/', '\\'])
                .filter(|s| !s.is_empty())
                .map(regex::escape)
                .collect::<Vec<_>>()
                .join(r"[\\/]+")
        };
        let root = any_slash(projects_root);
        if !root.is_empty() {
            rule(
                format!(r#"(?i)[\\/]*{root}([\\/]+[^\s"'`<>|]+)+"#),
                "<project file>",
            );
            rule(format!(r"(?i)[\\/]*{root}"), "<projects folder>");
        }
        if let Some(h) = home.map(any_slash).filter(|h| !h.is_empty()) {
            rule(format!(r"(?i)[\\/]*{h}"), "<home>");
        }
        rule(
            r#"(?i)[A-Z]:[\\/]+Users[\\/]+[^\\/:*?"<>|\r\n]+"#.into(),
            "<home>",
        );
        rule(r"/(home|Users)/[^/\s:]+".into(), "<home>");
        if let Some(u) = user.map(str::trim).filter(|u| u.chars().count() >= 3) {
            rule(format!(r"(?i)\b{}\b", regex::escape(u)), "<user>");
        }
        Self(rules)
    }

    pub fn for_this_pc(projects_root: &Path, home: Option<PathBuf>) -> Self {
        let user = std::env::var("USERNAME")
            .or_else(|_| std::env::var("USER"))
            .ok();
        Self::new(projects_root, home.as_deref(), user.as_deref())
    }

    pub fn clean(&self, text: &str) -> String {
        let mut s = text.to_string();
        for (r, with) in &self.0 {
            s = if with.is_empty() {
                r.replace_all(&s, "$1/...").into_owned()
            } else {
                r.replace_all(&s, NoExpand(with.as_str())).into_owned()
            };
        }
        s
    }
}

/// What goes in the report besides the crash log.
pub struct Facts {
    pub made: String,
    /// "Label: value" lines about the app and the PC.
    pub versions: Vec<String>,
    /// The connection test, one line per check.
    pub connection: Vec<String>,
    /// Errors the app showed since it started, oldest first.
    pub errors: Vec<String>,
    pub crashes: String,
    /// The user's own words.
    pub note: String,
}

pub fn write(f: &Facts, scrub: &Scrubber) -> String {
    let list = |v: &[String]| {
        if v.is_empty() {
            "  none\n".to_string()
        } else {
            v.iter()
                .map(|l| format!("  - {}\n", l.trim().replace('\n', "\n    ")))
                .collect()
        }
    };
    let or_none = |s: &str| {
        if s.trim().is_empty() {
            "  none\n".to_string()
        } else {
            s.trim()
                .lines()
                .map(|l| format!("  {l}\n"))
                .collect::<String>()
        }
    };
    let body = format!(
        "What happened (written by you)\n{}\nVersions and this PC\n{}\nConnection to your AI\n{}\nErrors since the app was started\n{}\nCrashes of the app\n{}",
        or_none(&f.note),
        list(&f.versions),
        list(&f.connection),
        list(&f.errors),
        or_none(&f.crashes),
    );
    format!(
        "Vehicle Studio (beta): problem report, {}\n\n\
This file was saved on this PC only. Vehicle Studio has not sent it to anyone.\n\
Read it, delete anything you don't want to share, then post it in our Discord: https://discord.gg/Nbzq9k9Hc3\n\
It holds no API key, photos or models. Your name, folders, project files and web pages are taken out.\n\n{}",
        f.made,
        scrub.clean(&body)
    )
}

/// Note crashes of the app in its data folder, for the next report.
pub fn keep_crashes(dir: PathBuf) {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        use std::io::Write;
        let file = dir.join(CRASH_FILE);
        if std::fs::metadata(&file).is_ok_and(|m| m.len() > CRASH_MAX) {
            let _ = std::fs::remove_file(&file);
        }
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&file)
        {
            let now = vs_project::photos::now().format("%Y-%m-%d %H:%M UTC");
            let _ = writeln!(f, "{now}: {info}");
        }
        before(info);
    }));
}

/// The newest noted crashes.
pub fn crashes(dir: &Path) -> String {
    let text = std::fs::read(dir.join(CRASH_FILE)).unwrap_or_default();
    let text = String::from_utf8_lossy(&text);
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(30)..].join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn windows() -> Scrubber {
        Scrubber::new(
            Path::new(r"C:\Users\Jo Digger\Documents\Vehicle Studio"),
            Some(Path::new(r"C:\Users\Jo Digger")),
            Some("Jo Digger"),
        )
    }

    #[test]
    fn private_things_are_taken_out() {
        let s = windows();
        let key = format!("sk-{}", "ant-api03-AbC_123-xyz");
        for (text, want) in [
            (
                r"couldn't read C:\Users\Jo Digger\Documents\Vehicle Studio\my-secret-truck\photos\ref.jpg: gone".to_string(),
                "couldn't read <project file> gone",
            ),
            (
                r#"{"path":"c:\\Users\\Jo Digger\\Documents\\Vehicle Studio"}"#.to_string(),
                r#"{"path":"<projects folder>"}"#,
            ),
            (r"C:\Users\Jo Digger\AppData\x.exe".into(), r"<home>\AppData\x.exe"),
            (r"D:\Users\Someone Else\x".into(), r"<home>\x"),
            ("at /home/someone/thing".into(), "at <home>/thing"),
            ("hello jo digger".into(), "hello <user>"),
            (format!("key {key} rejected"), "key <key removed> rejected"),
            ("x-api-key: abc123".into(), "<key removed>"),
            ("mail jo@example.co.uk now".into(), "mail <e-mail> now"),
            (
                "GET https://example.com/photos/cat?q=secret failed".into(),
                "GET https://example.com/... failed",
            ),
        ] {
            assert_eq!(s.clean(&text), want, "{text}");
        }
    }

    #[test]
    fn the_report_reads_plainly_and_is_clean() {
        let f = Facts {
            made: "today".into(),
            versions: vec!["App: 0.1.5".into()],
            connection: vec![],
            errors: vec![r"load: C:\Users\Jo Digger\x is broken".into()],
            crashes: String::new(),
            note: "It went black.\nMy name is Jo Digger.".into(),
        };
        let t = write(&f, &windows());
        assert!(t.contains("has not sent it to anyone") && t.contains("App: 0.1.5"));
        assert!(t.contains("It went black."), "{t}");
        assert!(!t.contains("Digger"), "{t}");
    }
}
