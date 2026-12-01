#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod ai;
mod credentials;
mod job;
mod launch;
mod projects;
mod provider;
mod runtime;
mod scanner;
mod storage;

use storage::{Change, Snapshot, Store};
use tauri::{Emitter, Manager, State};

#[tauri::command]
fn desktop_snapshot(store: State<'_, Store>) -> Result<Snapshot, String> {
    store.snapshot().map_err(|err| err.to_string())
}

#[tauri::command]
fn update_preference(
    app: tauri::AppHandle,
    store: State<'_, Store>,
    change: Change,
) -> Result<Snapshot, String> {
    let changed = store.update(change).map_err(|err| err.to_string())?;
    if changed {
        if let Err(err) = app.emit("workspace-changed", ()) {
            store.audit(&format!("事件投递失败 {err}"));
        }
    }
    desktop_snapshot(store)
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--project-runner") {
        std::process::exit(launch::helper());
    }
    tauri::Builder::default()
        .manage(runtime::Runtime::default())
        .manage(projects::Pending::default())
        .setup(|app| {
            let store = Store::open(&app.path().app_data_dir()?, &app.path().app_log_dir()?)
                .map_err(|err| std::io::Error::other(err.to_string()))?;
            store.audit("工作台启动");
            app.manage(store);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            desktop_snapshot,
            update_preference,
            ai::ai_workspace,
            ai::connect_provider,
            ai::select_model,
            ai::run_analysis,
            projects::import_project,
            projects::rescan_project,
            projects::project_list,
            projects::project_history,
            projects::finish_import,
            runtime::start_project,
            runtime::stop_project,
            runtime::runtime_list,
            runtime::runtime_detail,
            runtime::export_run_log,
            runtime::diagnose_run,
            projects::remove_project
        ])
        .run(tauri::generate_context!())
        .expect("CoCode 桌面应用启动失败");
}
