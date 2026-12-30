fn main() {
    #[cfg(feature = "desktop")]
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "storage_status",
            "list_activities",
            "save_activity",
            "delete_activity",
        ]),
    ))
    .expect("Unable to build NoteHelena's Tauri application context");
}
