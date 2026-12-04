//! `flushr rules`: list the embedded cleaning rules and anything rejected while loading them.

use std::fmt::Write as _;
use std::io::{self, Write};
use std::process::ExitCode;
use std::time::Instant;

use clap::Args;
use flushr_cleanerml::LoadReport;
use flushr_core::rules::{CleanerId, OptionId, RuleSet};

/// Arguments of `flushr rules`.
#[derive(Debug, Args)]
pub(crate) struct RulesArgs {
    /// Print JSON instead of text.
    #[arg(long)]
    json: bool,
    /// Print how long loading took (to stderr).
    #[arg(long)]
    timings: bool,
}

/// Runs the command. Exits with status 1 when any rule was rejected.
pub(crate) fn run(args: &RulesArgs) -> io::Result<ExitCode> {
    let started = Instant::now();
    let (rules, report) = flushr_cleanerml::load_embedded();
    let elapsed = started.elapsed();

    let out = if args.json {
        render_json(&rules, &report)?
    } else {
        render_text(&rules, &report)
    };
    io::stdout().lock().write_all(out.as_bytes())?;
    if args.timings {
        writeln!(
            io::stderr().lock(),
            "loaded {} cleaners from {} files in {:.2} ms",
            rules.cleaners.len(),
            flushr_cleanerml::embedded_files().len(),
            elapsed.as_secs_f64() * 1000.0
        )?;
    }
    Ok(exit_code(&report))
}

fn exit_code(report: &LoadReport) -> ExitCode {
    if report.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn render_text(rules: &RuleSet, report: &LoadReport) -> String {
    let mut out = String::new();
    for cleaner in &rules.cleaners {
        let _ = writeln!(out, "{}  {}", cleaner.id, cleaner.label);
        for option in &cleaner.options {
            let _ = write!(out, "  {}  {}", option.id, option.label);
            let unsupported = option.unsupported_commands();
            if !unsupported.is_empty() {
                let _ = write!(out, "  [unsupported: {}]", unsupported.join(", "));
            }
            out.push('\n');
        }
    }
    if !report.is_empty() {
        let _ = writeln!(out, "\n{} rejected:", report.issues.len());
        for issue in &report.issues {
            let _ = writeln!(out, "  {issue}");
        }
    }
    out
}

fn render_json(rules: &RuleSet, report: &LoadReport) -> io::Result<String> {
    let cleaners: Vec<_> = rules
        .cleaners
        .iter()
        .map(|c| {
            let options: Vec<_> = c
                .options
                .iter()
                .map(|o| {
                    serde_json::json!({
                        "id": o.id.as_str(),
                        "label": o.label,
                        "warning": o.warning,
                        "unsupported": o.unsupported_commands(),
                    })
                })
                .collect();
            serde_json::json!({ "id": c.id.as_str(), "label": c.label, "options": options })
        })
        .collect();
    let rejected: Vec<_> = report
        .issues
        .iter()
        .map(|i| {
            serde_json::json!({
                "file": i.file,
                "line": i.line,
                "cleaner": i.cleaner.as_ref().map(CleanerId::as_str),
                "option": i.option.as_ref().map(OptionId::as_str),
                "reason": i.reason.to_string(),
            })
        })
        .collect();
    let mut out = serde_json::to_string_pretty(
        &serde_json::json!({ "cleaners": cleaners, "rejected": rejected }),
    )
    .map_err(io::Error::other)?;
    out.push('\n');
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::{exit_code, render_json, render_text};
    use std::process::ExitCode;

    const BAD: &str = r#"<cleaner id="demo">
  <label>Demo</label>
  <option id="logs">
    <label>Logs</label>
    <description>Delete logs</description>
    <action command="format_disk" search="file" path="C:\"/>
  </option>
  <option id="tmp">
    <label>Temp</label>
    <description>Delete temp</description>
    <action command="delete" search="walk.all" path="%Temp%\demo"/>
    <action command="process.terminate" name="demo.exe"/>
  </option>
</cleaner>"#;

    #[test]
    fn rejected_rules_fail_the_command() {
        let (rules, report) = flushr_cleanerml::load([("demo.xml", BAD)]);
        assert_eq!(exit_code(&report), ExitCode::FAILURE);
        let text = render_text(&rules, &report);
        assert_eq!(
            text,
            "demo  Demo\n  tmp  Temp  [unsupported: process.terminate]\n\n1 rejected:\n  demo.xml:6 [demo/logs]: unknown command `format_disk`\n"
        );
    }

    #[test]
    fn clean_rules_pass() {
        let (rules, report) = flushr_cleanerml::load_embedded();
        assert_eq!(exit_code(&report), ExitCode::SUCCESS);
        let json: serde_json::Value =
            serde_json::from_str(&render_json(&rules, &report).unwrap()).unwrap();
        assert_eq!(json["rejected"].as_array().map(Vec::len), Some(0));
        assert!(
            json["cleaners"]
                .as_array()
                .unwrap()
                .iter()
                .any(|c| c["id"] == "google_chrome")
        );
    }
}
