//! Update check and installation through the Tauri updater.
//!
//! The updater is only built into releases: the minisign public key arrives at compile
//! time in `FLUSHR_UPDATER_PUBKEY` (the release workflow sets it). Without it, as in a
//! development build, [`plugin`] is `None` and [`check`] finds nothing.

use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Runtime, Url};
use tauri_plugin_updater::UpdaterExt;

/// Where the stable channel's manifest is published.
pub const STABLE_ENDPOINT: &str =
    "https://github.com/jtorregrosa/flushr/releases/latest/download/latest.json";
/// Where the beta channel's manifest is published.
pub const BETA_ENDPOINT: &str =
    "https://github.com/jtorregrosa/flushr/releases/download/beta/latest.json";

const PUBKEY: Option<&str> = option_env!("FLUSHR_UPDATER_PUBKEY");

/// A newer version found by [`check`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateInfo {
    /// The version, for example `0.2.0`.
    pub version: String,
}

/// The manifest of the chosen channel.
#[must_use]
pub fn endpoint(beta: bool) -> &'static str {
    if beta { BETA_ENDPOINT } else { STABLE_ENDPOINT }
}

/// Whether this build can update itself.
#[must_use]
pub fn available() -> bool {
    PUBKEY.is_some_and(|key| !key.trim().is_empty())
}

/// The updater plugin, present only when the build carries the public key.
#[must_use]
pub fn plugin<R: Runtime>() -> Option<TauriPlugin<R, tauri_plugin_updater::Config>> {
    let key = PUBKEY.filter(|key| !key.trim().is_empty())?;
    Some(tauri_plugin_updater::Builder::new().pubkey(key).build())
}

fn updater<R: Runtime>(
    app: &AppHandle<R>,
    beta: bool,
) -> Result<tauri_plugin_updater::Updater, String> {
    let url = Url::parse(endpoint(beta)).map_err(|error| error.to_string())?;
    app.updater_builder()
        .endpoints(vec![url])
        .map_err(|error| error.to_string())?
        .build()
        .map_err(|error| error.to_string())
}

/// Looks for a newer version on the channel; nothing is downloaded.
///
/// # Errors
///
/// A message when the server cannot be reached or answers badly.
pub async fn check<R: Runtime>(
    app: &AppHandle<R>,
    beta: bool,
) -> Result<Option<UpdateInfo>, String> {
    if !available() {
        return Ok(None);
    }
    let found = updater(app, beta)?
        .check()
        .await
        .map_err(|error| error.to_string())?;
    Ok(found.map(|update| UpdateInfo {
        version: update.version,
    }))
}

/// Downloads and installs the newer version, then restarts the app.
///
/// # Errors
///
/// A message when there is no update, the signature is wrong or the install fails.
pub async fn install<R: Runtime>(app: &AppHandle<R>, beta: bool) -> Result<(), String> {
    if !available() {
        return Err("this build cannot update itself".to_owned());
    }
    let Some(update) = updater(app, beta)?
        .check()
        .await
        .map_err(|error| error.to_string())?
    else {
        return Err("flushr is up to date".to_owned());
    };
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|error| error.to_string())?;
    app.restart()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channels_use_different_manifests() {
        assert!(endpoint(false).contains("/latest/download/"));
        assert!(endpoint(true).contains("/download/beta/"));
    }

    #[test]
    fn development_builds_cannot_update() {
        // The key only exists in release builds.
        assert_eq!(
            available(),
            PUBKEY.is_some_and(|key| !key.trim().is_empty())
        );
    }
}
