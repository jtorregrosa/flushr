//! `flushr` command-line interface.
//!
//! Mirrors BleachBit's CLI behavior (list cleaners, preview, clean) on top of the same
//! engine as the desktop app. Subcommands land with the feature changes that implement them.
#![forbid(unsafe_code)]

use clap::Parser;
use tracing_subscriber::EnvFilter;

/// Measure what can go, show the receipt, let it go.
#[derive(Debug, Parser)]
#[command(name = "flushr", version, about)]
struct Cli {
    /// Increase log verbosity (-v debug, -vv trace).
    #[arg(short, long, action = clap::ArgAction::Count, global = true)]
    verbose: u8,
}

fn main() {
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
