//! `flushr catalog`: list the sources shown in the Clean view, with category, risk tags and
//! safe defaults, plus any gap between the rules and the curated catalog data.

use std::fmt::Write as _;
use std::io::{self, Write};
use std::process::ExitCode;

use clap::Args;
use flushr_core::catalog::{Catalog, CatalogData, CatalogIssue, Category, SourceOption};

/// Arguments of `flushr catalog`.
#[derive(Debug, Args)]
pub(crate) struct CatalogArgs {
    /// Print JSON instead of text.
    #[arg(long)]
    json: bool,
}

/// Runs the command. Exits with status 1 when the rules or the catalog data have issues.
pub(crate) fn run(args: &CatalogArgs) -> io::Result<ExitCode> {
    let (rules, report) = flushr_cleanerml::load_embedded();
    let data = CatalogData::embedded().map_err(io::Error::other)?;
    let (catalog, mut issues) = Catalog::build(&rules, &data);
    let mut messages: Vec<String> = report.issues.iter().map(ToString::to_string).collect();
    messages.extend(
        issues
            .drain(..)
            .map(|issue: CatalogIssue| issue.to_string()),
    );

    let out = if args.json {
        render_json(&catalog, &messages)?
    } else {
        render_text(&catalog, &messages)
    };
    io::stdout().lock().write_all(out.as_bytes())?;
    Ok(if messages.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn render_text(catalog: &Catalog, issues: &[String]) -> String {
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

fn render_json(catalog: &Catalog, issues: &[String]) -> io::Result<String> {
    let mut out = serde_json::to_string_pretty(
        &serde_json::json!({ "sources": catalog.sources, "issues": issues }),
    )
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
            render_text(&catalog, &[]),
            "apps\n  demo  Demo\n    cache  Cache  [default on]\n    cookies  Cookies  [SIGNS OUT caution]\n"
        );
    }

    #[test]
    fn json_includes_issues() {
        let (rules, _) = flushr_cleanerml::load([("demo.xml", RULES)]);
        let (catalog, issues) = Catalog::build(&rules, &CatalogData::default());
        let messages: Vec<String> = issues.iter().map(ToString::to_string).collect();
        let json: serde_json::Value =
            serde_json::from_str(&render_json(&catalog, &messages).unwrap()).unwrap();
        assert_eq!(json["sources"][0]["category"], "other");
        assert_eq!(json["issues"].as_array().map(Vec::len), Some(1));
    }
}
