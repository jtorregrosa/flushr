//! `flushr catalog`: list the sources shown in the Clean view, with category, risk tags and
//! safe defaults, plus any gap between the rules and the curated catalog data.

use std::fmt::Write as _;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::Args;
use flushr_core::catalog::{Catalog, CatalogData, CatalogIssue, Category, SourceOption};
use flushr_winapp2::Skipped;

use crate::winapp2;

/// Arguments of `flushr catalog`.
#[derive(Debug, Args)]
pub(crate) struct CatalogArgs {
    /// Print JSON instead of text.
    #[arg(long)]
    json: bool,
    /// Also list the community sources of this winapp2.ini file.
    #[arg(long, value_name = "FILE")]
    winapp2: Option<PathBuf>,
}

/// Runs the command. Exits with status 1 when the rules, the catalog data or the winapp2 file
/// have issues, and with status 2 when the winapp2 file cannot be read.
pub(crate) fn run(args: &CatalogArgs) -> io::Result<ExitCode> {
    let (mut rules, report) = flushr_cleanerml::load_embedded();
    let settings = crate::settings::current();
    if let Some(custom) = flushr_core::rules::custom_cleaner(&settings.cleaning.custom_locations) {
        rules.merge(flushr_core::rules::RuleSet {
            cleaners: vec![custom],
        });
    }
    let data = CatalogData::embedded().map_err(io::Error::other)?;
    let (mut catalog, mut issues) = Catalog::build(&rules, &data);
    let mut messages: Vec<String> = report.issues.iter().map(ToString::to_string).collect();
    messages.extend(
        issues
            .drain(..)
            .map(|issue: CatalogIssue| issue.to_string()),
    );

    let mut skipped = None;
    if let Some(path) = &args.winapp2 {
        let community = match winapp2::read(path, &rules) {
            Ok(community) => community,
            Err(message) => {
                writeln!(io::stderr().lock(), "{message}")?;
                return Ok(ExitCode::from(2));
            }
        };
        catalog.add_community(&community.rules, &community.categories);
        messages.extend(winapp2::issue_messages(&community));
        skipped = Some(community.skipped);
    } else if let Some(community) = winapp2::stored(&settings, &rules) {
        catalog.add_community(&community.rules, &community.categories);
        skipped = Some(community.skipped);
    }

    let out = if args.json {
        render_json(&catalog, skipped.as_deref(), &messages)?
    } else {
        render_text(&catalog, skipped.as_deref(), &messages)
    };
    io::stdout().lock().write_all(out.as_bytes())?;
    Ok(if messages.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn render_text(catalog: &Catalog, skipped: Option<&[Skipped]>, issues: &[String]) -> String {
    let mut out = String::new();
    let mut category: Option<Category> = None;
    for source in &catalog.sources {
        if category != Some(source.category) {
            if category.is_some() {
                out.push('\n');
            }
            let _ = writeln!(out, "{}", source.category);
            category = Some(source.category);
        }
        let _ = write!(out, "  {}  {}", source.id, source.label);
        if source.expert {
            out.push_str("  [expert]");
        }
        if source.community {
            out.push_str("  [community]");
        }
        out.push('\n');
        for option in &source.options {
            let _ = writeln!(
                out,
                "    {}  {}{}",
                option.id,
                option.label,
                markers(option)
            );
        }
    }
    if let Some(skipped) = skipped {
        let _ = writeln!(
            out,
            "\n{} winapp2 sources skipped (covered by the shipped rules)",
            skipped.len()
        );
    }
    if !issues.is_empty() {
        let _ = writeln!(out, "\n{} issues:", issues.len());
        for issue in issues {
            let _ = writeln!(out, "  {issue}");
        }
    }
    out
}

fn markers(option: &SourceOption) -> String {
    let mut out = String::new();
    if option.default_on {
        out.push_str("  [default on]");
    }
    if let Some(risk) = &option.risk {
        let level = match risk.level {
            flushr_core::catalog::RiskLevel::Caution => "caution",
            flushr_core::catalog::RiskLevel::Danger => "danger",
        };
        let _ = write!(out, "  [{} {level}]", risk.tag);
    }
    if option.admin {
        out.push_str("  [admin]");
    }
    if option.expert {
        out.push_str("  [expert]");
    }
    if !option.supported {
        out.push_str("  [unsupported]");
    }
    out
}

fn render_json(
    catalog: &Catalog,
    skipped: Option<&[Skipped]>,
    issues: &[String],
) -> io::Result<String> {
    let skipped: Vec<_> = skipped
        .unwrap_or_default()
        .iter()
        .map(|s| serde_json::json!({ "label": s.label, "cleaner": s.cleaner.as_str() }))
        .collect();
    let mut out = serde_json::to_string_pretty(&serde_json::json!({
        "sources": catalog.sources,
        "skipped": skipped,
        "issues": issues,
    }))
    .map_err(io::Error::other)?;
    out.push('\n');
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::{render_json, render_text};
    use flushr_core::catalog::{Catalog, CatalogData};

    const RULES: &str = r#"<cleaner id="demo">
  <label>Demo</label>
  <option id="cache">
    <label>Cache</label>
    <description>Delete the cache</description>
    <action command="delete" search="walk.all" path="%Temp%\demo"/>
  </option>
  <option id="cookies">
    <label>Cookies</label>
    <description>Delete cookies</description>
    <action command="delete" search="file" path="%Temp%\demo\cookies"/>
  </option>
</cleaner>"#;

    const DATA: &str = r#"
[demo]
category = "apps"
options.cookies = { risk = "SIGNS OUT", level = "caution" }
"#;

    #[test]
    fn text_lists_sources_with_markers() {
        let (rules, report) = flushr_cleanerml::load([("demo.xml", RULES)]);
        assert!(report.is_empty());
        let data = CatalogData::parse(DATA).unwrap();
        let (catalog, issues) = Catalog::build(&rules, &data);
        assert_eq!(issues, Vec::new());
        assert_eq!(
            render_text(&catalog, None, &[]),
            "apps\n  demo  Demo\n    cache  Cache  [default on]\n    cookies  Cookies  [SIGNS OUT caution]\n"
        );
    }

    #[test]
    fn json_includes_issues() {
        let (rules, _) = flushr_cleanerml::load([("demo.xml", RULES)]);
        let (catalog, issues) = Catalog::build(&rules, &CatalogData::default());
        let messages: Vec<String> = issues.iter().map(ToString::to_string).collect();
        let json: serde_json::Value =
            serde_json::from_str(&render_json(&catalog, None, &messages).unwrap()).unwrap();
        assert_eq!(json["sources"][0]["category"], "other");
        assert_eq!(json["issues"].as_array().map(Vec::len), Some(1));
    }
}
