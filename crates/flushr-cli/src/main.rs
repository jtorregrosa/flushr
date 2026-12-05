//! `flushr` command-line interface.
//!
//! Mirrors BleachBit's CLI behavior (list cleaners, preview, clean) on top of the same
//! engine as the desktop app. Subcommands land with the feature changes that implement them.
#![forbid(unsafe_code)]

mod catalog;
mod community;
mod context;
mod cookies;
mod flush;
mod rules;
mod scan;
mod settings;
mod winapp2;

use std::process::ExitCode;

use clap::{Parser, Subcommand};
use tracing_subscriber::EnvFilter;

/// Measure what can go, show the receipt, let it go.
#[derive(Debug, Parser)]
#[command(name = "flushr", version, about)]
struct Cli {
    /// Increase log verbosity (-v debug, -vv trace).
    #[arg(short, long, action = clap::ArgAction::Count, global = true)]
    verbose: u8,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// List the embedded cleaning rules and any rule rejected while loading them.
    Rules(rules::RulesArgs),
    /// Measure what the rules would affect on this machine. Reads only; deletes nothing.
    Scan(scan::ScanArgs),
    /// List the sources with their category, risk tags and safe defaults.
    Catalog(catalog::CatalogArgs),
    /// Scan and delete the selected options; `--dry-run` deletes nothing.
    Flush(flush::FlushArgs),
    /// List cookie hosts and edit the cookies to keep.
    Cookies(cookies::CookiesArgs),
    /// Show, change (`set <key> <value>`) or reset the settings.
    Settings(settings::SettingsArgs),
    /// Show, download (`update`) or remove the community cleaners (winapp2.ini).
    Community(community::CommunityArgs),
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let level = match cli.verbose {
        0 => "warn",
        1 => "debug",
        _ => "trace",
    };
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| level.into()))
        .with_writer(std::io::stderr)
        .init();
    tracing::debug!(?cli, "flushr cli started");

    let result = match &cli.command {
        Some(Command::Rules(args)) => rules::run(args),
        Some(Command::Scan(args)) => scan::run(args),
        Some(Command::Catalog(args)) => catalog::run(args),
        Some(Command::Flush(args)) => flush::run(args),
        Some(Command::Cookies(args)) => cookies::run(args),
        Some(Command::Settings(args)) => settings::run(args),
        Some(Command::Community(args)) => community::run(args),
        None => Ok(ExitCode::SUCCESS),
    };
    result.unwrap_or_else(|error| {
        tracing::error!(%error, "command failed");
        ExitCode::from(2)
    })
}

#[cfg(test)]
mod tests {
    use super::Cli;
    use clap::CommandFactory;

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }
}
