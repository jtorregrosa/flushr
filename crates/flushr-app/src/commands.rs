//! IPC commands exposed to the UI.
//!
//! Every command is annotated with both `#[tauri::command]` and `#[specta::specta]` and listed
//! in [`crate::specta_builder`], so the TypeScript bindings in `ui/src/lib/bindings.ts` stay in
//! sync with Rust. Commands are thin: they validate input and delegate to the engine crates.

use serde::Serialize;
use specta::Type;

/// Static information about the running build.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    /// Product name.
    pub name: String,
    /// Semantic version from Cargo.
    pub version: String,
}

/// Returns the product name and version.
#[tauri::command]
#[specta::specta]
pub fn app_info() -> AppInfo {
    AppInfo {
        name: "flushr".to_owned(),
        version: env!("CARGO_PKG_VERSION").to_owned(),
    }
}
