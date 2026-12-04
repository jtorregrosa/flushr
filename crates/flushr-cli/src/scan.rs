//! `flushr scan`: measure what the embedded rules would affect on this machine. Read-only.

use std::fmt::Write as _;
use std::io::{self, Write};
use std::process::ExitCode;
use std::time::Instant;

use clap::Args;
use flushr_core::rules::{OptionId, RuleSet};
use flushr_core::size::Units;
use flushr_scan::{
    CancelToken, Environment, OptionRef, OptionStatus, ScanReport, ScanRequest, Scanner, Selection,
    system_registry,
};

/// Arguments of `flushr scan`.
#[derive(Debug, Args)]
pub(crate) struct ScanArgs {
    /// Print JSON instead of text.
    #[arg(long)]
    json: bool,
    /// Scan only this cleaner (repeatable).
    #[arg(long = "cleaner", value_name = "ID")]
    cleaners: Vec<String>,
    /// Print how long the scan took (to stderr).
    #[arg(long)]
    timings: bool,
}

/// Runs the command. Exits with status 2 when a `--cleaner` id is unknown.
pub(crate) fn run(args: &ScanArgs) -> io::Result<ExitCode> {
    let (rules, _) = flushr_cleanerml::load_embedded();
    let selection = match selection(&rules, &args.cleaners) {
        Ok(selection) => selection,
        Err(unknown) => {
            writeln!(
                io::stderr().lock(),
                "unknown cleaner `{unknown}`; see `flushr rules`"
            )?;
            return Ok(ExitCode::from(2));
        }
    };
    let scanner = Scanner::new(&rules, Environment::from_process(), system_registry());
    let request = ScanRequest {
        selection,
        ..ScanRequest::default()
    };

    let started = Instant::now();
    let report = scanner.scan(&request, None, &CancelToken::new());
    let elapsed = started.elapsed();

    let out = if args.json {
        render_json(&report)?
    } else {
        render_text(&report)
    };
    io::stdout().lock().write_all(out.as_bytes())?;
    if args.timings {
        writeln!(
            io::stderr().lock(),
            "scanned {} options in {:.0} ms",
            report.options.len(),
            elapsed.as_secs_f64() * 1000.0
        )?;
    }
    Ok(ExitCode::SUCCESS)
}

/// Builds the selection, or returns the first id that names no cleaner.
fn selection(rules: &RuleSet, cleaners: &[String]) -> Result<Selection, String> {
    if cleaners.is_empty() {
        return Ok(Selection::All);
    }
    cleaners
        .iter()
        .map(|id| {
            rules
                .cleaner(id)
                .map(|cleaner| OptionRef {
                    cleaner: cleaner.id.clone(),
                    option: None,
                })
                .ok_or_else(|| id.clone())
        })
        .collect::<Result<_, _>>()
        .map(Selection::Only)
}

fn render_text(report: &ScanReport) -> String {
    let mut out = String::new();
    for option in &report.options {
        if option.items.is_empty() {
            continue;
        }
        let _ = writeln!(
            out,
            "{}/{}  {} files  {}",
            option.cleaner,
            option.option,
            option.files,
            option.bytes.display(Units::Iec)
        );
    }
    let _ = writeln!(
        out,
        "Total  {} files  {}",
        report.total_files(),
        report.total_bytes().display(Units::Iec)
    );
    if !report.issues.is_empty() {
        let _ = writeln!(out, "\n{} issues:", report.issues.len());
        for issue in &report.issues {
            let scope = match &issue.option {
                Some(option) => format!("{}/{option}", issue.cleaner),
                None => issue.cleaner.to_string(),
            };
            let _ = writeln!(out, "  [{scope}] {}: {}", issue.path, issue.message);
        }
    }
    out
}

fn render_json(report: &ScanReport) -> io::Result<String> {
    let options: Vec<_> = report
        .options
        .iter()
        .map(|o| {
            let unsupported = match &o.status {
                OptionStatus::Complete => Vec::new(),
                OptionStatus::Unsupported { commands } => commands.clone(),
            };
            serde_json::json!({
                "cleaner": o.cleaner.as_str(),
                "option": o.option.as_str(),
                "items": o.items.len(),
                "files": o.files,
                "bytes": o.bytes,
                "unsupported": unsupported,
            })
        })
        .collect();
    let issues: Vec<_> = report
        .issues
        .iter()
        .map(|i| {
            serde_json::json!({
                "cleaner": i.cleaner.as_str(),
                "option": i.option.as_ref().map(OptionId::as_str),
                "path": i.path,
                "message": i.message,
            })
        })
        .collect();
    let mut out = serde_json::to_string_pretty(&serde_json::json!({
        "options": options,
        "total": { "files": report.total_files(), "bytes": report.total_bytes() },
        "issues": issues,
    }))
    .map_err(io::Error::other)?;
    out.push('\n');
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::{render_json, render_text, selection};
    use flushr_core::rules::{CleanerId, OptionId};
    use flushr_core::size::ByteSize;
    use flushr_scan::{OptionScan, OptionStatus, ScanIssue, ScanReport, Selection};

    fn report() -> ScanReport {
        ScanReport {
            options: vec![OptionScan {
                cleaner: CleanerId::new("demo"),
                option: OptionId::new("cache"),
                status: OptionStatus::Complete,
                items: Vec::new(),
                files: 0,
                bytes: ByteSize(0),
            }],
            issues: vec![ScanIssue {
                cleaner: CleanerId::new("demo"),
                option: Some(OptionId::new("cache")),
                path: r"%Nope%\x".to_owned(),
                message: "undefined".to_owned(),
            }],
            cancelled: false,
        }
    }

    #[test]
    fn text_skips_empty_options_and_lists_issues() {
        assert_eq!(
            render_text(&report()),
            "Total  0 files  0 B\n\n1 issues:\n  [demo/cache] %Nope%\\x: undefined\n"
        );
    }

    #[test]
    fn json_shape() {
        let json: serde_json::Value =
            serde_json::from_str(&render_json(&report()).unwrap()).unwrap();
        assert_eq!(json["options"][0]["option"], "cache");
        assert_eq!(json["total"]["bytes"], 0);
        assert_eq!(json["issues"][0]["path"], r"%Nope%\x");
    }

    #[test]
    fn unknown_cleaner_is_rejected() {
        let (rules, _) = flushr_cleanerml::load_embedded();
        assert_eq!(selection(&rules, &["nope".to_owned()]).unwrap_err(), "nope");
        assert!(matches!(
            selection(&rules, &["windows_explorer".to_owned()]),
            Ok(Selection::Only(refs)) if refs.len() == 1
        ));
    }
}
