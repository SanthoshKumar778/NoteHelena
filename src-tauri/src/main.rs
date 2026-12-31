#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod desktop;

use desktop::{enable_journal_close, finish_journal_close, set_page_title, JournalClose};
use notehelena::{
    backup::{self, BackupItem, Backups, Folder, Overview, ProgressState},
    dashboard::{DashboardOverview, Grain},
    goals::{Goal, GoalInput, GoalUpdate},
    habits::{Habit, HabitDay, HabitInput, LogStatus, TodayHabit},
    history::{HistoryFilter, HistoryOptions, HistoryPage, TagInput},
    journal::{Activity, ActivityInput, CalendarWindow, JournalError},
    productivity_error::ProductivityError,
    reports::{ActivityReport, ReportRequest},
    storage::Storage,
};
use serde::Serialize;
use std::{
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};
use tauri::{AppHandle, Manager, RunEvent};
use tauri_plugin_dialog::DialogExt;

pub(crate) type StartupReady = tokio::sync::watch::Receiver<bool>;
use tauri_plugin_log::{RotationStrategy, Target, TargetKind};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StorageStatus {
    schema_version: usize,
}

#[derive(Serialize)]
struct CommandError {
    code: &'static str,
    message: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    conflict: Option<ActivityConflict>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ActivityConflict {
    activity: Box<Activity>,
    tag_ids: Option<Vec<String>>,
}

impl CommandError {
    fn storage_unavailable() -> Self {
        Self {
            conflict: None,
            code: "storage_unavailable",
            message: "Local storage is unavailable. Check the local application logs and restart NoteHelena.",
        }
    }
}

async fn wait_for_storage(app: &AppHandle) -> Result<(), CommandError> {
    let mut ready = app.state::<StartupReady>().inner().clone();
    ready
        .wait_for(|ready| *ready)
        .await
        .map_err(|_| CommandError::storage_unavailable())?;
    Ok(())
}

#[tauri::command]
async fn storage_status(app: AppHandle) -> Result<StorageStatus, CommandError> {
    storage_operation(app, |storage| {
        let schema_version = storage.schema_version().map_err(|error| {
            log::error!(
                "Storage schema version read failed ({:?})",
                error.sqlite_error_code()
            );
            CommandError::storage_unavailable()
        })?;
        Ok::<_, CommandError>(StorageStatus { schema_version })
    })
    .await
}

impl From<JournalError> for CommandError {
    fn from(error: JournalError) -> Self {
        match error {
            JournalError::Invalid(message) => Self {
                conflict: None,
                code: "invalid_activity",
                message,
            },
            JournalError::Conflict(activity, tag_ids) => Self {
                code: "activity_conflict",
                message: "This activity changed since you opened it.",
                conflict: Some(ActivityConflict { activity, tag_ids }),
            },
            JournalError::NotFound => Self {
                conflict: None,
                code: "activity_not_found",
                message: "This activity no longer exists.",
            },
            JournalError::Database(error) => {
                log::error!(
                    "Journal database operation failed ({:?})",
                    error.sqlite_error_code()
                );
                Self {
                    conflict: None,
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
    wait_for_storage(&app).await?;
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
    .map_err(|_| {
        log::error!("Database worker stopped unexpectedly");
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
async fn calendar_window(
    app: AppHandle,
    start: String,
    end: String,
    day: String,
) -> Result<CalendarWindow, CommandError> {
    storage_operation(app, move |storage| {
        storage.calendar_window(&start, &end, &day)
    })
    .await
}

#[tauri::command]
async fn save_activity(
    app: AppHandle,
    input: ActivityInput,
    expected_updated_at: Option<i64>,
) -> Result<Activity, CommandError> {
    storage_operation(app, move |storage| {
        storage.save_activity(input, expected_updated_at)
    })
    .await
}

#[tauri::command]
async fn delete_activity(app: AppHandle, id: String) -> Result<(), CommandError> {
    storage_operation(app, move |storage| storage.delete_activity(&id)).await
}

impl From<ProductivityError> for CommandError {
    fn from(error: ProductivityError) -> Self {
        match error {
            ProductivityError::Invalid(message) => Self {
                conflict: None,
                code: "invalid_productivity_input",
                message,
            },
            ProductivityError::Missing(message) => Self {
                conflict: None,
                code: "productivity_record_missing",
                message,
            },
            ProductivityError::Export(error) => {
                log::error!("Report export failed ({:?})", error.kind());
                Self {
                    conflict: None,
                    code: "report_export_failed",
                    message: "Could not save the CSV in the local exports folder. Check available space and folder permissions, then try again.",
                }
            }
            ProductivityError::Database(error) => {
                log::error!(
                    "Productivity database operation failed ({:?})",
                    error.sqlite_error_code()
                );
                Self {
                    conflict: None,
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
async fn today_habits(app: AppHandle, today: String) -> Result<Vec<TodayHabit>, CommandError> {
    storage_operation(app, move |storage| storage.today_habits(&today)).await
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
) -> Result<Activity, CommandError> {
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

#[derive(Serialize)]
struct BackupError {
    message: String,
}

impl From<anyhow::Error> for BackupError {
    fn from(error: anyhow::Error) -> Self {
        log::error!(
            "Backup operation failed ({})",
            backup::diagnostic_class(&error)
        );
        Self {
            message: backup::error_message(&error),
        }
    }
}

fn backup_service(app: &AppHandle) -> Result<Arc<Backups>, BackupError> {
    app.state::<Option<Arc<Backups>>>().inner().clone()
        .ok_or_else(|| anyhow::anyhow!("The local backup folders are unavailable. Check the application logs and restart NoteHelena.").into())
}

async fn backup_operation<T: Send + 'static>(
    app: AppHandle,
    operation: impl FnOnce(&Backups, &AppHandle) -> anyhow::Result<T> + Send + 'static,
) -> Result<T, BackupError> {
    wait_for_storage(&app)
        .await
        .map_err(|error| anyhow::anyhow!(error.message))?;
    let service = backup_service(&app)?;
    tauri::async_runtime::spawn_blocking(move || operation(&service, &app).map_err(Into::into))
        .await
        .map_err(|_| {
            BackupError::from(anyhow::anyhow!("The backup worker stopped unexpectedly."))
        })?
}

#[tauri::command]
async fn backup_overview(app: AppHandle) -> Result<Overview, BackupError> {
    backup_operation(app, |service, _| service.overview()).await
}

#[tauri::command]
fn backup_progress(app: AppHandle) -> Result<ProgressState, BackupError> {
    Ok(backup_service(&app)?.progress())
}

#[tauri::command]
async fn create_manual_backup(app: AppHandle) -> Result<Option<BackupItem>, BackupError> {
    backup_operation(app, |service, app| {
        let mut dialog = app
            .dialog()
            .file()
            .set_title("Choose a NoteHelena backup folder");
        if let Ok(path) = service.folder(Folder::Manual) {
            dialog = dialog.set_directory(path);
        }
        let Some(folder) = dialog.blocking_pick_folder() else {
            return Ok(None);
        };
        let folder = folder.into_path()?;
        Ok(Some(service.create_manual(&folder)?))
    })
    .await
}

#[tauri::command]
async fn register_backup(app: AppHandle) -> Result<Option<BackupItem>, BackupError> {
    backup_operation(app, |service, app| {
        let Some(file) = app
            .dialog()
            .file()
            .set_title("Open a NoteHelena backup")
            .add_filter("NoteHelena backup ZIP", &["zip"])
            .blocking_pick_file()
        else {
            return Ok(None);
        };
        Ok(Some(service.register(&file.into_path()?)?))
    })
    .await
}

#[tauri::command]
async fn verify_backup(app: AppHandle, id: String) -> Result<BackupItem, BackupError> {
    backup_operation(app, move |service, _| service.verify(&id)).await
}

#[tauri::command]
async fn stage_backup_restore(
    app: AppHandle,
    id: String,
    confirmed: bool,
) -> Result<(), BackupError> {
    backup_operation(app, move |service, _| service.stage_restore(&id, confirmed)).await
}

#[tauri::command]
async fn cancel_backup_restore(app: AppHandle) -> Result<(), BackupError> {
    backup_operation(app, |service, _| service.cancel_restore()).await
}

#[tauri::command]
async fn cleanup_backups(app: AppHandle) -> Result<usize, BackupError> {
    backup_operation(app, |service, _| service.cleanup()).await
}

fn open_local_folder(path: &Path) -> anyhow::Result<()> {
    #[cfg(target_os = "windows")]
    let command = "explorer.exe";
    #[cfg(target_os = "macos")]
    let command = "open";
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    let command = "xdg-open";
    std::process::Command::new(command).arg(path).spawn()?;
    Ok(())
}

#[tauri::command]
async fn open_storage_folder(app: AppHandle, folder: Folder) -> Result<(), BackupError> {
    backup_operation(app, move |service, _| {
        open_local_folder(&service.folder(folder)?)
    })
    .await
}

fn schedule_backups(service: Arc<Backups>) -> tauri::async_runtime::JoinHandle<()> {
    tauri::async_runtime::spawn(async move {
        let mut timer = tokio::time::interval(Duration::from_secs(60));
        timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            timer.tick().await;
            let service = Arc::clone(&service);
            match tauri::async_runtime::spawn_blocking(move || {
                service.run_automatic(chrono::Utc::now())
            })
            .await
            {
                Ok(Ok(Some(_))) => log::info!("Automatic backup verified"),
                Ok(Ok(None)) => {}
                Ok(Err(error)) => log::error!(
                    "Automatic backup failed ({})",
                    backup::diagnostic_class(&error)
                ),
                Err(_) => log::error!("Automatic backup worker stopped unexpectedly"),
            }
        }
    })
}

fn initialize_storage(app: &AppHandle, root: Option<&Path>, service: Option<Arc<Backups>>) {
    let startup = std::time::Instant::now();
    let storage = root.and_then(|root| match Storage::open(root) {
        Ok(storage) => {
            log::info!("Local storage initialized");
            Some(storage)
        }
        Err(_) => {
            log::error!("Local storage could not initialize. Check the local app data folder.");
            None
        }
    });
    let scheduler = service.filter(|_| storage.is_some()).map(schedule_backups);
    *app.state::<Mutex<Option<Storage>>>()
        .lock()
        .unwrap_or_else(|error| error.into_inner()) = storage;
    *app.state::<Mutex<Option<tauri::async_runtime::JoinHandle<()>>>>()
        .lock()
        .unwrap_or_else(|error| error.into_inner()) = scheduler;
    log::info!(
        "Storage services initialized in {} ms",
        startup.elapsed().as_millis()
    );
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
                .level(log::LevelFilter::Info)
                .filter(|metadata| metadata.target().starts_with("notehelena"))
                .max_file_size(256 * 1024)
                .rotation_strategy(RotationStrategy::KeepSome(3))
                .targets([Target::new(TargetKind::LogDir { file_name: None })])
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .manage(JournalClose::default())
        .on_window_event(desktop::on_close_requested)
        .setup(|app| {
            let root = desktop::data_root(app).ok();
            let service = root.as_ref().and_then(|root| match Backups::new(root) {
                Ok(service) => Some(Arc::new(service)),
                Err(error) => {
                    log::error!(
                        "Backup storage startup failed ({})",
                        backup::diagnostic_class(&error)
                    );
                    None
                }
            });
            let recovering = service
                .as_ref()
                .is_some_and(|service| service.restore_requested());
            let (ready, receiver) = tokio::sync::watch::channel(!recovering);
            app.manage(receiver);
            app.manage(Mutex::new(None::<Storage>));
            app.manage(Mutex::new(None::<tauri::async_runtime::JoinHandle<()>>));
            app.manage(service.clone());
            if let Some(service) = service.filter(|_| recovering) {
                desktop::open_window(app)?;
                let app = app.handle().clone();
                tauri::async_runtime::spawn_blocking(move || {
                    if let Err(error) = service.restore_on_startup() {
                        log::error!(
                            "Startup restore failed ({})",
                            backup::diagnostic_class(&error)
                        );
                    }
                    initialize_storage(&app, root.as_deref(), Some(service));
                    let _ = ready.send(true);
                });
            } else {
                initialize_storage(
                    app.handle(),
                    root.as_deref(),
                    app.state::<Option<Arc<Backups>>>().inner().clone(),
                );
                desktop::open_window(app)?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            storage_status,
            enable_journal_close,
            finish_journal_close,
            set_page_title,
            list_activities,
            calendar_window,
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
            today_habits,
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
            backup_overview,
            backup_progress,
            create_manual_backup,
            register_backup,
            verify_backup,
            stage_backup_restore,
            cancel_backup_restore,
            cleanup_backups,
            open_storage_folder,
        ])
        .build(tauri::generate_context!())
        .expect("Unable to start the NoteHelena desktop shell")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                let scheduler = app.state::<Mutex<Option<tauri::async_runtime::JoinHandle<()>>>>();
                if let Some(task) = scheduler
                    .lock()
                    .unwrap_or_else(|error| error.into_inner())
                    .take()
                {
                    task.abort();
                }
                let state = app.state::<Mutex<Option<Storage>>>();
                let mut storage = state.lock().unwrap_or_else(|error| error.into_inner());
                if let Some(storage) = storage.take() {
                    match storage.close() {
                        Ok(()) => log::info!("Local storage closed"),
                        Err(error) => log::error!(
                            "Local storage close failed ({:?})",
                            error.sqlite_error_code()
                        ),
                    }
                }
            }
        });
}
