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
            "update_goal",
            "delete_goal",
            "goal_achievements",
            "list_habits",
            "save_habit",
            "pause_habit",
            "delete_habit",
            "set_habit_log",
            "habit_history",
            "history_options",
            "search_history",
            "save_history_activity",
            "save_tag",
            "delete_tag",
        ]),
    ))
    .expect("Unable to build NoteHelena's Tauri application context");
}
