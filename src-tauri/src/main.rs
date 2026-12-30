#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use notehelena::storage::Storage;
use serde::Serialize;
use std::sync::Mutex;
use tauri::{Manager, RunEvent, State};
use tauri_plugin_log::{Target, TargetKind};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StorageStatus {
    schema_version: usize,
}

#[derive(Serialize)]
struct CommandError {
    code: &'static str,
    message: &'static str,
}

impl CommandError {
    fn storage_unavailable() -> Self {
        Self {
            code: "storage_unavailable",
            message: "Local storage is unavailable. Check the local application logs and restart NoteHelena.",
        }
    }
}

#[tauri::command]
fn storage_status(
    storage: State<'_, Mutex<Option<Storage>>>,
) -> Result<StorageStatus, CommandError> {
    let guard = storage
        .lock()
        .map_err(|_| CommandError::storage_unavailable())?;
    let storage = guard
        .as_ref()
        .ok_or_else(CommandError::storage_unavailable)?;
    let schema_version = storage.schema_version().map_err(|error| {
        log::error!("Unable to read the local schema version: {error}");
        CommandError::storage_unavailable()
    })?;
    Ok(StorageStatus { schema_version })
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(
            tauri_plugin_log::Builder::new()
                .targets([Target::new(TargetKind::LogDir { file_name: None })])
                .build(),
        )
        .setup(|app| {
            let storage = app
                .path()
                .app_local_data_dir()
                .map_err(|error| Box::new(error) as Box<dyn std::error::Error + Send + Sync>)
                .and_then(|root| Storage::open(&root));
            app.manage(Mutex::new(match storage {
                Ok(storage) => {
                    log::info!("Local storage initialized");
                    Some(storage)
                }
                Err(error) => {
                    log::error!("Local storage startup failed: {error}");
                    None
                }
            }));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![storage_status])
        .build(tauri::generate_context!())
        .expect("Unable to start the NoteHelena desktop shell")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                let state = app.state::<Mutex<Option<Storage>>>();
                let mut storage = state.lock().unwrap_or_else(|error| error.into_inner());
                if let Some(storage) = storage.take() {
                    match storage.close() {
                        Ok(()) => log::info!("Local storage closed"),
                        Err(error) => log::error!("Local storage close failed: {error}"),
                    }
                }
            }
        });
}
