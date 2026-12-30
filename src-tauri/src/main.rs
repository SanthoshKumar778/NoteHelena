#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use notehelena::{
    dashboard::{DashboardOverview, Grain},
    goals::{Goal, GoalInput, GoalUpdate},
    habits::{Habit, HabitDay, HabitInput, LogStatus},
    history::{HistoryFilter, HistoryOptions, HistoryPage, TagInput},
    journal::{Activity, ActivityInput, JournalError},
    productivity_error::ProductivityError,
    reports::{ActivityReport, ReportRequest},
    storage::Storage,
};
use serde::Serialize;
use std::sync::Mutex;
use tauri::{AppHandle, Manager, RunEvent, State};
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

impl From<JournalError> for CommandError {
    fn from(error: JournalError) -> Self {
        match error {
            JournalError::Invalid(message) => Self {
                code: "invalid_activity",
                message,
            },
            JournalError::NotFound => Self {
                code: "activity_not_found",
                message: "This activity no longer exists.",
            },
            JournalError::Database(error) => {
                log::error!("Journal database operation failed: {error}");
                Self {
                    code: "journal_database_error",
                    message: "The journal could not access local storage. Try again.",
                }
            }
        }
    }
}

async fn storage_operation<T: Send + 'static, E: Into<CommandError>>(
    app: AppHandle,
    operation: impl FnOnce(&mut Storage) -> Result<T, E> + Send + 'static,
) -> Result<T, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<Option<Storage>>>();
        let mut guard = state
            .lock()
            .map_err(|_| CommandError::storage_unavailable())?;
        let storage = guard
            .as_mut()
            .ok_or_else(CommandError::storage_unavailable)?;
        operation(storage).map_err(Into::into)
    })
    .await
    .map_err(|error| {
        log::error!("Database worker failed: {error}");
        CommandError::storage_unavailable()
    })?
}

#[tauri::command]
async fn list_activities(
    app: AppHandle,
    start: String,
    end: String,
) -> Result<Vec<Activity>, CommandError> {
    storage_operation(app, move |storage| storage.list_activities(&start, &end)).await
}

#[tauri::command]
async fn save_activity(
    app: AppHandle,
    input: ActivityInput,
    create: bool,
) -> Result<Activity, CommandError> {
    storage_operation(app, move |storage| storage.save_activity(input, create)).await
}

#[tauri::command]
async fn delete_activity(app: AppHandle, id: String) -> Result<(), CommandError> {
    storage_operation(app, move |storage| storage.delete_activity(&id)).await
}

impl From<ProductivityError> for CommandError {
    fn from(error: ProductivityError) -> Self {
        match error {
            ProductivityError::Invalid(message) => Self {
                code: "invalid_productivity_input",
                message,
            },
            ProductivityError::Missing(message) => Self {
                code: "productivity_record_missing",
                message,
            },
            ProductivityError::Export(error) => {
                log::error!("Report export failed: {error}");
                Self {
                    code: "report_export_failed",
                    message: "Could not save the CSV in the local exports folder. Check available space and folder permissions, then try again.",
                }
            }
            ProductivityError::Database(error) => {
                log::error!("Productivity database operation failed: {error}");
                Self {
                    code: "productivity_database_error",
                    message: "Could not access your productivity data. Try again.",
                }
            }
        }
    }
}

#[tauri::command]
async fn get_dashboard_overview(
    app: AppHandle,
    today: String,
    anchor: String,
    grain: Grain,
) -> Result<DashboardOverview, CommandError> {
    storage_operation(app, move |storage| {
        storage.dashboard_overview(&today, &anchor, grain)
    })
    .await
}

#[tauri::command]
async fn list_goals(app: AppHandle) -> Result<Vec<Goal>, CommandError> {
    storage_operation(app, |storage| storage.list_goals()).await
}

#[tauri::command]
async fn create_goal(app: AppHandle, input: GoalInput) -> Result<(), CommandError> {
    storage_operation(app, move |storage| storage.create_goal(input)).await
}

#[tauri::command]
async fn set_goal_progress(
    app: AppHandle,
    goal_id: String,
    milestone_id: Option<String>,
    completed: bool,
) -> Result<(), CommandError> {
    storage_operation(app, move |storage| {
        storage.set_goal_progress(&goal_id, milestone_id.as_deref(), completed)
    })
    .await
}

#[tauri::command]
async fn get_activity_report(
    app: AppHandle,
    request: ReportRequest,
) -> Result<ActivityReport, CommandError> {
    storage_operation(app, move |storage| storage.activity_report(&request)).await
}

#[tauri::command]
async fn export_activity_report(
    app: AppHandle,
    request: ReportRequest,
) -> Result<String, CommandError> {
    storage_operation(app, move |storage| storage.export_activity_report(&request)).await
}

#[tauri::command]
async fn update_goal(app: AppHandle, input: GoalUpdate) -> Result<(), CommandError> {
    storage_operation(app, move |storage| storage.update_goal(input)).await
}

#[tauri::command]
async fn delete_goal(app: AppHandle, id: String) -> Result<(), CommandError> {
    storage_operation(app, move |storage| storage.delete_goal(&id)).await
}

#[tauri::command]
async fn goal_achievements(app: AppHandle, id: String) -> Result<Vec<i64>, CommandError> {
    storage_operation(app, move |storage| storage.goal_achievements(&id)).await
}

#[tauri::command]
async fn list_habits(app: AppHandle, today: String) -> Result<Vec<Habit>, CommandError> {
    storage_operation(app, move |storage| storage.list_habits(&today)).await
}

#[tauri::command]
async fn save_habit(
    app: AppHandle,
    input: HabitInput,
    today: String,
    create: bool,
) -> Result<(), CommandError> {
    storage_operation(app, move |storage| {
        storage.save_habit(input, &today, create)
    })
    .await
}

#[tauri::command]
async fn pause_habit(
    app: AppHandle,
    id: String,
    today: String,
    paused: bool,
) -> Result<(), CommandError> {
    storage_operation(app, move |storage| storage.pause_habit(&id, &today, paused)).await
}

#[tauri::command]
async fn delete_habit(app: AppHandle, id: String) -> Result<(), CommandError> {
    storage_operation(app, move |storage| storage.delete_habit(&id)).await
}

#[tauri::command]
async fn set_habit_log(
    app: AppHandle,
    id: String,
    day: String,
    today: String,
    status: Option<LogStatus>,
) -> Result<(), CommandError> {
    storage_operation(app, move |storage| {
        storage.set_habit_log(&id, &day, &today, status)
    })
    .await
}

#[tauri::command]
async fn habit_history(
    app: AppHandle,
    id: String,
    month: String,
    today: String,
) -> Result<Vec<HabitDay>, CommandError> {
    storage_operation(app, move |storage| {
        storage.habit_history(&id, &month, &today)
    })
    .await
}

#[tauri::command]
async fn history_options(app: AppHandle) -> Result<HistoryOptions, CommandError> {
    storage_operation(app, move |storage| storage.history_options()).await
}

#[tauri::command]
async fn search_history(
    app: AppHandle,
    filter: HistoryFilter,
) -> Result<HistoryPage, CommandError> {
    storage_operation(app, move |storage| storage.search_history(filter)).await
}

#[tauri::command]
async fn save_history_activity(
    app: AppHandle,
    input: ActivityInput,
    tag_ids: Vec<String>,
    expected_updated_at: i64,
) -> Result<(), CommandError> {
    storage_operation(app, move |storage| {
        storage.save_history_activity(input, tag_ids, expected_updated_at)
    })
    .await
}

#[tauri::command]
async fn save_tag(app: AppHandle, input: TagInput, create: bool) -> Result<(), CommandError> {
    storage_operation(app, move |storage| storage.save_tag(input, create)).await
}

#[tauri::command]
async fn delete_tag(app: AppHandle, id: String) -> Result<(), CommandError> {
    storage_operation(app, move |storage| storage.delete_tag(&id)).await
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
        .invoke_handler(tauri::generate_handler![
            storage_status,
            list_activities,
            save_activity,
            delete_activity,
            get_dashboard_overview,
            list_goals,
            create_goal,
            set_goal_progress,
            get_activity_report,
            export_activity_report,
            update_goal,
            delete_goal,
            goal_achievements,
            list_habits,
            save_habit,
            pause_habit,
            delete_habit,
            set_habit_log,
            habit_history,
            history_options,
            search_history,
            save_history_activity,
            save_tag,
            delete_tag,
        ])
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
