//! Vehicle Studio desktop shell. The UI talks to the core through the
//! commands below; each returns structured data or a readable error string.

mod bundle;
mod report;

use std::path::PathBuf;
use std::sync::Mutex;

use serde::Serialize;
use tauri::Manager;
use vs_parts::{excavator, Machine};
use vs_project::{MachineClass, Project, MACHINE_FILE};

struct AppState {
    projects_root: PathBuf,
    worker: Mutex<vs_build::Worker>,
    dll_dir: Option<PathBuf>,
    /// The tool layer the chat assistant drives (same tools as MCP).
    tools: Mutex<Option<vs_mcp::tools::Server>>,
    /// Spec research per project: runs in the background, whatever page
    /// the user is on.
    research: Mutex<std::collections::HashMap<PathBuf, ResearchJob>>,
    /// Projects whose chat run is going right now (this session).
    chat_running: Mutex<std::collections::HashSet<PathBuf>>,
    /// The problem report saved last, for "Show the file".
    last_report: Mutex<Option<PathBuf>>,
}

/// Runs that didn't end because the app closed (power cut, crash).
#[derive(Serialize)]
struct InterruptedRuns {
    chat: Option<vs_project::runs::RunMarker>,
    research: Option<vs_project::runs::RunMarker>,
}

/// Runs of this project left unfinished by an earlier session (not ones
/// going now).
#[tauri::command]
fn interrupted_runs(state: tauri::State<'_, AppState>, path: PathBuf) -> InterruptedRuns {
    use vs_project::runs::{load, RunKind};
    let chat_now = state
        .chat_running
        .lock()
        .map(|s| s.contains(&path))
        .unwrap_or(true);
    let research_now = state
        .research
        .lock()
        .map(|j| j.get(&path).is_some_and(|j| j.running))
        .unwrap_or(true);
    InterruptedRuns {
        chat: (!chat_now).then(|| load(&path, RunKind::Chat)).flatten(),
        research: (!research_now)
            .then(|| load(&path, RunKind::Research))
            .flatten(),
    }
}

/// The steps of the project's chat run (going now or interrupted), for
/// the live activity log.
#[tauri::command]
fn run_log(path: PathBuf) -> Option<vs_project::runs::RunMarker> {
    vs_project::runs::load(&path, vs_project::runs::RunKind::Chat)
}

/// Forget an interrupted run (the user chose not to resume it).
#[tauri::command]
fn dismiss_run(path: PathBuf, kind: vs_project::runs::RunKind) {
    vs_project::runs::finish(&path, kind);
}

/// A project's spec research: running, or how the last run ended.
#[derive(Clone, Serialize)]
struct ResearchJob {
    path: PathBuf,
    running: bool,
    /// Seconds since the Unix epoch.
    started: u64,
    /// Result summary or error, once finished.
    message: Option<String>,
    failed: bool,
    /// What this run has spent so far and its limit (USD, list prices).
    spent_usd: f64,
    limit_usd: f64,
    /// Why the run ended ("stopped at the $3.00 limit", ...), once it has.
    stop_reason: Option<String>,
}

#[derive(Serialize)]
struct AppInfo {
    version: String,
    projects_root: PathBuf,
    kernel: &'static str,
}

#[derive(Serialize)]
struct ProjectList {
    projects: Vec<Project>,
    broken: Vec<BrokenProject>,
}

#[derive(Serialize)]
struct BrokenProject {
    path: PathBuf,
    error: String,
}

#[tauri::command]
fn app_info(app: tauri::AppHandle, state: tauri::State<'_, AppState>) -> AppInfo {
    AppInfo {
        version: app.package_info().version.to_string(),
        projects_root: state.projects_root.clone(),
        kernel: "OpenCascade (worker) when installed, preview otherwise",
    }
}

#[tauri::command]
fn list_projects(state: tauri::State<'_, AppState>) -> Result<ProjectList, String> {
    let listing = vs_project::list(&state.projects_root).map_err(|e| e.to_string())?;
    Ok(ProjectList {
        projects: listing.projects,
        broken: listing
            .broken
            .into_iter()
            .map(|(path, error)| BrokenProject { path, error })
            .collect(),
    })
}

#[tauri::command]
fn create_project(
    state: tauri::State<'_, AppState>,
    name: String,
    machine_class: MachineClass,
    make: Option<String>,
    model: Option<String>,
    variant: Option<String>,
) -> Result<Project, String> {
    let mut p =
        Project::create(&state.projects_root, &name, machine_class).map_err(|e| e.to_string())?;
    if make.is_some() || model.is_some() || variant.is_some() {
        p.set_identity(
            make.as_deref().unwrap_or(""),
            model.as_deref().unwrap_or(""),
            variant.as_deref().unwrap_or(""),
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(p)
}

#[tauri::command]
fn set_identity(
    path: PathBuf,
    make: String,
    model: String,
    variant: String,
) -> Result<Project, String> {
    let mut p = Project::open(&path).map_err(|e| e.to_string())?;
    p.set_identity(&make, &model, &variant)
        .map_err(|e| e.to_string())?;
    Ok(p)
}

// ---- Claude API key (Windows credential store) ---------------------------

fn key_entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new("vehicle-studio", "anthropic-api-key").map_err(|e| e.to_string())
}

fn api_key() -> Result<String, String> {
    key_entry()?
        .get_password()
        .map_err(|_| "add your Claude API key in settings first".to_string())
}

#[tauri::command]
fn api_key_status() -> bool {
    api_key().is_ok()
}

#[tauri::command]
fn set_api_key(key: String) -> Result<(), String> {
    let key = key.trim();
    if key.is_empty() {
        return key_entry()?.delete_credential().map_err(|e| e.to_string());
    }
    key_entry()?.set_password(key).map_err(|e| e.to_string())
}

/// When the project's files last changed (ms), so the UI can pick up edits
/// Claude makes over MCP while the app is open.
#[tauri::command]
fn project_stamp(path: PathBuf) -> u64 {
    [
        vs_project::PROJECT_FILE,
        MACHINE_FILE,
        vs_project::SPEC_FILE,
        vs_project::TEXTURE_FILE,
        vs_project::pins::PINS_FILE,
        vs_project::chat::CHAT_FILE,
        "photos/sources.json",
        "textures/index.json",
        vs_project::usage::USAGE_FILE,
    ]
    .iter()
    .filter_map(|f| {
        std::fs::metadata(path.join(f))
            .and_then(|m| m.modified())
            .ok()
    })
    .filter_map(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
    .map(|d| d.as_millis() as u64)
    .max()
    .unwrap_or(0)
}

/// Claude API spend for this project (USD, list prices).
#[tauri::command]
fn project_usage(path: PathBuf) -> vs_project::usage::Summary {
    vs_project::usage::summary(&path)
}

/// The most one chat message may spend for this project (USD).
#[tauri::command]
fn chat_limit(path: PathBuf) -> f64 {
    vs_project::usage::chat_limit(&path)
}

#[tauri::command]
fn set_chat_limit(path: PathBuf, usd: f64) -> Result<f64, String> {
    vs_project::usage::set_chat_limit(&path, usd)
}

// ---- Pins -------------------------------------------------------------------

#[tauri::command]
fn list_pins(path: PathBuf) -> Vec<vs_project::pins::Pin> {
    vs_project::pins::load(&path).pins
}

#[tauri::command]
fn add_pin(path: PathBuf, pin: vs_project::pins::NewPin) -> Result<vs_project::pins::Pin, String> {
    vs_project::pins::add(&path, pin).map_err(|e| e.to_string())
}

#[tauri::command]
fn update_pin(
    path: PathBuf,
    id: String,
    update: vs_project::pins::PinUpdate,
) -> Result<vs_project::pins::Pin, String> {
    vs_project::pins::update(&path, &id, update)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("no pin {id}"))
}

#[tauri::command]
fn delete_pin(path: PathBuf, id: String) -> Result<bool, String> {
    vs_project::pins::remove(&path, &id).map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct McpInfo {
    /// The MCP server executable installed beside the app.
    command: Option<PathBuf>,
    claude_desktop_config: String,
    claude_code_command: String,
    /// For the ChatGPT desktop app's `config.toml` (shared with Codex).
    chatgpt_config: String,
}

/// The MCP server installed beside the app, if it's there.
fn mcp_exe() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let server = exe.parent()?.join(MCP_EXE);
    server.is_file().then_some(server)
}

const MCP_EXE: &str = if cfg!(windows) {
    "vehicle-studio-mcp.exe"
} else {
    "vehicle-studio-mcp"
};

/// How to connect Claude Desktop or Claude Code to this app over MCP.
#[tauri::command]
fn mcp_info() -> McpInfo {
    let command = mcp_exe();
    let shown = command
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| format!("<install folder>\\{MCP_EXE}"));
    McpInfo {
        claude_desktop_config: serde_json::to_string_pretty(&serde_json::json!({
            "mcpServers": { "vehicle-studio": { "command": shown } }
        }))
        .unwrap_or_default(),
        claude_code_command: format!("claude mcp add vehicle-studio -- \"{shown}\""),
        // A JSON string is a valid TOML string too. Baking textures takes
        // minutes, longer than a tool may take by default.
        chatgpt_config: format!(
            "[mcp_servers.vehicle-studio]\ncommand = {}\ntool_timeout_sec = 900\n",
            serde_json::json!(shown)
        ),
        command,
    }
}

/// Make the Claude Desktop extension from the installed files and open it:
/// Claude Desktop then asks whether to install it. Returns its path.
#[tauri::command]
async fn add_to_claude(app: tauri::AppHandle) -> Result<String, String> {
    let version = app.package_info().version.to_string();
    let file = app
        .path()
        .app_local_data_dir()
        .map_err(|e| e.to_string())?
        .join("vehicle-studio.mcpb");
    tauri::async_runtime::spawn_blocking(move || {
        let server = mcp_exe().ok_or(
            "The connector is missing from the install folder. Install Vehicle Studio again.",
        )?;
        let bytes = bundle::mcpb(server.parent().ok_or("no install folder")?, &version)?;
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        std::fs::write(&file, bytes).map_err(|e| format!("couldn't save the extension: {e}"))?;
        open_with_system(&file, false)?;
        Ok(file.display().to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Open a file with its own program, or show it in its folder.
fn open_with_system(file: &std::path::Path, show: bool) -> Result<(), String> {
    let mut cmd;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd = std::process::Command::new("explorer.exe");
        if show {
            cmd.raw_arg(format!("/select,\"{}\"", file.display()));
        } else {
            cmd.arg(file);
        }
    }
    #[cfg(not(windows))]
    {
        cmd = std::process::Command::new(if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        });
        cmd.arg(if show {
            file.parent().unwrap_or(file)
        } else {
            file
        });
    }
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("couldn't open {}: {e}", file.display()))
}

/// Start the connector and look at the AI apps' settings: what works and
/// what doesn't, in plain words.
#[tauri::command]
async fn test_connection(app: tauri::AppHandle) -> Result<Vec<vs_mcp::connect::Check>, String> {
    let root = app.state::<AppState>().projects_root.clone();
    tauri::async_runtime::spawn_blocking(move || {
        vs_mcp::connect::test(
            mcp_exe().as_deref(),
            &root,
            &vs_mcp::connect::Places::on_this_pc(),
        )
    })
    .await
    .map_err(|e| e.to_string())
}

// ---- Licences and problem reports ---------------------------------------------

/// The licence texts shipped beside the app, built in so they always open.
#[tauri::command]
fn licence_text(which: String) -> Result<&'static str, String> {
    Ok(match which.as_str() {
        "own" => include_str!("../../../LICENSE.txt"),
        "third-party" => include_str!("../../../THIRD-PARTY-LICENSES.md"),
        "lgpl" => include_str!("../licenses/LICENSE_LGPL_21.txt"),
        "occt-exception" => include_str!("../licenses/OCCT_LGPL_EXCEPTION.txt"),
        other => return Err(format!("no licence text `{other}`")),
    })
}

/// What the window knows for a problem report.
#[derive(serde::Deserialize)]
struct WindowFacts {
    /// "Label: value" lines (browser engine, graphics card, screen).
    about: Vec<String>,
    /// Errors shown since the app started.
    errors: Vec<String>,
    note: String,
}

#[derive(Serialize)]
struct SavedReport {
    path: PathBuf,
    text: String,
}

fn windows_version() -> String {
    #[cfg(windows)]
    {
        let v = windows_version::OsVersion::current();
        // Windows 11 still calls itself 10; its builds start at 22000.
        let name = if v.build >= 22000 {
            "11"
        } else {
            "10 or older"
        };
        format!("Windows {name} ({}.{}.{})", v.major, v.minor, v.build)
    }
    #[cfg(not(windows))]
    std::env::consts::OS.to_string()
}

/// Save a problem report the user can read (on the desktop, else in the
/// projects folder). Sends nothing.
#[tauri::command]
async fn save_problem_report(
    app: tauri::AppHandle,
    window: WindowFacts,
) -> Result<SavedReport, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let root = state.projects_root.clone();
        let paths = app.path();
        let now = vs_project::photos::now();
        let mut versions = vec![
            format!("Vehicle Studio: {}", app.package_info().version),
            format!("System: {} ({})", windows_version(), std::env::consts::ARCH),
            format!(
                "WebView2: {}",
                tauri::webview_version().unwrap_or_else(|e| format!("unknown ({e})"))
            ),
        ];
        let worker = match state.worker.try_lock() {
            Ok(w) => w
                .last_problem
                .clone()
                .unwrap_or_else(|| "no problem".into()),
            Err(_) => "busy".into(),
        };
        versions.push(format!("CAD engine: {worker}"));
        versions.extend(window.about.into_iter().take(20));
        let connection = vs_mcp::connect::test(
            mcp_exe().as_deref(),
            &root,
            &vs_mcp::connect::Places::on_this_pc(),
        )
        .into_iter()
        .map(|c| format!("{} [{:?}]: {}", c.title, c.state, c.message))
        .collect();
        let short = |e: &String| e.chars().take(600).collect::<String>();
        let facts = report::Facts {
            made: now.format("%Y-%m-%d %H:%M UTC").to_string(),
            versions,
            connection,
            errors: window
                .errors
                .iter()
                .rev()
                .take(50)
                .rev()
                .map(short)
                .collect(),
            crashes: paths
                .app_local_data_dir()
                .map(|d| report::crashes(&d))
                .unwrap_or_default(),
            note: window.note.chars().take(4000).collect(),
        };
        let scrub = report::Scrubber::for_this_pc(&root, paths.home_dir().ok());
        let text = report::write(&facts, &scrub);
        let name = format!("vehicle-studio-problem-{}.txt", now.format("%Y%m%d-%H%M%S"));
        // Windows line ends, so any editor shows it right.
        let bytes = text.replace('\n', "\r\n");
        let folders = [paths.desktop_dir().ok(), Some(root)];
        let mut last = "no folder to save it in".to_string();
        for dir in folders.into_iter().flatten().filter(|d| d.is_dir()) {
            let path = dir.join(&name);
            match std::fs::write(&path, &bytes) {
                Ok(()) => {
                    if let Ok(mut l) = state.last_report.lock() {
                        *l = Some(path.clone());
                    }
                    return Ok(SavedReport { path, text });
                }
                Err(e) => last = e.to_string(),
            }
        }
        Err(format!("couldn't save the report: {last}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Show the report saved last in its folder.
#[tauri::command]
fn show_problem_report(state: tauri::State<'_, AppState>) -> Result<(), String> {
    let path = state.last_report.lock().ok().and_then(|p| p.clone());
    open_with_system(&path.ok_or("no report saved yet")?, true)
}

/// Where players bring their problem reports.
const DISCORD: &str = "https://discord.gg/Nbzq9k9Hc3";

/// Open the Discord in the user's own browser.
#[tauri::command]
fn open_discord() -> Result<(), String> {
    open_with_system(std::path::Path::new(DISCORD), false)
}

// ---- Spec research ----------------------------------------------------------

/// Look up the machine's real dimensions from its make and model, and save
/// them (with sources) in the project's spec.json.
#[derive(Serialize)]
struct ResearchResult {
    spec: vs_research::MachineSpec,
    /// Reference photos downloaded into the project.
    photos_saved: Vec<String>,
    photos_skipped: usize,
    stop_reason: String,
    spent_usd: f64,
}

/// Start researching the project's make and model in the background (or
/// report the run already going). Emits `research-status` when it starts
/// and when it ends; switching pages doesn't stop it.
#[tauri::command]
fn start_research(app: tauri::AppHandle, path: PathBuf) -> Result<ResearchJob, String> {
    use tauri::Emitter;
    let state = app.state::<AppState>();
    let job = {
        let mut jobs = state
            .research
            .lock()
            .map_err(|_| "research state poisoned")?;
        if let Some(j) = jobs.get(&path).filter(|j| j.running) {
            return Ok(j.clone());
        }
        let job = ResearchJob {
            path: path.clone(),
            running: true,
            started: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
            message: None,
            failed: false,
            spent_usd: 0.0,
            limit_usd: vs_research::memory::load(&path).budget_usd,
            stop_reason: None,
        };
        jobs.insert(path.clone(), job.clone());
        job
    };
    let _ = app.emit("research-status", job.clone());
    let _ = vs_project::runs::start(&path, vs_project::runs::RunKind::Research, "spec research");
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        // In its own task, so a panic ends the job as failed instead of
        // leaving it "running" forever.
        let inner = tauri::async_runtime::spawn(research_spec(handle.clone(), path.clone()));
        let result = match inner.await {
            Ok(r) => r,
            Err(e) => Err(format!("research stopped unexpectedly: {e}")),
        };
        vs_project::runs::finish(&path, vs_project::runs::RunKind::Research);
        let state = handle.state::<AppState>();
        let done = {
            let mut jobs = state.research.lock().unwrap_or_else(|e| e.into_inner());
            let Some(j) = jobs.get_mut(&path) else { return };
            j.running = false;
            match result {
                Ok(r) => {
                    j.spent_usd = r.spent_usd;
                    j.stop_reason = Some(r.stop_reason.clone());
                    let n = r.photos_saved.len();
                    j.message = Some(format!(
                        "Found {} values and {n} reference photo{}{}. Claude uses it when designing the model.",
                        r.spec.values.len(),
                        if n == 1 { "" } else { "s" },
                        if n < 5 { " (fewer than 5 usable: paste or browse more in Photos)" } else { "" },
                    ));
                }
                Err(e) => {
                    j.failed = true;
                    j.message = Some(e);
                }
            }
            j.clone()
        };
        let _ = handle.emit("research-status", done);
    });
    Ok(job)
}

/// The project's research run, if one was started this session.
#[tauri::command]
fn research_status(state: tauri::State<'_, AppState>, path: PathBuf) -> Option<ResearchJob> {
    state.research.lock().ok()?.get(&path).cloned()
}

/// The project's spending limit per research run (USD).
#[tauri::command]
fn research_budget(path: PathBuf) -> f64 {
    vs_research::memory::load(&path).budget_usd
}

#[tauri::command]
fn set_research_budget(path: PathBuf, usd: f64) -> Result<f64, String> {
    vs_research::memory::set_budget(&path, usd).map(|m| m.budget_usd)
}

async fn research_spec(app: tauri::AppHandle, path: PathBuf) -> Result<ResearchResult, String> {
    let project = Project::open(&path).map_err(|e| e.to_string())?;
    let (Some(make), Some(model)) = (project.meta.make.clone(), project.meta.model.clone()) else {
        return Err("enter the machine's make and model first".into());
    };
    let req = vs_research::ResearchRequest {
        make,
        model,
        variant: project.meta.variant.clone(),
        class: Some(format!("{:?}", project.meta.machine_class).to_lowercase()),
    };
    let key = api_key()?;
    let outcome = vs_research::claude::research(
        &key,
        &path,
        &req,
        vs_research::claude::DEFAULT_MODEL,
        &mut |u| {
            let _ = vs_project::usage::record(&path, u);
        },
        &mut |p| {
            // Live spend for the status line.
            use tauri::Emitter;
            let state = app.state::<AppState>();
            let job = {
                let mut jobs = state.research.lock().unwrap_or_else(|e| e.into_inner());
                jobs.get_mut(&path).map(|j| {
                    j.spent_usd = p.spent_usd;
                    j.limit_usd = p.limit_usd;
                    j.clone()
                })
            };
            if let Some(job) = job {
                let _ = app.emit("research-status", job);
            }
        },
    )
    .await?;
    let spec = outcome.spec;
    // Keep an earlier spec if this run found nothing at all.
    if !spec.values.is_empty() || !path.join(vs_project::SPEC_FILE).exists() {
        vs_project::write_json(&path.join(vs_project::SPEC_FILE), &spec)
            .map_err(|e| e.to_string())?;
    }
    // Reference photos of the real machine to build from: up to 10.
    let have = vs_project::photos::list(&path).len();
    let got = vs_research::images::download(
        &path,
        &spec.reference_images,
        10usize.saturating_sub(have),
        "research",
    )
    .await;
    // No model is made here: Claude designs it from scratch from the photos
    // and this spec.
    Ok(ResearchResult {
        stop_reason: outcome.stop.describe(outcome.limit_usd),
        spent_usd: outcome.spent_usd,
        spec,
        photos_skipped: got.skipped.len(),
        photos_saved: got.saved,
    })
}

/// The researched spec saved in the project, if any.
#[tauri::command]
fn load_spec(path: PathBuf) -> Option<vs_research::MachineSpec> {
    vs_project::read_json(&path.join(vs_project::SPEC_FILE)).ok()
}

#[tauri::command]
fn rename_project(path: PathBuf, name: String) -> Result<Project, String> {
    let mut project = Project::open(&path).map_err(|e| e.to_string())?;
    project.rename(&name).map_err(|e| e.to_string())?;
    Ok(project)
}

#[derive(Serialize)]
struct FamilyInfo {
    family: &'static str,
    fields: &'static [excavator::Field],
}

/// Parameter metadata for the properties panel.
#[tauri::command]
fn machine_fields() -> Vec<FamilyInfo> {
    vec![FamilyInfo {
        family: "excavator",
        fields: excavator::FIELDS,
    }]
}

/// The project's model. `None` for a new project: models are built from
/// the photos and spec (research, chat or MCP), never a stock machine.
#[tauri::command]
fn load_machine(path: PathBuf) -> Result<Option<Machine>, String> {
    let file = path.join(MACHINE_FILE);
    if !file.is_file() {
        return Ok(None);
    }
    vs_project::read_json(&file)
        .map(Some)
        .map_err(|e| e.to_string())
}

/// Remove the model (start again from the photos).
#[tauri::command]
fn clear_machine(path: PathBuf) -> Result<(), String> {
    for f in [MACHINE_FILE, vs_project::TEXTURE_FILE] {
        let p = path.join(f);
        if p.is_file() {
            std::fs::remove_file(&p).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

// ---- Photos -----------------------------------------------------------------

#[tauri::command]
fn list_photos(path: PathBuf) -> Vec<vs_project::photos::Photo> {
    vs_project::photos::list(&path)
}

/// Add a photo the user pasted or picked (base64 bytes).
#[tauri::command]
fn add_photo(path: PathBuf, name: String, data: String) -> Result<String, String> {
    use base64::Engine;
    let b64 = data.split_once("base64,").map(|(_, d)| d).unwrap_or(&data);
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64.trim())
        .map_err(|e| format!("not image data: {e}"))?;
    vs_research::images::check_image(&bytes)?;
    let stem = std::path::Path::new(&name)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "photo".into());
    vs_project::photos::add(
        &path,
        &stem,
        &bytes,
        vs_project::photos::PhotoSource {
            origin: "user".into(),
            url: None,
            page_url: None,
            view: None,
            caption: None,
            added: chrono_now(),
        },
    )
    .map_err(|e| e.to_string())
}

fn chrono_now() -> vs_project::photos::Timestamp {
    vs_project::photos::now()
}

#[tauri::command]
fn delete_photo(path: PathBuf, name: String) -> Result<(), String> {
    vs_project::photos::remove(&path, &name).map_err(|e| e.to_string())
}

/// A photo as a data URL; `max` shrinks it (thumbnails).
#[tauri::command]
fn read_photo(path: PathBuf, name: String, max: Option<u32>) -> Result<String, String> {
    let bytes = vs_project::photos::read(&path, &name).map_err(|e| e.to_string())?;
    let (data, mime) = vs_mcp::tools::downscale(&bytes, max.unwrap_or(2400))?;
    Ok(format!("data:{mime};base64,{data}"))
}

// ---- Chat ---------------------------------------------------------------------

#[tauri::command]
fn load_chat(path: PathBuf) -> Vec<vs_project::chat::ChatMessage> {
    vs_project::chat::load(&path).messages
}

#[tauri::command]
fn post_chat(
    path: PathBuf,
    text: String,
    pins: Vec<u32>,
    images: Option<Vec<String>>,
) -> Result<vs_project::chat::ChatMessage, String> {
    let images = images.unwrap_or_default();
    if text.trim().is_empty() && images.is_empty() {
        return Err("type a message or paste a screenshot first".into());
    }
    vs_project::chat::post_with_images(
        &path,
        vs_project::chat::Role::User,
        &text,
        pins,
        images,
        "user",
    )
    .map_err(|e| e.to_string())
}

/// Save a screenshot pasted into the chat (base64 PNG/JPEG/WebP, already
/// downscaled by the app). Returns its file name for `post_chat`.
#[tauri::command]
fn save_chat_image(path: PathBuf, data: String) -> Result<String, String> {
    use base64::Engine;
    let b64 = data.split_once(',').map(|(_, d)| d).unwrap_or(&data);
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64.trim())
        .map_err(|e| format!("bad image data: {e}"))?;
    if bytes.len() > 20 * 1024 * 1024 {
        return Err("screenshot too large (over 20 MB)".into());
    }
    vs_project::chat::save_image(&path, &bytes).map_err(|e| e.to_string())
}

/// A chat screenshot as a data URL, for showing it in the conversation.
#[tauri::command]
fn chat_image(path: PathBuf, name: String) -> Result<String, String> {
    use base64::Engine;
    let (bytes, mime) = vs_project::chat::read_image(&path, &name).map_err(|e| e.to_string())?;
    Ok(format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&bytes)
    ))
}

#[tauri::command]
fn clear_chat(path: PathBuf) -> Result<(), String> {
    vs_project::chat::clear(&path).map_err(|e| e.to_string())
}

/// Answer the chat's waiting messages with Claude over the API. Emits
/// `chat-progress` events (tool names) while it works.
#[tauri::command]
async fn run_chat(
    app: tauri::AppHandle,
    path: PathBuf,
) -> Result<vs_project::chat::ChatMessage, String> {
    use tauri::Emitter;
    let key = api_key()?;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        // Tracked per project so every page (and a reopened chat) knows a
        // run is going, and when it ends.
        if let Ok(mut s) = state.chat_running.lock() {
            s.insert(path.clone());
        }
        let _ = app.emit("chat-status", json_status(&path, true));
        // Whatever happens (even a panic deep in the geometry), the run is
        // marked ended and the chat told, so nothing stays "working".
        struct Ended<'a>(&'a tauri::AppHandle, &'a PathBuf);
        impl Drop for Ended<'_> {
            fn drop(&mut self) {
                let state = self.0.state::<AppState>();
                let mut s = state.chat_running.lock().unwrap_or_else(|e| e.into_inner());
                s.remove(self.1);
                let _ = self.0.emit("chat-status", json_status(self.1, false));
            }
        }
        let _ended = Ended(&app, &path);
        let result = {
            // A run that panicked earlier poisons the lock; the server is
            // still usable, so carry on with it.
            let mut guard = state.tools.lock().unwrap_or_else(|e| e.into_inner());
            let server = guard
                .get_or_insert_with(|| vs_mcp::tools::Server::new(state.projects_root.clone()));
            let mut progress = |step: &str| {
                let _ = app.emit(
                    "chat-progress",
                    serde_json::json!({ "path": &path, "step": step }),
                );
            };
            vs_mcp::agent::respond(
                &key,
                vs_research::claude::DEFAULT_MODEL,
                server,
                &path,
                &mut progress,
            )
        };
        result
    })
    .await
    .map_err(|e| e.to_string())?
}

fn json_status(path: &std::path::Path, running: bool) -> serde_json::Value {
    serde_json::json!({ "path": path, "running": running })
}

/// Whether Claude is answering this project's chat right now.
#[tauri::command]
fn chat_running(state: tauri::State<'_, AppState>, path: PathBuf) -> bool {
    state
        .chat_running
        .lock()
        .map(|s| s.contains(&path))
        .unwrap_or(false)
}

// ---- Texture step ---------------------------------------------------------------

#[tauri::command]
fn load_texture(path: PathBuf) -> Option<vs_scene::texture::TextureSet> {
    vs_project::read_json(&path.join(vs_project::TEXTURE_FILE)).ok()
}

#[tauri::command]
fn save_texture(path: PathBuf, texture: vs_scene::texture::TextureSet) -> Result<(), String> {
    vs_project::write_json(&path.join(vs_project::TEXTURE_FILE), &texture)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn clear_texture(path: PathBuf) -> Result<(), String> {
    let f = path.join(vs_project::TEXTURE_FILE);
    if f.is_file() {
        std::fs::remove_file(f).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn save_machine(path: PathBuf, machine: Machine) -> Result<(), String> {
    let mut project = Project::open(&path).map_err(|e| e.to_string())?;
    vs_project::write_json(&path.join(MACHINE_FILE), &machine).map_err(|e| e.to_string())?;
    project.touch().map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct BuildResult {
    /// The scene as JSON (textured and unwrapped), passed to the viewport.
    scene: String,
    /// Which kernel built it: "opencascade 7.x" or "preview".
    kernel: String,
    /// Why OpenCascade wasn't used, if it should have been.
    worker_problem: Option<String>,
    /// Baked maps that match this scene, if any.
    textures: Option<vs_texture::bake::Index>,
    /// A bake exists but is out of date (model or texture settings changed).
    bake_stale: bool,
    /// Hard build rule violations (clipping, unattached pieces).
    violations: Vec<vs_scene::rules::Violation>,
}

/// Build the machine (on the OpenCascade worker when available), apply
/// the texture step and unwrap it.
#[tauri::command]
async fn build_scene(
    app: tauri::AppHandle,
    machine: Machine,
    path: PathBuf,
) -> Result<BuildResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let mut worker = state.worker.lock().map_err(|_| "worker lock poisoned")?;
        let p = vs_build::project::prepare(&mut worker, &path, &machine)?;
        let stale = p.baked.is_none()
            && vs_texture::bake::load_index(&vs_build::project::textures_dir(&path)).is_some();
        let violations = vs_scene::rules::check(&p.scene, &Default::default());
        Ok(BuildResult {
            scene: serde_json::to_string(&p.scene).map_err(|e| e.to_string())?,
            kernel: p.kernel,
            worker_problem: worker.last_problem.clone(),
            textures: p.baked,
            bake_stale: stale,
            violations,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

// ---- Texture library, baking, export -----------------------------------------

/// Hard rules: nothing is baked or exported while the model clips or has
/// unattached pieces.
fn rules_gate(worker: &mut vs_build::Worker, path: &std::path::Path) -> Result<(), String> {
    let m = vs_build::project::machine(path)?;
    let p = vs_build::project::prepare(worker, path, &m)?;
    let v = vs_scene::rules::check(&p.scene, &Default::default());
    if v.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "Fix the build rule violations first.\n{}",
            vs_scene::rules::report(&v)
        ))
    }
}

fn library() -> vs_texture::library::Library {
    vs_texture::library::Library::new(vs_texture::library::default_cache_dir())
}

#[derive(Clone, Serialize)]
struct BakeProgress {
    fraction: f32,
    message: String,
}

/// Bake the project's texture maps. Emits `bake-progress` events.
#[tauri::command]
async fn bake_textures(
    app: tauri::AppHandle,
    path: PathBuf,
) -> Result<vs_texture::bake::Index, String> {
    use tauri::Emitter;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let mut worker = vs_build::Worker::new(state.dll_dir.clone());
        rules_gate(&mut worker, &path)?;
        let lib = library();
        let progress = |fraction: f32, message: &str| {
            let _ = app.emit(
                "bake-progress",
                BakeProgress {
                    fraction,
                    message: message.to_string(),
                },
            );
        };
        vs_build::project::bake(&mut worker, &path, &lib, &progress)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// One baked map as PNG bytes.
#[tauri::command]
fn read_texture_map(
    path: PathBuf,
    key: String,
    kind: String,
) -> Result<tauri::ipc::Response, String> {
    vs_build::project::read_map(&path, &key, &kind).map(tauri::ipc::Response::new)
}

#[tauri::command]
async fn search_textures(
    query: String,
    source: Option<String>,
) -> Result<Vec<vs_texture::library::Candidate>, String> {
    tauri::async_runtime::spawn_blocking(move || library().search(&query, source.as_deref(), 24))
        .await
        .map_err(|e| e.to_string())?
}

/// The library texture each material uses by default.
#[tauri::command]
fn texture_defaults() -> Vec<(String, Option<&'static str>)> {
    use vs_scene::Finish::*;
    [
        Paint, BareSteel, Glass, Rubber, Chrome, Leather, Fabric, Plastic, FloorMat, TreadPlate,
        Screen, CastIron,
    ]
    .into_iter()
    .map(|f| {
        (
            serde_json::to_value(f)
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_default(),
            vs_texture::library::default_for(f),
        )
    })
    .collect()
}

/// Export the model for Unreal (.glb in the project's exports folder).
#[tauri::command]
async fn export_glb(app: tauri::AppHandle, path: PathBuf) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let mut worker = state.worker.lock().map_err(|_| "worker lock poisoned")?;
        rules_gate(&mut worker, &path)?;
        let project = Project::open(&path).map_err(|e| e.to_string())?;
        let out = vs_build::project::export_glb(
            &mut worker,
            &path,
            &vs_project::slugify(&project.meta.name),
        )?;
        Ok(out.display().to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

// ---- Game packs ----------------------------------------------------------------

/// Check the game pack, or export it (`write`), with the same code as the
/// MCP tools. Returns the report as text.
#[tauri::command]
async fn game_pack(
    app: tauri::AppHandle,
    path: PathBuf,
    write: bool,
    textured: bool,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let mut guard = state.tools.lock().unwrap_or_else(|e| e.into_inner());
        let server =
            guard.get_or_insert_with(|| vs_mcp::tools::Server::new(state.projects_root.clone()));
        let (name, args) = if write {
            (
                "export_pack",
                serde_json::json!({ "project": path, "textured": textured }),
            )
        } else {
            ("check_game_pack", serde_json::json!({ "project": path }))
        };
        let r = vs_mcp::handle(
            server,
            &serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call",
                                 "params": { "name": name, "arguments": args } }),
        )
        .ok_or("no reply")?
        .map_err(|(_, e)| e)?;
        let text = r["content"][0]["text"].as_str().unwrap_or("").to_string();
        if r["isError"] == true {
            Err(text)
        } else {
            Ok(text)
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
struct CollisionView {
    scene: String,
    shapes: String,
}

/// The game's collision shapes over a ghost of the model.
#[tauri::command]
async fn collision_scene(app: tauri::AppHandle, path: PathBuf) -> Result<CollisionView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let mut guard = state.tools.lock().unwrap_or_else(|e| e.into_inner());
        let server =
            guard.get_or_insert_with(|| vs_mcp::tools::Server::new(state.projects_root.clone()));
        let (scene, shapes) = server.collision_scene_json(&path.display().to_string())?;
        Ok(CollisionView { scene, shapes })
    })
    .await
    .map_err(|e| e.to_string())?
}

// ---- Updates ----------------------------------------------------------------
//
// Reads the latest GitHub Release directly, so updates work whether or not
// the release was signed for Tauri's updater.

const RELEASES: &str =
    "https://api.github.com/repos/trendlinepros-afk/mcp-cad-vehicle-gen/releases/latest";

#[derive(Serialize)]
struct UpdateInfo {
    current: String,
    latest: String,
    available: bool,
    notes: String,
    /// The Windows installer to download.
    url: Option<String>,
    size: u64,
}

fn version_parts(v: &str) -> Vec<u64> {
    v.trim_start_matches('v')
        .split(['.', '-', '+'])
        .map_while(|p| p.parse().ok())
        .collect()
}

fn newer(latest: &str, current: &str) -> bool {
    version_parts(latest) > version_parts(current)
}

fn http() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent("VehicleStudio-updater")
        .timeout(std::time::Duration::from_secs(600))
        .build()
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn check_update(app: tauri::AppHandle) -> Result<UpdateInfo, String> {
    let current = app.package_info().version.to_string();
    let resp = http()?
        .get(RELEASES)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("couldn't reach GitHub: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("GitHub answered {}", resp.status()));
    }
    let v: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    let latest = v["tag_name"]
        .as_str()
        .unwrap_or("")
        .trim_start_matches('v')
        .to_owned();
    let asset = v["assets"].as_array().into_iter().flatten().find(|a| {
        a["name"]
            .as_str()
            .is_some_and(|n| n.ends_with("-setup.exe"))
    });
    Ok(UpdateInfo {
        available: !latest.is_empty() && newer(&latest, &current),
        notes: v["body"].as_str().unwrap_or("").to_owned(),
        url: asset.and_then(|a| a["browser_download_url"].as_str().map(str::to_owned)),
        size: asset.and_then(|a| a["size"].as_u64()).unwrap_or(0),
        current,
        latest,
    })
}

/// Was this copy built with the public half of an update key?
fn signed_updates(config: &tauri::Config) -> bool {
    config
        .plugins
        .0
        .get("updater")
        .and_then(|u| u["pubkey"].as_str())
        .is_some_and(|k| !k.trim().is_empty())
}

/// Download the installer (emitting `update-progress` 0-100), start it,
/// and quit so it can replace the app. The installer restarts the app.
#[tauri::command]
async fn install_update(app: tauri::AppHandle, url: String) -> Result<(), String> {
    use tauri::Emitter;
    if !url
        .starts_with("https://github.com/trendlinepros-afk/mcp-cad-vehicle-gen/releases/download/")
    {
        return Err("refusing to install from an unexpected address".into());
    }
    // A release built with the owner's update key: only an installer signed
    // with it is accepted, and there is no way round to the unsigned path.
    if signed_updates(app.config()) {
        use tauri_plugin_updater::UpdaterExt;
        let update = app
            .updater()
            .map_err(|e| e.to_string())?
            .check()
            .await
            .map_err(|e| format!("couldn't check the update's signature: {e}"))?
            .ok_or("this release has no signed update for this PC")?;
        let mut got = 0u64;
        let progress = app.clone();
        update
            .download_and_install(
                move |chunk, total| {
                    got += chunk as u64;
                    if let Some(pct) = total.and_then(|t| (got * 100).checked_div(t)) {
                        let _ = progress.emit("update-progress", pct as u32);
                    }
                },
                || {},
            )
            .await
            .map_err(|e| format!("the update was refused: {e}"))?;
        app.restart();
    }
    let mut resp = http()?
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("download failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("download failed: HTTP {}", resp.status()));
    }
    let total = resp.content_length().unwrap_or(0);
    let mut bytes = Vec::with_capacity(total as usize);
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| format!("download failed: {e}"))?
    {
        bytes.extend_from_slice(&chunk);
        if let Some(pct) = (bytes.len() as u64 * 100).checked_div(total) {
            let _ = app.emit("update-progress", pct as u32);
        }
    }
    let file =
        std::env::temp_dir().join(url.rsplit('/').next().unwrap_or("vehicle-studio-setup.exe"));
    std::fs::write(&file, &bytes).map_err(|e| format!("couldn't save the installer: {e}"))?;
    // NSIS: /P passive (progress only), /R restart the app when done.
    std::process::Command::new(&file)
        .args(["/P", "/R"])
        .spawn()
        .map_err(|e| format!("couldn't start the installer: {e}"))?;
    app.exit(0);
    Ok(())
}

// ---- Knowledge base -----------------------------------------------------

#[tauri::command]
fn knowledge_search(query: String, limit: Option<usize>) -> Vec<vs_knowledge::articles::Hit> {
    vs_knowledge::articles::search(&query, limit.unwrap_or(12))
}

#[tauri::command]
fn knowledge_article(id: String) -> Result<vs_knowledge::articles::Article, String> {
    vs_knowledge::articles::get(&id).ok_or_else(|| format!("no article `{id}`"))
}

#[derive(Serialize)]
struct ArticleEntry {
    id: &'static str,
    title: String,
    summary: String,
}

#[tauri::command]
fn knowledge_index() -> Vec<ArticleEntry> {
    vs_knowledge::articles::all()
        .into_iter()
        .map(|a| ArticleEntry {
            id: a.id,
            title: a.title,
            summary: a.summary,
        })
        .collect()
}

#[tauri::command]
fn knowledge_classes() -> Vec<vs_knowledge::classes::ClassDef> {
    vs_knowledge::classes::all()
}

#[tauri::command]
fn calc_cylinder(bore_mm: f64, rod_mm: f64, pressure_mpa: f64, flow_lpm: f64) -> serde_json::Value {
    use vs_knowledge::calc;
    let f = calc::cylinder_force(bore_mm, rod_mm, pressure_mpa);
    let (ext, ret) = calc::cylinder_speed(flow_lpm, bore_mm, rod_mm);
    serde_json::json!({
        "push_kn": f.push_kn,
        "pull_kn": f.pull_kn,
        "extend_m_s": ext,
        "retract_m_s": ret,
        "hydraulic_kw": calc::hydraulic_power_kw(pressure_mpa, flow_lpm),
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            if let Ok(dir) = app.path().app_local_data_dir() {
                report::keep_crashes(dir);
            }
            // Same folder as the MCP server uses: VEHICLE_STUDIO_PROJECTS, else
            // Documents, else the user data folder.
            let projects_root = match std::env::var_os("VEHICLE_STUDIO_PROJECTS") {
                Some(p) => PathBuf::from(p),
                None => app
                    .path()
                    .document_dir()
                    .or_else(|_| app.path().data_dir())?
                    .join("Vehicle Studio"),
            };
            let dll_dir = app.path().resource_dir().ok().map(|d| d.join("occt"));
            app.manage(AppState {
                projects_root,
                worker: Mutex::new(vs_build::Worker::new(dll_dir.clone())),
                dll_dir,
                tools: Mutex::new(None),
                research: Mutex::new(Default::default()),
                chat_running: Mutex::new(Default::default()),
                last_report: Mutex::new(None),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            list_projects,
            create_project,
            rename_project,
            set_identity,
            api_key_status,
            set_api_key,
            start_research,
            interrupted_runs,
            run_log,
            chat_running,
            dismiss_run,
            research_status,
            research_budget,
            set_research_budget,
            load_spec,
            project_stamp,
            mcp_info,
            add_to_claude,
            test_connection,
            licence_text,
            save_problem_report,
            show_problem_report,
            open_discord,
            chat_limit,
            set_chat_limit,
            list_pins,
            add_pin,
            update_pin,
            delete_pin,
            machine_fields,
            load_machine,
            clear_machine,
            list_photos,
            add_photo,
            delete_photo,
            read_photo,
            load_chat,
            post_chat,
            save_chat_image,
            chat_image,
            clear_chat,
            run_chat,
            load_texture,
            save_texture,
            clear_texture,
            save_machine,
            build_scene,
            project_usage,
            bake_textures,
            read_texture_map,
            search_textures,
            texture_defaults,
            export_glb,
            game_pack,
            collision_scene,
            knowledge_search,
            knowledge_article,
            knowledge_index,
            knowledge_classes,
            calc_cylinder,
            check_update,
            install_update
        ])
        .run(tauri::generate_context!())
        .expect("error while running Vehicle Studio");
}

#[cfg(test)]
mod tests {
    #[test]
    fn compares_versions() {
        assert!(super::newer("0.1.15", "0.1.14"));
        assert!(super::newer("v0.2.0", "0.1.99"));
        assert!(!super::newer("0.1.14", "0.1.14"));
        assert!(!super::newer("0.1.9", "0.1.14"));
    }
}
