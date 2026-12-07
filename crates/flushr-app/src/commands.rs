//! IPC commands and events exposed to the UI.
//!
//! Every command is annotated with both `#[tauri::command]` and `#[specta::specta]` and listed
//! in [`crate::specta_builder`], so the TypeScript bindings in `ui/src/lib/bindings.ts` stay in
//! sync with Rust. Commands are thin: they lock [`AppState`], delegate to [`State`] and send
//! the new view back.

// Tauri commands receive their arguments (state handles, strings) by value.
#![allow(clippy::needless_pass_by_value)]

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager, Runtime};
use tauri_specta::Event;

use flushr_clean::Mode;

use crate::flush::{self, FlushJob};
use crate::projects::{self, ProjectsView};
use crate::scan::{self, Facilities, ScanUpdate};
use crate::settings_view::{self, HostView, SettingsView};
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

/// The UI hears about a running scan at most this often.
const PROGRESS_INTERVAL: Duration = Duration::from_millis(80);

/// Sent while a scan runs: at most every 80 ms, and once more when it goes quiet.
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

/// Starts a scan in the background; ignored while one runs. Leaves a finished flush.
/// Returns the view in its scanning state.
#[tauri::command]
#[specta::specta]
pub fn start_scan(app: AppHandle) -> CleanView {
    app.state::<AppState>().lock().dismiss_flush();
    spawn_scan(&app);
    app.state::<AppState>().lock().view()
}

/// Starts a flush of the receipt in the background and returns the view in its flushing
/// state. `confirmed` says the owner held the button (or typed the word) for a receipt with
/// an irreversible option; a dry run changes nothing and needs no confirmation.
///
/// # Errors
///
/// Returns a message when a scan or flush runs, nothing is selected, or an unconfirmed
/// receipt includes irreversible items.
#[tauri::command]
#[specta::specta]
pub fn start_flush(app: AppHandle, dry_run: bool, confirmed: bool) -> Result<CleanView, String> {
    let job = app
        .state::<AppState>()
        .lock()
        .begin_flush(dry_run, confirmed)?;
    spawn_flush(&app, job);
    Ok(app.state::<AppState>().lock().view())
}

/// Runs again what the last flush skipped or could not remove.
///
/// # Errors
///
/// Returns a message when nothing is left to retry, a scan or flush runs, or an
/// irreversible item is not confirmed.
#[tauri::command]
#[specta::specta]
pub fn retry_flush(app: AppHandle, confirmed: bool) -> Result<CleanView, String> {
    let job = app.state::<AppState>().lock().retry_flush(confirmed)?;
    spawn_flush(&app, job);
    Ok(app.state::<AppState>().lock().view())
}

/// Checks again, without a scan, which applications run now. Returns the new view only
/// when a running-application notice changed.
#[tauri::command]
#[specta::specta]
pub fn refresh_running(state: tauri::State<'_, AppState>) -> Option<CleanView> {
    let rules = Arc::clone(state.lock().rules());
    let session = flushr_clean::Session::current();
    let running =
        flushr_clean::RunningApps::detect(&rules, &session.environment(), &session.processes())
            .reasons()
            .clone();
    let mut state = state.lock();
    state.refresh_running(running).then(|| state.view())
}

/// Cancels the running flush at its next item. What is gone stays gone.
#[tauri::command]
#[specta::specta]
pub fn cancel_flush(state: tauri::State<'_, AppState>) {
    state.lock().cancel_flush();
}

/// Leaves a finished flush and returns to the Clean view.
#[tauri::command]
#[specta::specta]
pub fn dismiss_flush(state: tauri::State<'_, AppState>) -> CleanView {
    let mut state = state.lock();
    state.dismiss_flush();
    state.view()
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

/// The Projects view together with the Clean view, whose receipt stays visible beside it.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectsPage {
    /// The Projects view.
    pub projects: ProjectsView,
    /// The Clean view (receipt, status, scan state).
    pub view: CleanView,
}

fn projects_page(state: &State) -> ProjectsPage {
    ProjectsPage {
        projects: state.projects_view(),
        view: state.view(),
    }
}

/// Returns the Projects view as of now.
#[tauri::command]
#[specta::specta]
pub fn get_projects(state: tauri::State<'_, AppState>) -> ProjectsPage {
    projects_page(&state.lock())
}

/// Puts every artifact of a project on the receipt, or takes them off.
///
/// # Errors
///
/// Returns a message when a flush runs or the last scan found no such project.
#[tauri::command]
#[specta::specta]
pub fn set_project(
    state: tauri::State<'_, AppState>,
    path: String,
    on: bool,
) -> Result<ProjectsPage, String> {
    let mut state = state.lock();
    state.set_project(&path, on)?;
    Ok(projects_page(&state))
}

/// Puts one project artifact on the receipt, or takes it off.
///
/// # Errors
///
/// Returns a message when a flush runs or the last scan found no such artifact.
#[tauri::command]
#[specta::specta]
pub fn set_artifact(
    state: tauri::State<'_, AppState>,
    path: String,
    on: bool,
) -> Result<ProjectsPage, String> {
    let mut state = state.lock();
    state.set_artifact(&path, on)?;
    Ok(projects_page(&state))
}

/// Selects or deselects an artifact kind (an option of the projects source).
///
/// # Errors
///
/// Returns a message when the kind is unknown or a flush runs.
#[tauri::command]
#[specta::specta]
pub fn set_project_kind(
    state: tauri::State<'_, AppState>,
    kind: String,
    on: bool,
) -> Result<ProjectsPage, String> {
    let mut state = state.lock();
    state.set_option(projects::SOURCE, &kind, on)?;
    Ok(projects_page(&state))
}

/// Sets after how many days without changes a project counts as idle.
///
/// # Errors
///
/// Returns a message when the value is not between 1 and 3650.
#[tauri::command]
#[specta::specta]
pub fn set_project_idle_days(
    state: tauri::State<'_, AppState>,
    days: u32,
) -> Result<ProjectsPage, String> {
    let mut state = state.lock();
    state.set_setting("cleaning.project_idle_days", &days.to_string())?;
    Ok(projects_page(&state))
}

/// Adds a folder to look for projects in and rescans.
///
/// # Errors
///
/// Returns a message when the path is not absolute or a scan runs.
#[tauri::command]
#[specta::specta]
pub fn add_project_root(app: AppHandle, path: String) -> Result<ProjectsPage, String> {
    let rescan = app.state::<AppState>().lock().add_project_root(&path)?;
    Ok(after_projects(&app, rescan))
}

/// Stops looking for projects in a folder and rescans.
///
/// # Errors
///
/// Returns a message when a scan runs.
#[tauri::command]
#[specta::specta]
pub fn remove_project_root(app: AppHandle, path: String) -> Result<ProjectsPage, String> {
    let rescan = app.state::<AppState>().lock().remove_project_root(&path)?;
    Ok(after_projects(&app, rescan))
}

fn after_projects(app: &AppHandle, rescan: bool) -> ProjectsPage {
    if rescan && app.state::<AppState>().lock().report().is_some() {
        app.state::<AppState>().lock().dismiss_flush();
        spawn_scan(app);
    }
    projects_page(&app.state::<AppState>().lock())
}

/// Returns the Settings screen as of now.
#[tauri::command]
#[specta::specta]
pub fn get_settings(state: tauri::State<'_, AppState>) -> SettingsView {
    state.lock().settings_view()
}

/// Changes one setting by key (for example `cleaning.confirm`) and returns the new Settings
/// screen. Changing the custom locations or the community cleaners rebuilds the sources and
/// rescans.
///
/// # Errors
///
/// Returns a message when the key or value is not valid, or the change cannot be made now.
#[tauri::command]
#[specta::specta]
pub fn set_setting(app: AppHandle, key: String, value: String) -> Result<SettingsView, String> {
    let rebuilt = app.state::<AppState>().lock().set_setting(&key, &value)?;
    Ok(after_settings(&app, rebuilt))
}

/// Keeps the cookies of a site through flushes.
///
/// # Errors
///
/// Returns a message when the domain is not valid or the list cannot be saved.
#[tauri::command]
#[specta::specta]
pub fn add_site(state: tauri::State<'_, AppState>, domain: String) -> Result<SettingsView, String> {
    let mut state = state.lock();
    state.add_site(&domain)?;
    Ok(state.settings_view())
}

/// Stops keeping the cookies of a site.
///
/// # Errors
///
/// Returns a message when the list cannot be saved.
#[tauri::command]
#[specta::specta]
pub fn remove_site(
    state: tauri::State<'_, AppState>,
    domain: String,
) -> Result<SettingsView, String> {
    let mut state = state.lock();
    state.remove_site(&domain)?;
    Ok(state.settings_view())
}

/// Lists the sites that have cookies in the browsers on this computer.
#[tauri::command]
#[specta::specta]
pub async fn list_cookie_hosts(app: AppHandle) -> Vec<HostView> {
    let rules = std::sync::Arc::clone(app.state::<AppState>().lock().rules());
    let hosts = tauri::async_runtime::spawn_blocking(move || settings_view::discover_hosts(&rules))
        .await
        .unwrap_or_default();
    let shared = app.state::<AppState>();
    let mut state = shared.lock();
    state.set_hosts(hosts);
    state.host_rows()
}

/// Adds a custom location (an absolute path) and rescans.
///
/// # Errors
///
/// Returns a message when the path is not absolute or the sources cannot be rebuilt now.
#[tauri::command]
#[specta::specta]
pub fn add_location(app: AppHandle, path: String) -> Result<SettingsView, String> {
    let rebuilt = app.state::<AppState>().lock().add_location(&path)?;
    Ok(after_settings(&app, rebuilt))
}

/// Removes a custom location and rescans.
///
/// # Errors
///
/// Returns a message when the sources cannot be rebuilt now.
#[tauri::command]
#[specta::specta]
pub fn remove_location(app: AppHandle, path: String) -> Result<SettingsView, String> {
    let rebuilt = app.state::<AppState>().lock().remove_location(&path)?;
    Ok(after_settings(&app, rebuilt))
}

/// Opens the system picker for a `folder` or a `file` and returns the chosen path, or `None`
/// when it was closed without choosing.
///
/// # Errors
///
/// Returns a message when `kind` is neither `folder` nor `file`.
#[tauri::command]
#[specta::specta]
pub async fn pick_location(app: AppHandle, kind: String) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;

    let folder = match kind.as_str() {
        "folder" => true,
        "file" => false,
        other => return Err(format!("`{other}` is not folder or file")),
    };
    let picked = tauri::async_runtime::spawn_blocking(move || {
        let dialog = app.dialog().file();
        if folder {
            dialog.blocking_pick_folder()
        } else {
            dialog.blocking_pick_file()
        }
    })
    .await
    .map_err(|error| error.to_string())?;
    Ok(picked
        .and_then(|path| path.into_path().ok())
        .map(|path| path.display().to_string()))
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

/// Downloads and installs the newer version found at start, then restarts the app.
///
/// # Errors
///
/// Returns a message when there is nothing to install or the install failed.
#[tauri::command]
#[specta::specta]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    let beta = app.state::<AppState>().lock().beta_channel();
    crate::update::install(&app, beta).await
}

/// Checks once for a newer version when *Check for updates* is on. A failure only shows in
/// the log: being offline is normal.
pub fn spawn_update_check<R: Runtime>(app: &AppHandle<R>) {
    let (check, beta) = {
        let shared = app.state::<AppState>();
        let state = shared.lock();
        (state.checks_for_updates(), state.beta_channel())
    };
    if !check || !crate::update::available() {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        match crate::update::check(&app, beta).await {
            Ok(Some(found)) => {
                let view = {
                    let shared = app.state::<AppState>();
                    let mut state = shared.lock();
                    state.set_update(found);
                    state.view()
                };
                send_view(&app, view);
            }
            Ok(None) => tracing::info!("flushr is up to date"),
            Err(error) => tracing::info!("update check failed: {error}"),
        }
    });
}

/// Rescans after the sources were rebuilt, when a scan already ran, and returns the Settings
/// screen. Before the first scan nothing starts on its own.
fn after_settings(app: &AppHandle, rebuilt: bool) -> SettingsView {
    if rebuilt {
        if app.state::<AppState>().lock().report().is_some() {
            spawn_scan(app);
        } else {
            spawn_detect(app);
        }
    }
    app.state::<AppState>().lock().settings_view()
}

/// Finds which sources are installed (first item of each, nothing measured) so the list can
/// show them before the first scan. The new view is sent as [`ViewChanged`].
pub fn spawn_detect<R: Runtime>(app: &AppHandle<R>) {
    let rules = Arc::clone(app.state::<AppState>().lock().rules());
    let worker = app.clone();
    let spawned = std::thread::Builder::new()
        .name("detect".to_owned())
        .spawn(move || {
            let app = worker;
            let installed = scan::detect(&rules, Facilities::system());
            let view = {
                let shared = app.state::<AppState>();
                let mut state = shared.lock();
                state.set_installed(&rules, installed);
                state.view()
            };
            send_view(&app, view);
        });
    if let Err(error) = spawned {
        app.state::<AppState>()
            .lock()
            .fail(format!("cannot look for installed apps: {error}"));
    }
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
            // Every step updates the state; the UI hears at most one event per interval,
            // and the pending one when the scan goes quiet.
            let mut sent = started;
            let mut pending = false;
            let finished = scan::run(&job, Facilities::system(), |update| {
                let quiet = update == ScanUpdate::Quiet;
                let progress = {
                    let shared = app.state::<AppState>();
                    let mut state = shared.lock();
                    state.scan_update(&update);
                    pending |= !quiet;
                    let due = pending && (quiet || sent.elapsed() >= PROGRESS_INTERVAL);
                    if due { state.scan_progress() } else { None }
                };
                if let Some(progress) = progress {
                    sent = Instant::now();
                    pending = false;
                    if let Err(error) = ScanProgress(progress).emit(&app) {
                        tracing::warn!("cannot send scan progress: {error}");
                    }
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

/// Runs a flush on a background thread. Every step and the final view are sent as
/// [`ViewChanged`]; a flush that changed something is followed by a rescan.
fn spawn_flush<R: Runtime>(app: &AppHandle<R>, job: FlushJob) {
    let dry_run = job.mode == Mode::DryRun;
    let worker = app.clone();
    let spawned = std::thread::Builder::new()
        .name("flush".to_owned())
        .spawn(move || {
            let app = worker;
            let finished = flush::run(job, &flush::Facilities::system(), |elapsed, step| {
                let view = {
                    let shared = app.state::<AppState>();
                    let mut state = shared.lock();
                    state.flush_step(elapsed, step);
                    state.view()
                };
                send_view(&app, view);
            });
            let view = {
                let shared = app.state::<AppState>();
                let mut state = shared.lock();
                state.finish_flush(&finished.report, finished.elapsed_ms, now_secs());
                state.view()
            };
            send_view(&app, view);
            if !dry_run && finished.report.deleted() > 0 {
                spawn_scan(&app);
            }
        });
    if let Err(error) = spawned {
        app.state::<AppState>()
            .lock()
            .abort_flush(format!("cannot start the flush: {error}"));
    }
}

fn send_view<R: Runtime>(app: &AppHandle<R>, view: CleanView) {
    if let Err(error) = ViewChanged(view).emit(app) {
        tracing::warn!("cannot send the view: {error}");
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}
