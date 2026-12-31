use notehelena::storage::windows_data_root;
use serde::Deserialize;
use std::{path::PathBuf, sync::Mutex, time::Duration};
use tauri::webview::NewWindowResponse;
use tauri::{
    App, Emitter, EventTarget, Manager, State, Url, WebviewWindow, WebviewWindowBuilder, Window,
    WindowEvent,
};

const CLOSE_EVENT: &str = "notehelena://flush-journal";
#[derive(Default)]
struct CloseState {
    armed: bool,
    pending: Option<u32>,
    sequence: u32,
}

#[derive(Default)]
pub struct JournalClose(Mutex<CloseState>);

#[tauri::command]
pub fn enable_journal_close(state: State<'_, JournalClose>) {
    if let Ok(mut close) = state.0.lock() {
        close.armed = true;
    }
}

#[tauri::command]
pub fn finish_journal_close(
    window: WebviewWindow,
    state: State<'_, JournalClose>,
    saved: bool,
    request: u32,
) -> Result<(), &'static str> {
    {
        let mut close = state
            .0
            .lock()
            .map_err(|_| "The window close state is unavailable.")?;
        if close.pending != Some(request) {
            return Err("There is no matching pending window close.");
        }
        close.pending = None;
    }
    if saved {
        window
            .destroy()
            .map_err(|_| "The window could not close.")?;
    }
    Ok(())
}

pub fn on_close_requested(window: &Window, event: &WindowEvent) {
    let WindowEvent::CloseRequested { api, .. } = event else {
        return;
    };
    if window.label() != "main" {
        return;
    }
    let state = window.state::<JournalClose>();
    let Ok(mut close) = state.0.lock() else {
        return;
    };
    if !close.armed {
        return;
    }
    api.prevent_close();
    if close.pending.is_some() {
        return;
    }

    close.sequence = close.sequence.wrapping_add(1);
    let request = close.sequence;
    close.pending = Some(request);
    if window
        .emit_to(EventTarget::window("main"), CLOSE_EVENT, request)
        .is_err()
    {
        close.pending = None;
        return;
    }
    let app = window.app_handle().clone();
    tauri::async_runtime::spawn(async move {
        // An interrupted renderer can retry without an old response authorizing a new close.
        tokio::time::sleep(Duration::from_secs(15)).await;
        let state = app.state::<JournalClose>();
        if let Ok(mut close) = state.0.lock() {
            if close.pending == Some(request) {
                close.pending = None;
            }
        };
    });
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Page {
    Dashboard,
    Calendar,
    Analytics,
    Goals,
    Activity,
    Settings,
}

#[tauri::command]
pub fn set_page_title(window: WebviewWindow, page: Page) -> Result<(), &'static str> {
    let name = match page {
        Page::Dashboard => "Dashboard",
        Page::Calendar => "Calendar",
        Page::Analytics => "Analytics",
        Page::Goals => "Goals",
        Page::Activity => "Activity history",
        Page::Settings => "Settings",
    };
    window
        .set_title(&format!("{name} · NoteHelena"))
        .map_err(|_| "The window title could not be set.")
}

pub fn open_window(app: &App) -> tauri::Result<()> {
    let config = &app.config().app.windows[0];
    let origin = if tauri::is_dev() {
        ("http", "127.0.0.1", Some(1420))
    } else if cfg!(windows) {
        ("http", "tauri.localhost", None)
    } else {
        ("tauri", "localhost", None)
    };
    WebviewWindowBuilder::from_config(app, config)?
        .on_navigation(move |url| allowed_navigation(url, origin))
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .build()?;
    Ok(())
}

fn allowed_navigation(url: &Url, (scheme, host, port): (&str, &str, Option<u16>)) -> bool {
    url.scheme() == scheme
        && url.host_str() == Some(host)
        && url.port() == port
        && url.username().is_empty()
        && url.password().is_none()
}

pub fn data_root(app: &App) -> tauri::Result<PathBuf> {
    let legacy = app.path().app_local_data_dir()?;
    if cfg!(windows) {
        return Ok(windows_data_root(&app.path().local_data_dir()?, &legacy));
    }
    Ok(legacy)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigation_stays_on_packaged_or_exact_development_origin() {
        let allows = |url, origin| allowed_navigation(&Url::parse(url).unwrap(), origin);
        let windows = ("http", "tauri.localhost", None);
        assert!(allows(
            "http://tauri.localhost/index.html#settings",
            windows
        ));
        assert!(!allows("https://tauri.localhost/index.html", windows));
        assert!(!allows("http://tauri.localhost:8000/index.html", windows));
        assert!(!allows("http://tauri.localhost.example.invalid/", windows));
        assert!(!allows("file:///C:/Windows/readme.txt", windows));
        let dev = ("http", "127.0.0.1", Some(1420));
        assert!(allows("http://127.0.0.1:1420/#dashboard", dev));
        assert!(!allows("http://127.0.0.1:1421/", dev));
    }
}
