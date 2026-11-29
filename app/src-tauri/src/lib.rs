//! Vehicle Studio desktop shell. The UI talks to the core through the
//! commands below; each returns structured data or a readable error string.

use std::path::PathBuf;

use serde::Serialize;
use tauri::Manager;
use vs_project::{MachineClass, Project};

struct AppState {
    projects_root: PathBuf,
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
            app.manage(AppState { projects_root });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            list_projects,
            create_project,
            rename_project
        ])
        .run(tauri::generate_context!())
        .expect("error while running Vehicle Studio");
}
