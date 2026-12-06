//! `flushr scan`: measure what the embedded rules would affect on this machine. Read-only.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use clap::Args;
use flushr_core::rules::{OptionId, RuleSet};
use flushr_core::size::Units;
use flushr_scan::{
    CancelToken, OptionRef, OptionStatus, ScanEvent, ScanReport, ScanRequest, Scanner, Selection,
};

use flushr_clean::os::native::SystemNative;
use flushr_clean::os::ntfs::SystemVolumes;

use crate::{context, winapp2};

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
    /// Walk every folder instead of reading NTFS volume indexes.
    #[arg(long)]
    walk: bool,
    /// Also scan the community sources of this winapp2.ini file.
    #[arg(long, value_name = "FILE")]
    winapp2: Option<PathBuf>,
    /// Search projects only below this folder (repeatable; default: the settings).
    #[arg(long = "project-root", value_name = "DIR")]
    project_roots: Vec<PathBuf>,
}

/// Runs the command. Exits with status 2 when a `--cleaner` id is unknown or the winapp2 file
/// cannot be read.
pub(crate) fn run(args: &ScanArgs) -> io::Result<ExitCode> {
    let settings = crate::settings::current();
    let mut rules = context::rules(&settings);
    let mut rule_issues = Vec::new();
    if let Some(path) = &args.winapp2 {
        let community = match winapp2::read(path, &rules) {
            Ok(community) => community,
            Err(message) => {
                writeln!(io::stderr().lock(), "{message}")?;
                return Ok(ExitCode::from(2));
            }
        };
        rule_issues = winapp2::issue_messages(&community);
        rules.merge(community.rules);
    } else if let Some(community) = winapp2::stored(&settings, &rules) {
        rules.merge(community.rules);
    }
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
    let mut scanner = Scanner::new(
        &rules,
        flushr_clean::Session::current().environment(),
        flushr_clean::Session::current().registry(),
    )
    .with_native(Box::new(SystemNative));
    if !args.walk {
        scanner = scanner.with_volumes(Box::new(SystemVolumes));
    }
    let request = ScanRequest {
        selection,
        deep_roots: context::deep_roots(),
        projects: context::project_roots(&settings, &args.project_roots),
    };

    let started = Instant::now();
    let (report, Timings { volumes, slowest }) = if args.timings {
        timed_scan(&scanner, &request)
    } else {
        (
            scanner.scan(&request, None, &CancelToken::new()),
            Timings::default(),
        )
    };
    let elapsed = started.elapsed();

    let out = if args.json {
        render_json(&report, &rule_issues)?
    } else {
        render_text(&report, &rule_issues, settings.general.units)
    };
    io::stdout().lock().write_all(out.as_bytes())?;
    if args.timings {
        writeln!(
            io::stderr().lock(),
            "scanned {} options in {:.0} ms",
            report.options.len(),
            elapsed.as_secs_f64() * 1000.0
        )?;
        for line in volumes {
            writeln!(io::stderr().lock(), "  {line}")?;
        }
        for (name, took) in slowest.iter().take(SLOWEST) {
            writeln!(
                io::stderr().lock(),
                "  {:>8.0} ms  {name}",
                took.as_secs_f64() * 1000.0
            )?;
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// Options listed by `--timings`, slowest first.
const SLOWEST: usize = 15;

/// What `--timings` prints after the total.
#[derive(Debug, Default)]
struct Timings {
    /// One line per volume: its index, or why it was walked.
    volumes: Vec<String>,
    /// `cleaner/option` names with their times, slowest first.
    slowest: Vec<(String, Duration)>,
}

/// Scans while timing every option from its start to its end (options run in parallel, so
/// the times overlap) and noting how each volume was read.
fn timed_scan(scanner: &Scanner<'_>, request: &ScanRequest) -> (ScanReport, Timings) {
    let (sender, receiver) = crossbeam_channel::unbounded();
    std::thread::scope(|scope| {
        let watcher = scope.spawn(move || {
            let mut started = HashMap::new();
            let mut timings = Timings::default();
            for event in receiver {
                match event {
                    ScanEvent::VolumeIndexed {
                        volume,
                        millis,
                        entries,
                        unreadable,
                        walked_because,
                    } => timings.volumes.push(match (entries, walked_because) {
                        (Some(entries), _) => format!(
                            "{millis:>8} ms  {volume} indexed, {entries} entries, {unreadable} unreadable records"
                        ),
                        (None, reason) => format!(
                            "{millis:>8} ms  {volume} walked: {}",
                            reason.unwrap_or_default()
                        ),
                    }),
                    ScanEvent::OptionStarted { cleaner, option } => {
                        started.insert(format!("{cleaner}/{option}"), Instant::now());
                    }
                    ScanEvent::OptionFinished {
                        cleaner, option, ..
                    } => {
                        let name = format!("{cleaner}/{option}");
                        if let Some(at) = started.remove(&name) {
                            timings.slowest.push((name, at.elapsed()));
                        }
                    }
                    _ => {}
                }
            }
            timings
                .slowest
                .sort_by_key(|(_, took)| std::cmp::Reverse(*took));
            timings
        });
        let report = scanner.scan(request, Some(&sender), &CancelToken::new());
        drop(sender);
        (report, watcher.join().unwrap_or_default())
    })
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

fn render_text(report: &ScanReport, rule_issues: &[String], units: Units) -> String {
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
            option.bytes.display(units)
        );
        for artifact in &option.artifacts {
            let _ = writeln!(
                out,
                "  {}  {}",
                artifact.path.display(),
                artifact.bytes.display(units)
            );
        }
    }
    for group in &report.shared {
        let holders: Vec<String> = group
            .holders
            .iter()
            .map(|holder| match &holder.artifact {
                Some(artifact) => format!(
                    "{}/{} {}",
                    holder.cleaner,
                    holder.option,
                    artifact.display()
                ),
                None => format!("{}/{}", holder.cleaner, holder.option),
            })
            .collect();
        let _ = writeln!(
            out,
            "Shared by {}  {} files  {}",
            holders.join(" + "),
            group.files,
            group.bytes.display(units)
        );
    }
    let _ = writeln!(
        out,
        "Total  {} files  {}",
        report.total_files(),
        report.total_bytes().display(units)
    );
    let count = rule_issues.len() + report.issues.len();
    if count > 0 {
        let _ = writeln!(out, "\n{count} issues:");
        for issue in rule_issues {
            let _ = writeln!(out, "  {issue}");
        }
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

fn render_json(report: &ScanReport, rule_issues: &[String]) -> io::Result<String> {
    let options: Vec<_> = report
        .options
        .iter()
        .map(|o| {
            let unsupported = match &o.status {
                OptionStatus::Complete => Vec::new(),
                OptionStatus::Unsupported { commands } => commands.clone(),
            };
            let mut option = serde_json::json!({
                "cleaner": o.cleaner.as_str(),
                "option": o.option.as_str(),
                "items": o.items.len(),
                "files": o.files,
                "bytes": o.bytes,
                "unsupported": unsupported,
            });
            if !o.artifacts.is_empty() {
                option["artifacts"] = serde_json::json!(o.artifacts);
            }
            option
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
    let mut json = serde_json::json!({
        "options": options,
        "total": { "files": report.total_files(), "bytes": report.total_bytes() },
        "issues": issues,
        "ruleIssues": rule_issues,
    });
    if !report.shared.is_empty() {
        json["shared"] = serde_json::json!(report.shared);
    }
    let mut out = serde_json::to_string_pretty(&json).map_err(io::Error::other)?;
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
                artifacts: Vec::new(),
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
            shared: Vec::new(),
        }
    }

    #[test]
    fn shared_links_are_listed_and_counted() {
        let mut report = report();
        report.options[0].bytes = ByteSize(1024);
        report.shared = vec![flushr_scan::SharedLinks {
            holders: vec![
                flushr_scan::Holder {
                    cleaner: CleanerId::new("pnpm"),
                    option: OptionId::new("store"),
                    artifact: None,
                },
                flushr_scan::Holder {
                    cleaner: CleanerId::new("projects"),
                    option: OptionId::new("node_modules"),
                    artifact: Some(r"C:\p\node_modules".into()),
                },
            ],
            files: 2,
            bytes: ByteSize(2048),
        }];
        let text = render_text(&report, &[], flushr_core::size::Units::Iec);
        assert!(
            text.contains(
                "Shared by pnpm/store + projects/node_modules C:\\p\\node_modules  2 files  2.00 KiB\nTotal  0 files  3.00 KiB\n"
            ),
            "{text}"
        );
        let json: serde_json::Value =
            serde_json::from_str(&render_json(&report, &[]).unwrap()).unwrap();
        assert_eq!(json["total"]["bytes"], 3072);
        assert_eq!(
            json["shared"][0]["holders"][1]["artifact"],
            r"C:\p\node_modules"
        );
        assert_eq!(json["shared"][0]["bytes"], 2048);
    }

    #[test]
    fn text_skips_empty_options_and_lists_issues() {
        assert_eq!(
            render_text(&report(), &[], flushr_core::size::Units::Iec),
            "Total  0 files  0 B\n\n1 issues:\n  [demo/cache] %Nope%\\x: undefined\n"
        );
    }

    #[test]
    fn json_shape() {
        let json: serde_json::Value =
            serde_json::from_str(&render_json(&report(), &[]).unwrap()).unwrap();
        assert_eq!(json["options"][0]["option"], "cache");
        assert_eq!(json["total"]["bytes"], 0);
        assert_eq!(json["issues"][0]["path"], r"%Nope%\x");
    }

    #[test]
    fn project_artifacts_are_listed() {
        let mut report = report();
        report.options[0].items = vec![flushr_scan::Item {
            target: flushr_scan::Target::Path {
                path: r"C:\p\node_modules\x.js".into(),
            },
            kind: flushr_scan::ItemKind::File,
            bytes: 2048,
            operation: flushr_scan::Operation::Delete,
        }];
        report.options[0].files = 1;
        report.options[0].bytes = ByteSize(2048);
        report.options[0].artifacts = vec![flushr_scan::Artifact {
            path: r"C:\p\node_modules".into(),
            project: r"C:\p".into(),
            files: 1,
            bytes: ByteSize(2048),
            last_activity: Some(1),
        }];
        let text = render_text(&report, &[], flushr_core::size::Units::Iec);
        assert!(
            text.contains("demo/cache  1 files  2.00 KiB\n  C:\\p\\node_modules  2.00 KiB\n"),
            "{text}"
        );
        let json: serde_json::Value =
            serde_json::from_str(&render_json(&report, &[]).unwrap()).unwrap();
        let artifact = &json["options"][0]["artifacts"][0];
        assert_eq!(artifact["project"], r"C:\p");
        assert_eq!(artifact["lastActivity"], 1);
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
