//! `flushr settings`: show, change and reset the settings stored in `settings.toml`.

use std::fmt::Write as _;
use std::io::{self, Write};
use std::process::ExitCode;

use clap::{Args, Subcommand};
use flushr_settings::{Loaded, Settings, UpdateError};

/// Arguments of `flushr settings`.
#[derive(Debug, Args)]
pub(crate) struct SettingsArgs {
    #[command(subcommand)]
    command: Option<SettingsCommand>,
    /// Print JSON instead of text.
    #[arg(long, global = true)]
    json: bool,
}

#[derive(Debug, Subcommand)]
enum SettingsCommand {
    /// Change one setting and save it at once, e.g. `set general.units si`.
    Set {
        /// Dotted key, e.g. `cleaning.confirm`.
        key: String,
        /// New value, read as TOML (`true`, `ink`, `['C:\Logs']`).
        value: String,
    },
    /// Restore every setting to its default and save.
    Reset,
}

/// Runs the command. Exits with 2 when a change is rejected or nothing can be saved.
pub(crate) fn run(args: &SettingsArgs) -> io::Result<ExitCode> {
    match &args.command {
        None => match flushr_settings::load_settings() {
            Ok(loaded) => {
                let settings = report(loaded)?;
                print(&settings, args.json)?;
                Ok(ExitCode::SUCCESS)
            }
            Err(error) => fail(&error),
        },
        Some(SettingsCommand::Set { key, value }) => {
            match flushr_settings::update_settings(key, value) {
                Ok(loaded) => {
                    let settings = report(loaded)?;
                    let line = settings
                        .keys()
                        .into_iter()
                        .find(|(name, _)| name == key)
                        .map(|(name, value)| format!("{name} = {value}\n"))
                        .unwrap_or_default();
                    io::stdout().lock().write_all(line.as_bytes())?;
                    Ok(ExitCode::SUCCESS)
                }
                Err(UpdateError::Set(error)) => fail(&error),
                Err(UpdateError::Save(error)) => fail(&error),
            }
        }
        Some(SettingsCommand::Reset) => {
            let settings = Settings::default();
            match flushr_settings::save_settings(&settings) {
                Ok(()) => {
                    print(&settings, args.json)?;
                    Ok(ExitCode::SUCCESS)
                }
                Err(error) => fail(&error),
            }
        }
    }
}

/// Loads the settings for another command, printing any recovery notice on stderr.
/// Falls back to the defaults when the config folder is unknown.
pub(crate) fn current() -> Settings {
    match flushr_settings::load_settings() {
        Ok(loaded) => report(loaded).unwrap_or_default(),
        Err(error) => {
            let _ = writeln!(io::stderr().lock(), "{error}; using the default settings");
            Settings::default()
        }
    }
}

fn report(loaded: Loaded<Settings>) -> io::Result<Settings> {
    if let Some(recovery) = &loaded.recovered {
        writeln!(io::stderr().lock(), "{recovery}")?;
    }
    Ok(loaded.value)
}

fn fail(error: &dyn std::error::Error) -> io::Result<ExitCode> {
    writeln!(io::stderr().lock(), "{error}")?;
    Ok(ExitCode::from(2))
}

fn print(settings: &Settings, json: bool) -> io::Result<()> {
    let text = if json {
        render_json(settings)?
    } else {
        render_text(settings)
    };
    io::stdout().lock().write_all(text.as_bytes())
}

fn render_text(settings: &Settings) -> String {
    let mut out = String::new();
    for (key, value) in settings.keys() {
        let _ = writeln!(out, "{key} = {value}");
    }
    out
}

fn render_json(settings: &Settings) -> io::Result<String> {
    let mut object = serde_json::Map::new();
    for (key, value) in settings.keys() {
        object.insert(key, serde_json::to_value(value).map_err(io::Error::other)?);
    }
    let mut text = serde_json::to_string_pretty(&serde_json::Value::Object(object))
        .map_err(io::Error::other)?;
    text.push('\n');
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::{render_json, render_text};
    use flushr_settings::Settings;

    #[test]
    fn text_lists_dotted_keys() {
        let text = render_text(&Settings::default());
        assert!(text.contains("general.units = \"iec\"\n"), "{text}");
        assert!(text.contains("cleaning.confirm = \"hold\"\n"), "{text}");
        assert!(!text.contains("expert"), "{text}");
    }

    #[test]
    fn json_is_keyed_by_dotted_key() -> std::io::Result<()> {
        let json: serde_json::Value = serde_json::from_str(&render_json(&Settings::default())?)?;
        assert_eq!(json["general.theme"], "system");
        assert_eq!(json["cleaning.custom_locations"], serde_json::json!([]));
        Ok(())
    }
}
