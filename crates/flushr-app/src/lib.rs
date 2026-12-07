//! flushr desktop app.
//!
//! Hosts the Svelte UI in a Tauri window and exposes typed IPC commands generated with
//! `tauri-specta`. This crate owns process concerns only (window, plugins, logging, IPC); all
//! cleaning logic lives in the engine crates.
#![forbid(unsafe_code)]

pub mod commands;
pub mod flush;
pub mod logging;
pub mod projects;
pub mod scan;
pub mod settings_view;
pub mod state;
pub mod update;
pub mod view;

use tauri::Manager;
use tauri_plugin_window_state::StateFlags;
use tauri_specta::{Builder, collect_commands, collect_events};

use crate::commands::AppState;
use crate::state::{Paths, State};

/// Builds the typed IPC surface shared by the app and the bindings exporter.
pub fn specta_builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new()
        .commands(collect_commands![
            commands::app_info,
            commands::get_view,
            commands::start_scan,
            commands::cancel_scan,
            commands::start_flush,
            commands::retry_flush,
            commands::refresh_running,
            commands::cancel_flush,
            commands::dismiss_flush,
            commands::set_source,
            commands::set_option,
            commands::set_theme,
            commands::restart_elevated,
            commands::get_settings,
            commands::set_setting,
            commands::add_site,
            commands::remove_site,
            commands::list_cookie_hosts,
            commands::add_location,
            commands::remove_location,
            commands::pick_location,
            commands::get_projects,
            commands::set_project,
            commands::set_artifact,
            commands::set_project_kind,
            commands::set_project_idle_days,
            commands::add_project_root,
            commands::remove_project_root,
            commands::install_update,
        ])
        .events(collect_events![
            commands::ScanProgress,
            commands::ViewChanged
        ])
}

/// Starts the desktop app.
///
/// # Panics
///
/// Panics if the Tauri runtime cannot start (for example, when `WebView2` is missing).
#[allow(clippy::expect_used)] // Nothing to recover from if the window cannot be created.
pub fn run() {
    let paths = Paths::from_system();
    let log_dir = logging::init(paths.data.as_deref());
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "starting flushr");
    if let Some(dir) = &log_dir {
        tracing::info!("log folder {}", dir.display());
    }
    let builder = specta_builder();

    #[cfg(debug_assertions)]
    builder
        .export(
            specta_typescript::Typescript::default(),
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../ui/src/lib/bindings.ts"),
        )
        .expect("failed to export TypeScript bindings");

    let mut app = tauri::Builder::default()
        // Must be registered first: a second launch focuses the existing window.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        // Geometry only: the window has no native decorations (custom title bar), and a state
        // file saved by an older build must not bring them back.
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED)
                .build(),
        )
        .plugin(tauri_plugin_dialog::init());
    if let Some(updater) = update::plugin() {
        app = app.plugin(updater);
    }
    app.invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            let elevated = flushr_clean::os::elevation::is_elevated().unwrap_or(false);
            let session = flushr_clean::Session::current();
            if let Some(user) = session.user() {
                tracing::info!("cleaning for signed-in user {} ({})", user.name, user.home);
            }
            if let Some(note) = session.note() {
                tracing::warn!("{note}");
            }
            let state = State::load(paths, elevated);
            if state.settings().advanced.debug_log {
                logging::set_debug(true);
            }
            app.manage(AppState::new(state));
            builder.mount_events(app);
            // No scan here: the owner decides when to measure. Only the presence check runs,
            // so the list shows the installed apps (it stops at the first item of each).
            commands::spawn_detect(app.handle());
            commands::spawn_update_check(app.handle());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running flushr");
}

#[cfg(test)]
mod tests {
    /// Regenerates `ui/src/lib/bindings.ts`. CI runs this and fails if the file changed.
    #[test]
    fn export_bindings() {
        super::specta_builder()
            .export(
                specta_typescript::Typescript::default(),
                concat!(env!("CARGO_MANIFEST_DIR"), "/../../ui/src/lib/bindings.ts"),
            )
            .expect("failed to export TypeScript bindings");
    }
}
