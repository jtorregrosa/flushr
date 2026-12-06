//! `flushr flush`: scan, plan and delete (or rehearse with `--dry-run`).

use std::fmt::Write as _;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use clap::Args;
use flushr_clean::os::native::SystemNative;
use flushr_clean::os::ntfs::SystemVolumes;
use flushr_clean::{DeletionPlan, FlushReport, Flusher, Mode, ProtectedPaths, RunningApps};
use flushr_core::catalog::{Catalog, CatalogData};
use flushr_core::rules::{CleanerId, OptionId};
use flushr_core::size::Units;
use flushr_scan::{CancelToken, OptionRef, ScanRequest, Scanner, Selection};

use crate::context;

/// Arguments of `flushr flush`.
#[derive(Debug, Args)]
pub(crate) struct FlushArgs {
    /// Run every check but delete nothing.
    #[arg(long, conflicts_with = "yes")]
    dry_run: bool,
    /// Really delete. Required unless `--dry-run` is given.
    #[arg(long)]
    yes: bool,
    /// Flush the default options of this cleaner only (repeatable).
    #[arg(long = "cleaner", value_name = "ID")]
    cleaners: Vec<String>,
    /// Also flush this option, written `cleaner/option` (repeatable).
    #[arg(long = "option", value_name = "CLEANER/OPTION")]
    options: Vec<String>,
    /// Print JSON instead of text.
    #[arg(long)]
    json: bool,
    /// Search projects only below this folder (repeatable; default: the settings). Only
    /// the artifacts of projects idle for more than `cleaning.project_idle_days` are flushed.
    #[arg(long = "project-root", value_name = "DIR")]
    project_roots: Vec<PathBuf>,
}

/// Runs the command. Exits with 2 when neither `--dry-run` nor `--yes` is
/// given or an id is unknown, with 1 when any item failed.
pub(crate) fn run(args: &FlushArgs) -> io::Result<ExitCode> {
    if !args.dry_run && !args.yes {
        writeln!(
            io::stderr().lock(),
            "refusing to flush without `--yes`; use `--dry-run` to see what would go"
        )?;
        return Ok(ExitCode::from(2));
    }
    let settings = crate::settings::current();
    let mut rules = context::rules(&settings);
    let data = CatalogData::embedded().map_err(io::Error::other)?;
    let (mut catalog, _) = Catalog::build(&rules, &data);
    if let Some(community) = crate::winapp2::stored(&settings, &rules) {
        catalog.add_community(&community.rules, &community.categories);
        rules.merge(community.rules);
    }
    let picked = selection(&catalog, &args.cleaners, &args.options).and_then(|refs| {
        require_expert(&catalog, &args.cleaners, &refs, settings.cleaning.expert).map(|()| refs)
    });
    let refs = match picked {
        Ok(refs) => refs,
        Err(message) => {
            writeln!(io::stderr().lock(), "{message}")?;
            return Ok(ExitCode::from(2));
        }
    };
    let selection = Selection::Only(refs);

    let session = flushr_clean::Session::current();
    let env = session.environment();
    let protected = ProtectedPaths::for_windows(&env, &session.user_folders());
    let running = RunningApps::detect(&rules, &env, &session.processes());
    let scanner = Scanner::new(&rules, env, session.registry())
        .with_native(Box::new(SystemNative))
        .with_volumes(Box::new(SystemVolumes));
    let request = ScanRequest {
        selection: selection.clone(),
        deep_roots: context::deep_roots(&settings),
        projects: context::project_roots(&settings, &args.project_roots),
    };
    let cancel = CancelToken::new();
    let mut measured = scanner.scan(&request, None, &cancel);
    // Like the Projects view by default: active projects keep their build output.
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let idle_days = settings.cleaning.project_idle_days;
    measured.retain_artifacts(|artifact| artifact.idle(idle_days, now));
    let plan = DeletionPlan::build(&measured, &selection, &protected, running.reasons());

    // Check again right before acting: an application may have started since.
    let fresh = RunningApps::detect(&rules, &session.environment(), &session.processes());
    let registry = session.registry_editor();
    let mode = if args.dry_run {
        Mode::DryRun
    } else {
        Mode::Execute
    };
    // An unreadable keep list makes every cookie item fail instead of deleting.
    let keep = flushr_settings::load_keep_list().map_err(|error| error.to_string());
    let report = Flusher::new(&protected, registry.as_ref())
        .with_keep_list(keep)
        .with_native(&SystemNative)
        .execute(&plan, fresh.reasons(), mode, None, &cancel);

    let out = if args.json {
        let mut out = serde_json::to_string_pretty(&report).map_err(io::Error::other)?;
        out.push('\n');
        out
    } else {
        render_text(&report, settings.general.units)
    };
    io::stdout().lock().write_all(out.as_bytes())?;
    Ok(if report.failures() > 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

/// The options to flush: the default options of every source (or of the
/// `--cleaner` sources) plus each `--option`.
fn selection(
    catalog: &Catalog,
    cleaners: &[String],
    options: &[String],
) -> Result<Vec<OptionRef>, String> {
    let mut refs = Vec::new();
    let mut push = |cleaner: &CleanerId, option: &OptionId| {
        let candidate = OptionRef {
            cleaner: cleaner.clone(),
            option: Some(option.clone()),
        };
        if !refs.contains(&candidate) {
            refs.push(candidate);
        }
    };
    let sources: Vec<_> = if cleaners.is_empty() {
        if options.is_empty() {
            catalog.sources.iter().collect()
        } else {
            Vec::new()
        }
    } else {
        cleaners
            .iter()
            .map(|id| {
                catalog
                    .source(id)
                    .ok_or_else(|| format!("unknown cleaner `{id}`; see `flushr catalog`"))
            })
            .collect::<Result<_, _>>()?
    };
    for source in sources {
        for option in source.options.iter().filter(|o| o.default_on) {
            push(&source.id, &option.id);
        }
    }
    for spec in options {
        let (cleaner, option) = spec
            .split_once('/')
            .ok_or_else(|| format!("`{spec}` is not written `cleaner/option`"))?;
        let source = catalog
            .source(cleaner)
            .ok_or_else(|| format!("unknown cleaner `{cleaner}`; see `flushr catalog`"))?;
        let found = source
            .option(option)
            .ok_or_else(|| format!("unknown option `{spec}`; see `flushr catalog`"))?;
        if !found.supported {
            return Err(format!("option `{spec}` is not supported yet"));
        }
        push(&source.id, &found.id);
    }
    Ok(refs)
}

/// Refuses expert-only sources and options unless expert mode is on.
fn require_expert(
    catalog: &Catalog,
    cleaners: &[String],
    refs: &[OptionRef],
    expert: bool,
) -> Result<(), String> {
    if expert {
        return Ok(());
    }
    if let Some(source) = cleaners
        .iter()
        .filter_map(|id| catalog.source(id))
        .find(|source| source.expert)
    {
        return Err(format!(
            "`{}` needs expert mode: {}",
            source.id,
            context::EXPERT_HINT
        ));
    }
    for item in refs {
        let Some(source) = catalog.source(item.cleaner.as_str()) else {
            continue;
        };
        let option_expert = item
            .option
            .as_ref()
            .and_then(|id| source.option(id.as_str()))
            .is_some_and(|option| option.expert);
        if source.expert || option_expert {
            return Err(format!(
                "`{}` needs expert mode: {}",
                source.id,
                context::EXPERT_HINT
            ));
        }
    }
    Ok(())
}

fn render_text(report: &FlushReport, units: Units) -> String {
    let mut out = String::new();
    if report.dry_run {
        let _ = writeln!(out, "Dry run: nothing was deleted.");
    }
    for option in &report.options {
        if option.deleted == 0 && option.skipped.is_empty() && option.failed.is_empty() {
            continue;
        }
        let _ = write!(
            out,
            "{}/{}  {}  {} deleted",
            option.cleaner,
            option.option,
            option.freed.display(units),
            option.deleted
        );
        if !option.skipped.is_empty() {
            let _ = write!(out, "  {} skipped", option.skipped.len());
        }
        if !option.failed.is_empty() {
            let _ = write!(out, "  {} failed", option.failed.len());
        }
        out.push('\n');
    }
    for blocked in &report.blocked {
        let _ = writeln!(out, "{}  skipped: {}", blocked.cleaner, blocked.reason);
    }
    if !report.refused.is_empty() {
        let _ = writeln!(out, "{} protected items refused", report.refused.len());
    }
    let _ = writeln!(
        out,
        "Total  {}  {} deleted",
        report.freed().display(units),
        report.deleted()
    );
    out
}

#[cfg(test)]
mod tests {
    use super::{render_text, require_expert, selection};
    use flushr_clean::{Blocked, FlushReport};
    use flushr_core::catalog::{Catalog, CatalogData};
    use flushr_core::rules::CleanerId;

    fn catalog() -> Catalog {
        let (rules, _) = flushr_cleanerml::load_embedded();
        Catalog::build(&rules, &CatalogData::embedded().unwrap()).0
    }

    #[test]
    fn defaults_and_extra_options_are_selected() {
        let catalog = catalog();
        let refs = selection(
            &catalog,
            &["google_chrome".to_owned()],
            &["google_chrome/cookies".to_owned()],
        )
        .unwrap();
        let names: Vec<_> = refs
            .iter()
            .map(|r| r.option.as_ref().unwrap().as_str())
            .collect();
        assert!(names.contains(&"crash_reports"));
        assert!(names.contains(&"cookies"));
        assert!(!names.contains(&"passwords"));
    }

    #[test]
    fn expert_only_sources_need_expert_mode() {
        let catalog = catalog();
        let cleaners = ["deepscan".to_owned()];
        let refs = selection(&catalog, &[], &["deepscan/tmp".to_owned()]).unwrap();
        let error = require_expert(&catalog, &cleaners, &[], false).unwrap_err();
        assert!(error.contains("needs expert mode"), "{error}");
        assert!(require_expert(&catalog, &[], &refs, false).is_err());
        assert!(require_expert(&catalog, &cleaners, &refs, true).is_ok());
        let chrome = selection(&catalog, &["google_chrome".to_owned()], &[]).unwrap();
        assert!(require_expert(&catalog, &[], &chrome, false).is_ok());
    }

    #[test]
    fn unknown_and_unsupported_options_are_rejected() {
        let catalog = catalog();
        assert!(selection(&catalog, &["nope".to_owned()], &[]).is_err());
        assert!(selection(&catalog, &[], &["google_chrome/nope".to_owned()]).is_err());
        assert!(selection(&catalog, &[], &["windows_explorer/thumbnails".to_owned()]).is_err());
        assert!(selection(&catalog, &[], &["google_chrome".to_owned()]).is_err());
    }

    #[test]
    fn text_lists_blocked_sources_and_total() {
        let report = FlushReport {
            dry_run: true,
            blocked: vec![Blocked {
                cleaner: CleanerId::new("google_chrome"),
                reason: "chrome.exe is running".to_owned(),
            }],
            ..FlushReport::default()
        };
        assert_eq!(
            render_text(&report, flushr_core::size::Units::Iec),
            "Dry run: nothing was deleted.\ngoogle_chrome  skipped: chrome.exe is running\nTotal  0 B  0 deleted\n"
        );
    }
}
