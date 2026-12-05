//! `flushr community`: the stored winapp2.ini behind *Community cleaners*.

use std::fmt::Write as _;
use std::io::{self, Write as _};
use std::path::Path;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use clap::{Args, Subcommand};
use flushr_winapp2::fetch::DEFAULT_URL;
use flushr_winapp2::store::{self, Stored};
use flushr_winapp2::{Outcome, update};

use crate::context;

/// The attribution shown wherever community sources are mentioned.
pub(crate) const ATTRIBUTION: &str = "Community cleaners from the winapp2 project, CC BY-SA 4.0";

#[derive(Debug, Args)]
pub(crate) struct CommunityArgs {
    #[command(subcommand)]
    command: Option<CommunityCommand>,
    /// Print JSON instead of text.
    #[arg(long, global = true)]
    json: bool,
}

#[derive(Debug, Subcommand)]
enum CommunityCommand {
    /// Show whether community cleaners are on and which file is stored (the default).
    Status,
    /// Download winapp2.ini and store it when it is valid and newer.
    Update {
        /// Download from this address instead of the winapp2 project.
        #[arg(long, value_name = "URL", default_value = DEFAULT_URL)]
        url: String,
    },
    /// Delete the stored file.
    Remove,
}

/// Runs the command. `update` exits with status 1 when the download fails or is not a
/// valid winapp2.ini (the stored file is then kept); a missing data folder exits with 2.
pub(crate) fn run(args: &CommunityArgs) -> io::Result<ExitCode> {
    let Ok(data) = flushr_settings::data_dir() else {
        writeln!(io::stderr().lock(), "cannot find the app data folder")?;
        return Ok(ExitCode::from(2));
    };
    let dir = data.join(store::DIR);
    match &args.command {
        None | Some(CommunityCommand::Status) => status(&dir, args.json),
        Some(CommunityCommand::Update { url }) => run_update(&dir, url),
        Some(CommunityCommand::Remove) => {
            if let Err(error) = store::remove(&dir) {
                writeln!(io::stderr().lock(), "{error}")?;
                return Ok(ExitCode::FAILURE);
            }
            writeln!(io::stdout().lock(), "Removed the stored winapp2.ini")?;
            Ok(ExitCode::SUCCESS)
        }
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

fn status(dir: &Path, json: bool) -> io::Result<ExitCode> {
    let enabled = crate::settings::current().updates.community_cleaners;
    let stored = match store::read(dir) {
        Ok(stored) => stored,
        Err(error) => {
            writeln!(io::stderr().lock(), "{error}")?;
            None
        }
    };
    let out = if json {
        render_json(enabled, stored.as_ref(), &dir.join(store::INI_FILE), now())?
    } else {
        render_text(enabled, stored.as_ref(), now())
    };
    io::stdout().lock().write_all(out.as_bytes())?;
    Ok(ExitCode::SUCCESS)
}

fn render_text(enabled: bool, stored: Option<&Stored>, now: u64) -> String {
    let mut out = String::new();
    let state = if enabled { "on" } else { "off" };
    let _ = writeln!(out, "Community cleaners: {state}");
    match stored {
        None => {
            let _ = writeln!(out, "No winapp2.ini stored; run `flushr community update`");
        }
        Some(stored) => {
            let meta = &stored.meta;
            let version = meta.version.as_deref().unwrap_or("unknown");
            let _ = writeln!(out, "Stored version: {version}");
            if meta.downloaded > 0 {
                let days = now.saturating_sub(meta.downloaded) / 86_400;
                let _ = writeln!(out, "Downloaded: {days} days ago");
            }
            if meta.check_due(now) {
                let _ = writeln!(out, "A check for a newer file is due");
            }
        }
    }
    let _ = writeln!(out, "{ATTRIBUTION}");
    out
}

fn render_json(
    enabled: bool,
    stored: Option<&Stored>,
    path: &Path,
    now: u64,
) -> io::Result<String> {
    let value = serde_json::json!({
        "enabled": enabled,
        "stored": stored.map(|stored| serde_json::json!({
            "path": path,
            "version": stored.meta.version,
            "downloaded": stored.meta.downloaded,
            "url": stored.meta.url,
            "bytes": stored.meta.bytes,
            "checkDue": stored.meta.check_due(now),
        })),
        "attribution": ATTRIBUTION,
    });
    let mut out = serde_json::to_string_pretty(&value).map_err(io::Error::other)?;
    out.push('\n');
    Ok(out)
}

fn run_update(dir: &Path, url: &str) -> io::Result<ExitCode> {
    let shipped = context::rules(&crate::settings::current());
    match update(dir, url, &shipped, now()) {
        Ok(Outcome::Updated {
            version, sources, ..
        }) => {
            writeln!(
                io::stdout().lock(),
                "Updated to {version} ({sources} sources)\n{ATTRIBUTION}"
            )?;
            Ok(ExitCode::SUCCESS)
        }
        Ok(Outcome::UpToDate { version }) => {
            writeln!(io::stdout().lock(), "Already up to date ({version})")?;
            Ok(ExitCode::SUCCESS)
        }
        Err(error) => {
            writeln!(
                io::stderr().lock(),
                "update failed: {error}; the stored file was kept"
            )?;
            Ok(ExitCode::FAILURE)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flushr_winapp2::store::Meta;

    fn stored(downloaded: u64) -> Stored {
        Stored {
            text: String::new(),
            meta: Meta {
                version: Some("261121".into()),
                downloaded,
                url: DEFAULT_URL.into(),
                bytes: 10,
            },
        }
    }

    #[test]
    fn text_shows_state_version_age_and_attribution() {
        let day = 86_400;
        let text = render_text(true, Some(&stored(day)), 9 * day);
        assert!(text.contains("Community cleaners: on"));
        assert!(text.contains("Stored version: 261121"));
        assert!(text.contains("Downloaded: 8 days ago"));
        assert!(text.contains("is due"));
        assert!(text.ends_with(&format!("{ATTRIBUTION}\n")));

        let empty = render_text(false, None, 0);
        assert!(empty.contains("off"));
        assert!(empty.contains("No winapp2.ini stored"));
    }
}
