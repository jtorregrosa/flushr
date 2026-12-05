//! IPC commands and events exposed to the UI.
//!
//! Every command is annotated with both `#[tauri::command]` and `#[specta::specta]` and listed
//! in [`crate::specta_builder`], so the TypeScript bindings in `ui/src/lib/bindings.ts` stay in
//! sync with Rust. Commands are thin: they lock [`AppState`], delegate to [`State`] and send
//! the new view back.

// Tauri commands receive their arguments (state handles, strings) by value.
#![allow(clippy::needless_pass_by_value)]

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager, Runtime};
use tauri_specta::Event;

use crate::scan::{self, Facilities};
use crate::state::State;
use crate::view::{CleanView, Progress};

/// Static information about the running build.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    /// Product name.
    pub name: String,
    /// Semantic version from Cargo.
    pub version: String,
}

/// The app state shared by the commands.
#[derive(Debug)]
pub struct AppState(pub Mutex<State>);

impl AppState {
    /// Wraps a loaded state.
    #[must_use]
    pub fn new(state: State) -> Self {
        Self(Mutex::new(state))
    }

    /// Locks the state; a panic in another command never makes it unusable.
    pub fn lock(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Sent after each scanned option while a scan runs.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct ScanProgress(pub Progress);

/// Sent whenever the view changes outside a command call (for example, a scan finished).
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct ViewChanged(pub CleanView);

/// Returns the product name and version.
#[tauri::command]
#[specta::specta]
pub fn app_info() -> AppInfo {
    AppInfo {
        name: "flushr".to_owned(),
        version: env!("CARGO_PKG_VERSION").to_owned(),
    }
}

/// Returns the Clean view as of now.
#[tauri::command]
#[specta::specta]
pub fn get_view(state: tauri::State<'_, AppState>) -> CleanView {
    state.lock().view()
}

/// Starts a scan in the background; ignored while one runs. Returns the view in its
/// scanning state.
#[tauri::command]
#[specta::specta]
pub fn start_scan(app: AppHandle) -> CleanView {
    spawn_scan(&app);
    app.state::<AppState>().lock().view()
}

/// Cancels the running scan. The previous results stay.
#[tauri::command]
#[specta::specta]
pub fn cancel_scan(state: tauri::State<'_, AppState>) {
    state.lock().cancel_scan();
}

/// Turns a source row on or off and returns the new view.
///
/// # Errors
///
/// Returns a message when the source is unknown.
#[tauri::command]
#[specta::specta]
pub fn set_source(
    state: tauri::State<'_, AppState>,
    source: String,
    on: bool,
) -> Result<CleanView, String> {
    let mut state = state.lock();
    state.set_source(&source, on)?;
    Ok(state.view())
}

/// Selects or deselects one option and returns the new view.
///
/// # Errors
///
/// Returns a message when the source or option is unknown.
#[tauri::command]
#[specta::specta]
pub fn set_option(
    state: tauri::State<'_, AppState>,
    source: String,
    option: String,
    on: bool,
) -> Result<CleanView, String> {
    let mut state = state.lock();
    state.set_option(&source, &option, on)?;
    Ok(state.view())
}

/// Sets the theme (`system`, `paper` or `ink`) and returns the new view.
///
/// # Errors
///
/// Returns a message when the value is not a theme.
#[tauri::command]
#[specta::specta]
pub fn set_theme(state: tauri::State<'_, AppState>, theme: String) -> Result<CleanView, String> {
    let mut state = state.lock();
    state.set_theme(&theme)?;
    Ok(state.view())
}

/// Relaunches flushr as administrator (only with `--elevated-restart`) and closes this
/// instance once Windows started the new one.
///
/// # Errors
///
/// Returns a message when the relaunch was refused or failed.
#[tauri::command]
#[specta::specta]
pub fn restart_elevated(app: AppHandle) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    flushr_clean::os::elevation::restart_elevated(&exe).map_err(|error| error.to_string())?;
    app.exit(0);
    Ok(())
}

/// Starts a background scan unless one is running. Progress and the final view are sent as
/// events.
pub fn spawn_scan<R: Runtime>(app: &AppHandle<R>) {
    let Some(job) = app.state::<AppState>().lock().begin_scan() else {
        return;
    };
    let worker = app.clone();
    let spawned = std::thread::Builder::new()
        .name("scan".to_owned())
        .spawn(move || {
            let app = worker;
            let started = Instant::now();
            let finished = scan::run(&job, Facilities::system(), |files, bytes| {
                let progress = {
                    let shared = app.state::<AppState>();
                    let mut state = shared.lock();
                    let units = state.settings().general.units;
                    state
                        .option_scanned(files, bytes)
                        .map(|counts| Progress::new(counts, units))
                };
                if let Some(progress) = progress
                    && let Err(error) = ScanProgress(progress).emit(&app)
                {
                    tracing::warn!("cannot send scan progress: {error}");
                }
            });
            let elapsed = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
            let view = {
                let shared = app.state::<AppState>();
                let mut state = shared.lock();
                state.finish_scan(finished.report, elapsed, now_secs(), finished.running);
                state.view()
            };
            if let Err(error) = ViewChanged(view).emit(&app) {
                tracing::warn!("cannot send the view: {error}");
            }
        });
    if let Err(error) = spawned {
        let shared = app.state::<AppState>();
        let mut state = shared.lock();
        let aborted = flushr_scan::ScanReport {
            cancelled: true,
            ..flushr_scan::ScanReport::default()
        };
        state.finish_scan(aborted, 0, now_secs(), std::collections::BTreeMap::new());
        state.fail(format!("cannot start the scan: {error}"));
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}
