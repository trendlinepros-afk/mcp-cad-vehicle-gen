//! "Test connection": whether an AI on this PC can use Vehicle Studio, and
//! if not, what is wrong in plain words.
//!
//! It starts the MCP server the way Claude or ChatGPT would and talks to
//! it, then looks at those apps' own settings files for a wrong path or a
//! typing mistake. It only reads those files.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{json, Value};

/// The name the setup guides give the connection.
pub const SERVER_NAME: &str = "vehicle-studio";
const EXE_STEM: &str = "vehicle-studio-mcp";
/// The first start can be slow: Windows checks a new program first.
const START_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Ok,
    /// Not set up, which is fine if this AI isn't the one being used.
    Info,
    Warn,
    Bad,
}

/// One line of the test's result.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Check {
    pub title: String,
    pub state: State,
    pub message: String,
    /// What to do about it.
    pub fix: Option<String>,
}

fn check(title: &str, state: State, message: impl Into<String>, fix: Option<&str>) -> Check {
    Check {
        title: title.into(),
        state,
        message: message.into(),
        fix: fix.map(str::to_owned),
    }
}

/// Where the AI apps keep their settings.
#[derive(Debug, Clone, Default)]
pub struct Places {
    /// Claude Desktop's `claude_desktop_config.json` (the Microsoft Store
    /// version keeps its own copy).
    pub claude: Vec<PathBuf>,
    /// The `config.toml` the ChatGPT desktop app shares with Codex.
    pub chatgpt: Option<PathBuf>,
}

impl Places {
    pub fn on_this_pc() -> Self {
        const FILE: &str = "claude_desktop_config.json";
        let mut claude: Vec<PathBuf> = dirs::config_dir()
            .map(|d| d.join("Claude").join(FILE))
            .into_iter()
            .collect();
        // Store apps get a private copy of the roaming folder.
        if let Some(packages) = dirs::data_local_dir().map(|d| d.join("Packages")) {
            for e in std::fs::read_dir(packages).into_iter().flatten().flatten() {
                if e.file_name().to_string_lossy().starts_with("Claude") {
                    claude.push(e.path().join("LocalCache/Roaming/Claude").join(FILE));
                }
            }
        }
        let chatgpt = std::env::var_os("CODEX_HOME")
            .map(PathBuf::from)
            .or_else(|| dirs::home_dir().map(|h| h.join(".codex")))
            .map(|d| d.join("config.toml"));
        Places { claude, chatgpt }
    }
}

/// Run every check. `exe` is the MCP server beside the app, if it's there.
pub fn test(exe: Option<&Path>, projects_root: &Path, places: &Places) -> Vec<Check> {
    vec![
        server(exe),
        projects(projects_root),
        claude(exe, &places.claude),
        chatgpt(exe, places.chatgpt.as_deref()),
    ]
}

// ---- The server itself ------------------------------------------------------

fn server(exe: Option<&Path>) -> Check {
    const TITLE: &str = "Vehicle Studio's connector";
    let Some(exe) = exe else {
        return check(
            TITLE,
            State::Bad,
            "The connector (vehicle-studio-mcp.exe) is missing from the folder Vehicle Studio is installed in, so no AI can connect.",
            Some("Install Vehicle Studio again. If it goes missing again, your antivirus is probably removing it: look in its quarantine list and allow the file."),
        );
    };
    match try_server(exe, START_TIMEOUT) {
        Ok(tools) => check(
            TITLE,
            State::Ok,
            format!("It starts and answers, with {tools} tools for your AI to use."),
            None,
        ),
        Err((message, fix)) => check(TITLE, State::Bad, message, Some(&fix)),
    }
}

/// Start the server, shake hands and list its tools. Returns how many.
fn try_server(exe: &Path, timeout: Duration) -> Result<usize, (String, String)> {
    let mut cmd = Command::new(exe);
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = cmd.spawn().map_err(|e| {
        let (what, fix) = match e.kind() {
            std::io::ErrorKind::NotFound => (
                "the file is gone".to_string(),
                "Install Vehicle Studio again.",
            ),
            std::io::ErrorKind::PermissionDenied => (
                "Windows or your antivirus blocked it".to_string(),
                "Allow vehicle-studio-mcp.exe in your antivirus, then test again.",
            ),
            _ => (
                e.to_string(),
                "Restart the PC and test again. If it still fails, install Vehicle Studio again.",
            ),
        };
        (
            format!("The connector is installed but can't be started: {what}."),
            fix.to_string(),
        )
    })?;

    let (tx, rx) = std::sync::mpsc::channel();
    if let Some(out) = child.stdout.take() {
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
    }
    let mut stdin = child.stdin.take();
    if let Some(i) = stdin.as_mut() {
        // A server that already died is reported below, by its missing answer.
        for m in [
            json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize",
                    "params": { "protocolVersion": crate::SUPPORTED[0], "capabilities": {},
                                "clientInfo": { "name": "vehicle-studio-test", "version": "1" } } }),
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
            json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
        ] {
            let _ = writeln!(i, "{m}");
        }
        let _ = i.flush();
    }

    let until = Instant::now() + timeout;
    let mut result = None;
    let mut junk = None;
    while let Ok(line) = rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
        let Ok(v) = serde_json::from_str::<Value>(&line) else {
            junk.get_or_insert(line);
            continue;
        };
        if v["id"] == 2 {
            result = v["result"]["tools"].as_array().map(|t| t.len());
            break;
        }
    }
    drop(stdin);
    let mut exited = child.try_wait().ok().flatten();
    if result.is_none() && Instant::now() < until {
        // Its output closed before the time was up: it is ending, and the
        // system says so a moment later.
        let soon = Instant::now() + Duration::from_secs(1);
        while exited.is_none() && Instant::now() < soon {
            std::thread::sleep(Duration::from_millis(10));
            exited = child.try_wait().ok().flatten();
        }
    }
    let _ = child.kill();
    let _ = child.wait();

    const AGAIN: &str = "Install Vehicle Studio again, then test again.";
    match (result, exited) {
        (Some(n), _) if n > 0 => Ok(n),
        (_, Some(status)) => Err(match status.code() {
            // STATUS_DLL_NOT_FOUND
            Some(c) if c as u32 == 0xC000_0135 => (
                "The connector stops at once because a Windows system file it needs is missing (the Visual C++ runtime).".into(),
                "Install the newest Vehicle Studio, which no longer needs it.".into(),
            ),
            code => (
                format!(
                    "The connector starts but stops at once{}.",
                    code.map(|c| format!(" (code {c})")).unwrap_or_default()
                ),
                AGAIN.into(),
            ),
        }),
        _ if junk.is_some() => Err((
            "The connector starts but gives answers that make no sense.".into(),
            AGAIN.into(),
        )),
        _ => Err((
            format!(
                "The connector starts but doesn't answer within {} seconds.",
                timeout.as_secs()
            ),
            "Your antivirus may still be checking it: wait a minute and test again. If it stays like this, restart the PC.".into(),
        )),
    }
}

// ---- The projects folder ----------------------------------------------------

fn projects(root: &Path) -> Check {
    const TITLE: &str = "Projects folder";
    let probe = root.join(format!(".write-test-{}", std::process::id()));
    let wrote = std::fs::create_dir_all(root).and_then(|_| std::fs::write(&probe, b"test"));
    let _ = std::fs::remove_file(&probe);
    match wrote {
        Ok(()) => check(
            TITLE,
            State::Ok,
            format!(
                "Machines are saved in {}, and it can be written to.",
                root.display()
            ),
            None,
        ),
        Err(e) => check(
            TITLE,
            State::Bad,
            format!(
                "Vehicle Studio can't save in {}, so your AI can't build anything there: {e}.",
                root.display()
            ),
            Some("Check that the disk isn't full. If Windows Security has \"Controlled folder access\" on, allow Vehicle Studio and vehicle-studio-mcp.exe there."),
        ),
    }
}

// ---- Settings files of the AI apps --------------------------------------------

/// The command each server entry runs, for entries that mean this app: by
/// name, or by the program they start.
fn ours<'a>(entries: impl Iterator<Item = (&'a str, Option<&'a str>)>) -> Option<String> {
    let mut named = None;
    for (name, command) in entries {
        let command = command.unwrap_or("").trim().trim_matches('"');
        let file = command.rsplit(['/', '\\']).next().unwrap_or("");
        if file.to_lowercase().starts_with(EXE_STEM) {
            return Some(command.to_string());
        }
        if name.eq_ignore_ascii_case(SERVER_NAME) {
            named = Some(command.to_string());
        }
    }
    named
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// Judge the path an AI app has for the connector.
fn path_check(title: &str, app: &str, command: &str, exe: Option<&Path>) -> Check {
    let path = Path::new(command);
    if command.is_empty() {
        return check(
            title,
            State::Bad,
            format!(
                "{app} has an entry for Vehicle Studio, but it doesn't say which program to start."
            ),
            Some("Follow the setup guide again."),
        );
    }
    if !path.is_file() {
        return check(
            title,
            State::Bad,
            format!(
                "{app} looks for the connector in the wrong place: there is no file at {command}."
            ),
            Some("Follow the setup guide again: it has the right place to copy."),
        );
    }
    if exe.is_some_and(|e| !same_file(e, path)) {
        return check(
            title,
            State::Warn,
            format!("{app} is set up, but with another copy of Vehicle Studio: {command}. It may be an old version."),
            Some("If you didn't mean that, follow the setup guide again to use this copy."),
        );
    }
    check(
        title,
        State::Ok,
        format!("{app} is set up with the right place. If it doesn't show Vehicle Studio yet, quit {app} completely (also from the icons beside the clock) and open it again."),
        None,
    )
}

fn claude(exe: Option<&Path>, files: &[PathBuf]) -> Check {
    const TITLE: &str = "Claude Desktop";
    const FILE: &str = "claude_desktop_config.json";
    let mut found = None;
    for f in files {
        let Ok(text) = std::fs::read_to_string(f) else {
            continue;
        };
        let text = text.trim_start_matches('\u{feff}');
        if text.trim().is_empty() {
            continue;
        }
        let v: Value = match serde_json::from_str(text) {
            Ok(v) => v,
            Err(e) => {
                let slashes = e.to_string().contains("escape");
                return check(
                    TITLE,
                    State::Bad,
                    format!(
                        "Claude Desktop's settings file ({FILE}) has a typing mistake on line {}, so Claude can't read any of it{}.",
                        e.line(),
                        if slashes { ": in a path, every \\ must be written twice, like C:\\\\Games" } else { "" }
                    ),
                    Some("Correct that line, or remove the Vehicle Studio part from the file and use the \"Add to Claude Desktop\" button instead."),
                );
            }
        };
        let command = v["mcpServers"]
            .as_object()
            .and_then(|m| ours(m.iter().map(|(k, s)| (k.as_str(), s["command"].as_str()))));
        if let Some(c) = command {
            let c = path_check(TITLE, "Claude Desktop", &c, exe);
            // Two copies of the settings: the one that works counts.
            if c.state == State::Ok {
                return c;
            }
            found.get_or_insert(c);
        }
    }
    found.unwrap_or_else(|| {
        check(
            TITLE,
            State::Info,
            "Not in Claude Desktop's settings file. That's right if you used the \"Add to Claude Desktop\" button (Claude keeps that to itself, so it can't be checked from here), or if you don't use Claude.",
            Some("To see it in Claude Desktop: click + under the message box, then Connectors. Vehicle Studio should be in the list."),
        )
    })
}

fn chatgpt(exe: Option<&Path>, file: Option<&Path>) -> Check {
    const TITLE: &str = "ChatGPT desktop app";
    let none = || {
        check(
            TITLE,
            State::Info,
            "Not set up in the ChatGPT desktop app. That's fine if you don't use ChatGPT.",
            Some("To set it up, follow the ChatGPT guide."),
        )
    };
    let Some(text) = file.and_then(|f| std::fs::read_to_string(f).ok()) else {
        return none();
    };
    let table: toml::Table = match text.trim_start_matches('\u{feff}').parse() {
        Ok(t) => t,
        Err(e) => {
            let e: toml::de::Error = e;
            let line = e
                .span()
                .map(|s| text[..s.start.min(text.len())].matches('\n').count() + 1);
            return check(
                TITLE,
                State::Bad,
                format!(
                    "The ChatGPT app's settings file (config.toml) has a typing mistake{}, so it can't be read.",
                    line.map(|l| format!(" on line {l}")).unwrap_or_default()
                ),
                Some("Correct that line, or remove what was added last."),
            );
        }
    };
    let Some(servers) = table.get("mcp_servers").and_then(|s| s.as_table()) else {
        return none();
    };
    let command = ours(
        servers
            .iter()
            .map(|(k, s)| (k.as_str(), s.get("command").and_then(|c| c.as_str()))),
    );
    let Some(command) = command else {
        return none();
    };
    let off = servers.iter().any(|(k, s)| {
        k.eq_ignore_ascii_case(SERVER_NAME)
            && s.get("enabled").and_then(|e| e.as_bool()) == Some(false)
    });
    if off {
        return check(
            TITLE,
            State::Bad,
            "Vehicle Studio is set up in the ChatGPT app but switched off.",
            Some("In the ChatGPT app: Settings, MCP servers, switch vehicle-studio on, then Restart."),
        );
    }
    path_check(TITLE, "The ChatGPT app", &command, exe)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("vs-connect-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_missing_server_is_said_plainly() {
        let c = server(None);
        assert_eq!(c.state, State::Bad);
        assert!(c.message.contains("missing"), "{}", c.message);
        let d = dir("gone");
        let c = server(Some(&d.join("vehicle-studio-mcp")));
        assert_eq!(c.state, State::Bad);
        assert!(c.message.contains("can't be started"), "{}", c.message);
        let _ = std::fs::remove_dir_all(d);
    }

    #[cfg(unix)]
    #[test]
    fn servers_that_stop_hang_or_babble_are_told_apart() {
        use std::os::unix::fs::PermissionsExt;
        let d = dir("fake");
        let run = |name: &str, body: &str| {
            let f = d.join(name);
            std::fs::write(&f, format!("#!/bin/sh\n{body}\n")).unwrap();
            std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
            // (Another test starting a program just then can hold the file
            // open for a moment: "text file busy".)
            for _ in 0..50 {
                match try_server(&f, Duration::from_secs(2)) {
                    Err(e) if e.0.contains("busy") => std::thread::sleep(Duration::from_millis(20)),
                    other => return other,
                }
            }
            panic!("the test program stayed busy")
        };
        assert!(run("stops", "exit 3")
            .unwrap_err()
            .0
            .contains("stops at once"));
        assert!(run("hangs", "exec sleep 30")
            .unwrap_err()
            .0
            .contains("doesn't answer"));
        assert!(run("babbles", "echo hello; exec sleep 30")
            .unwrap_err()
            .0
            .contains("make no sense"));
        assert_eq!(
            run(
                "works",
                r#"echo '{"id":1,"result":{}}'; echo '{"id":2,"result":{"tools":[{},{}]}}'; exec sleep 30"#
            ),
            Ok(2)
        );
        let plain = d.join("not-a-program");
        std::fs::write(&plain, "x").unwrap();
        assert!(try_server(&plain, Duration::from_secs(2))
            .unwrap_err()
            .0
            .contains("blocked"));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn claude_settings_mistakes_are_found() {
        let d = dir("claude");
        let exe = d.join("vehicle-studio-mcp.exe");
        std::fs::write(&exe, "x").unwrap();
        let old = d.join("old").join("vehicle-studio-mcp.exe");
        std::fs::create_dir_all(old.parent().unwrap()).unwrap();
        std::fs::write(&old, "x").unwrap();
        let f = d.join("claude_desktop_config.json");
        let with = |text: &str| {
            std::fs::write(&f, text).unwrap();
            claude(Some(&exe), std::slice::from_ref(&f))
        };
        let entry = |p: &Path| {
            json!({ "mcpServers": { "other": { "command": "npx" }, "vehicle-studio": { "command": p } } })
                .to_string()
        };
        assert_eq!(claude(Some(&exe), &[]).state, State::Info);
        assert_eq!(with("{}").state, State::Info);
        assert_eq!(
            with(r#"{"mcpServers":{"other":{"command":"npx"}}}"#).state,
            State::Info
        );
        assert_eq!(with(&entry(&exe)).state, State::Ok);
        assert_eq!(with(&format!("\u{feff}{}", entry(&exe))).state, State::Ok);
        assert_eq!(with(&entry(&old)).state, State::Warn);
        let wrong = with(&entry(&d.join("nowhere.exe")));
        assert_eq!(wrong.state, State::Bad);
        assert!(wrong.message.contains("wrong place"), "{}", wrong.message);
        let slashes = with(r#"{"mcpServers":{"vehicle-studio":{"command":"C:\Games\x.exe"}}}"#);
        assert_eq!(slashes.state, State::Bad);
        assert!(
            slashes.message.contains("written twice"),
            "{}",
            slashes.message
        );
        let comma = with("{\n\"mcpServers\": {},\n}");
        assert!(comma.message.contains("line 3"), "{}", comma.message);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn chatgpt_settings_mistakes_are_found() {
        let d = dir("chatgpt");
        let exe = d.join("vehicle-studio-mcp.exe");
        std::fs::write(&exe, "x").unwrap();
        let f = d.join("config.toml");
        let with = |text: &str| {
            std::fs::write(&f, text).unwrap();
            chatgpt(Some(&exe), Some(&f))
        };
        assert_eq!(chatgpt(Some(&exe), Some(&f)).state, State::Info);
        let good = format!(
            "model = \"x\"\n[mcp_servers.vehicle-studio]\ncommand = {}\n",
            json!(exe)
        );
        assert_eq!(with(&good).state, State::Ok);
        assert_eq!(with(&format!("{good}enabled = false\n")).state, State::Bad);
        assert_eq!(
            with("[mcp_servers.vehicle-studio]\ncommand = 'C:\\nowhere.exe'\n").state,
            State::Bad
        );
        let bad = with("a = 1\nb = = 2\n");
        assert_eq!(bad.state, State::Bad);
        assert!(bad.message.contains("line 2"), "{}", bad.message);
        let _ = std::fs::remove_dir_all(d);
    }
}
