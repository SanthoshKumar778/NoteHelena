fn main() {
    #[cfg(feature = "desktop")]
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "storage_status",
            "list_activities",
            "save_activity",
            "delete_activity",
            "get_dashboard_overview",
            "list_goals",
            "create_goal",
            "set_goal_progress",
            "get_activity_report",
            "export_activity_report",
        ]),
    ))
    .expect("Unable to build NoteHelena's Tauri application context");
}
