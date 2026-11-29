//! Vehicle Studio desktop shell. The UI talks to the core through the
//! commands below; each returns structured data or a readable error string.

use std::path::PathBuf;
use std::sync::Mutex;

use serde::Serialize;
use tauri::Manager;
use vs_parts::{excavator, Machine};
use vs_project::{MachineClass, Project, MACHINE_FILE};

struct AppState {
    projects_root: PathBuf,
    worker: Mutex<vs_build::Worker>,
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
        vs_project::pins::PINS_FILE,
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
}

/// How to connect Claude Desktop or Claude Code to this app over MCP.
#[tauri::command]
fn mcp_info() -> McpInfo {
    let name = if cfg!(windows) {
        "vehicle-studio-mcp.exe"
    } else {
        "vehicle-studio-mcp"
    };
    let command = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|d| d.join(name)))
        .filter(|p| p.is_file());
    let shown = command
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| format!("<install folder>\\{name}"));
    McpInfo {
        claude_desktop_config: serde_json::to_string_pretty(&serde_json::json!({
            "mcpServers": { "vehicle-studio": { "command": shown } }
        }))
        .unwrap_or_default(),
        claude_code_command: format!("claude mcp add vehicle-studio -- \"{shown}\""),
        command,
    }
}

// ---- Spec research ----------------------------------------------------------

/// Look up the machine's real dimensions from its make and model, and save
/// them (with sources) in the project's spec.json.
#[tauri::command]
async fn research_spec(path: PathBuf) -> Result<vs_research::MachineSpec, String> {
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
    let spec =
        vs_research::claude::research(&key, &req, vs_research::claude::DEFAULT_MODEL).await?;
    vs_project::write_json(&path.join(vs_project::SPEC_FILE), &spec).map_err(|e| e.to_string())?;
    Ok(spec)
}

/// The researched spec saved in the project, if any.
#[tauri::command]
fn load_spec(path: PathBuf) -> Option<vs_research::MachineSpec> {
    vs_project::read_json(&path.join(vs_project::SPEC_FILE)).ok()
}

#[derive(Serialize)]
struct AppliedSpec {
    machine: Machine,
    applied: Vec<vs_research::apply::Applied>,
}

/// Set the machine's parameters from the researched spec.
#[tauri::command]
fn apply_spec(path: PathBuf, machine: Machine) -> Result<AppliedSpec, String> {
    let spec: vs_research::MachineSpec = vs_project::read_json(&path.join(vs_project::SPEC_FILE))
        .map_err(|_| "research the spec first".to_string())?;
    let Machine::Excavator { params } = machine else {
        return Err("custom equipment takes its dimensions from the spec when Claude builds it; there's no fixed parameter set to apply".into());
    };
    let (params, applied) = vs_research::apply::excavator_params(&spec, &params);
    Ok(AppliedSpec {
        machine: Machine::Excavator { params },
        applied,
    })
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

#[derive(Serialize)]
struct Preset {
    name: &'static str,
    machine: Machine,
}

/// Named starting points (machine classes) for the properties panel.
#[tauri::command]
fn machine_presets() -> Vec<Preset> {
    excavator::PRESETS
        .iter()
        .filter_map(|&name| {
            excavator::preset(name).map(|params| Preset {
                name,
                machine: Machine::Excavator { params },
            })
        })
        .collect()
}

/// The project's machine, or a default one for classes with a generator.
/// `None` when the class has no generator yet.
#[tauri::command]
fn load_machine(path: PathBuf) -> Result<Option<Machine>, String> {
    let file = path.join(MACHINE_FILE);
    if file.is_file() {
        return vs_project::read_json(&file)
            .map(Some)
            .map_err(|e| e.to_string());
    }
    let project = Project::open(&path).map_err(|e| e.to_string())?;
    Ok(match project.meta.machine_class {
        MachineClass::Excavator => Machine::Excavator {
            params: excavator::Params::default(),
        },
        // Everything else starts as an empty custom assembly that Claude
        // builds from parts (over MCP or the in-app chat).
        _ => Machine::Custom {
            params: Default::default(),
        },
    }
    .into())
}

#[tauri::command]
fn save_machine(path: PathBuf, machine: Machine) -> Result<(), String> {
    let mut project = Project::open(&path).map_err(|e| e.to_string())?;
    vs_project::write_json(&path.join(MACHINE_FILE), &machine).map_err(|e| e.to_string())?;
    project.touch().map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct BuildResult {
    /// The scene as JSON, passed straight to the viewport.
    scene: String,
    /// Which kernel built it: "opencascade 7.x" or "preview".
    kernel: String,
    /// Why OpenCascade wasn't used, if it should have been.
    worker_problem: Option<String>,
}

/// Build the machine (on the OpenCascade worker when available).
#[tauri::command]
async fn build_scene(app: tauri::AppHandle, machine: Machine) -> Result<BuildResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let mut worker = state.worker.lock().map_err(|_| "worker lock poisoned")?;
        let built = worker.build(&machine)?;
        Ok(BuildResult {
            scene: built.scene_json,
            kernel: built.kernel,
            worker_problem: worker.last_problem.clone(),
        })
    })
    .await
    .map_err(|e| e.to_string())?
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
                worker: Mutex::new(vs_build::Worker::new(dll_dir)),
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
            research_spec,
            load_spec,
            apply_spec,
            project_stamp,
            mcp_info,
            list_pins,
            add_pin,
            update_pin,
            delete_pin,
            machine_fields,
            machine_presets,
            load_machine,
            save_machine,
            build_scene,
            knowledge_search,
            knowledge_article,
            knowledge_index,
            knowledge_classes,
            calc_cylinder
        ])
        .run(tauri::generate_context!())
        .expect("error while running Vehicle Studio");
}
