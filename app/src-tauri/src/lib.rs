//! Vehicle Studio desktop shell. The UI talks to the core through the
//! commands below; each returns structured data or a readable error string.

mod worker;

use std::path::PathBuf;
use std::sync::Mutex;

use serde::Serialize;
use tauri::Manager;
use vs_parts::{excavator, Machine};
use vs_project::{MachineClass, Project, MACHINE_FILE};

struct AppState {
    projects_root: PathBuf,
    worker: Mutex<worker::Worker>,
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
        kernel: "preview (OpenCascade worker arrives in phase 1)",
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
) -> Result<Project, String> {
    Project::create(&state.projects_root, &name, machine_class).map_err(|e| e.to_string())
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
        MachineClass::Excavator => Some(Machine::Excavator {
            params: excavator::Params::default(),
        }),
        _ => None,
    })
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            let projects_root = app
                .path()
                .document_dir()
                .or_else(|_| app.path().app_data_dir())?
                .join("Vehicle Studio");
            let dll_dir = app.path().resource_dir().ok().map(|d| d.join("occt"));
            app.manage(AppState {
                projects_root,
                worker: Mutex::new(worker::Worker::new(dll_dir)),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            list_projects,
            create_project,
            rename_project,
            machine_fields,
            machine_presets,
            load_machine,
            save_machine,
            build_scene
        ])
        .run(tauri::generate_context!())
        .expect("error while running Vehicle Studio");
}
