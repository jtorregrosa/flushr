//! `flushr cookies`: list the cookie hosts on this machine and edit the
//! *cookies to keep* list.

use std::fmt::Write as _;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Args, Subcommand};
use flushr_clean::{CookieHosts, cookie_hosts};
use flushr_core::cookies::{KeepList, normalize_domain};
use flushr_core::rules::{ActionKind, RuleSet};
use flushr_scan::{
    CancelToken, ItemKind, Operation, OptionRef, ScanRequest, Scanner, Selection, Target,
};

/// Arguments of `flushr cookies`.
#[derive(Debug, Args)]
pub(crate) struct CookiesArgs {
    #[command(subcommand)]
    command: CookiesCommand,
}

#[derive(Debug, Subcommand)]
enum CookiesCommand {
    /// List the hosts that have cookies in any browser, marking the kept ones. Reads only.
    Hosts {
        /// Print JSON instead of text.
        #[arg(long)]
        json: bool,
    },
    /// Show or change the cookies to keep. A domain also keeps its subdomains.
    Keep {
        /// Keep cookies of this domain (repeatable).
        #[arg(long = "add", value_name = "DOMAIN")]
        add: Vec<String>,
        /// Stop keeping cookies of this domain (repeatable).
        #[arg(long = "remove", value_name = "DOMAIN")]
        remove: Vec<String>,
        /// Print JSON instead of text.
        #[arg(long)]
        json: bool,
    },
}

/// Runs the command. Exits with 2 when the keep list cannot be read or a
/// domain is invalid.
pub(crate) fn run(args: &CookiesArgs) -> io::Result<ExitCode> {
    let list = match flushr_settings::load_keep_list() {
        Ok(list) => list,
        Err(error) => {
            writeln!(io::stderr().lock(), "{error}")?;
            return Ok(ExitCode::from(2));
        }
    };
    match &args.command {
        CookiesCommand::Hosts { json } => hosts(&list, *json),
        CookiesCommand::Keep { add, remove, json } => keep(list, add, remove, *json),
    }
}

fn hosts(list: &KeepList, json: bool) -> io::Result<ExitCode> {
    let (rules, _) = flushr_cleanerml::load_embedded();
    let found = cookie_hosts(cookie_files(&rules).iter().map(PathBuf::as_path));
    let out = if json {
        render_hosts_json(list, &found)?
    } else {
        render_hosts_text(list, &found)
    };
    io::stdout().lock().write_all(out.as_bytes())?;
    Ok(ExitCode::SUCCESS)
}

/// The cookie databases found by every option with a `cookie` action.
fn cookie_files(rules: &RuleSet) -> Vec<PathBuf> {
    let refs: Vec<OptionRef> = rules
        .cleaners
        .iter()
        .flat_map(|cleaner| {
            cleaner
                .options
                .iter()
                .filter(|option| option.actions.iter().any(|a| a.kind == ActionKind::Cookie))
                .map(|option| OptionRef {
                    cleaner: cleaner.id.clone(),
                    option: Some(option.id.clone()),
                })
        })
        .collect();
    let request = ScanRequest {
        selection: Selection::Only(refs),
        ..ScanRequest::default()
    };
    let report = Scanner::new(
        rules,
        flushr_clean::Session::current().environment(),
        flushr_clean::Session::current().registry(),
    )
    .scan(&request, None, &CancelToken::new());
    let mut files = Vec::new();
    for item in report.options.iter().flat_map(|o| &o.items) {
        let is_cookie =
            matches!(&item.operation, Operation::Modify { command } if command == "cookie");
        if let (true, ItemKind::File, Target::Path { path }) = (is_cookie, item.kind, &item.target)
            && !files.contains(path)
        {
            files.push(path.clone());
        }
    }
    files
}

fn render_hosts_text(list: &KeepList, found: &CookieHosts) -> String {
    let mut out = String::new();
    for host in &found.hosts {
        if list.keeps(host) {
            let _ = writeln!(out, "{host}  [kept]");
        } else {
            let _ = writeln!(out, "{host}");
        }
    }
    if !found.errors.is_empty() {
        let _ = writeln!(out, "\n{} databases could not be read:", found.errors.len());
        for (path, message) in &found.errors {
            let _ = writeln!(out, "  {}: {message}", path.display());
        }
    }
    out
}

fn render_hosts_json(list: &KeepList, found: &CookieHosts) -> io::Result<String> {
    let value = serde_json::json!({
        "hosts": found
            .hosts
            .iter()
            .map(|host| serde_json::json!({ "host": host, "kept": list.keeps(host) }))
            .collect::<Vec<_>>(),
        "errors": found
            .errors
            .iter()
            .map(|(path, message)| serde_json::json!({ "path": path, "message": message }))
            .collect::<Vec<_>>(),
    });
    let mut out = serde_json::to_string_pretty(&value).map_err(io::Error::other)?;
    out.push('\n');
    Ok(out)
}

fn keep(mut list: KeepList, add: &[String], remove: &[String], json: bool) -> io::Result<ExitCode> {
    if let Some(error) = add
        .iter()
        .chain(remove)
        .find_map(|domain| normalize_domain(domain).err())
    {
        writeln!(io::stderr().lock(), "{error}")?;
        return Ok(ExitCode::from(2));
    }
    let mut changed = false;
    for domain in remove {
        changed |= list.remove(domain);
    }
    for domain in add {
        changed |= list.insert(domain).map_err(io::Error::other)?;
    }
    if changed && let Err(error) = flushr_settings::save_keep_list(&list) {
        writeln!(io::stderr().lock(), "{error}")?;
        return Ok(ExitCode::from(2));
    }
    let out = render_keep(&list, json)?;
    io::stdout().lock().write_all(out.as_bytes())?;
    Ok(ExitCode::SUCCESS)
}

fn render_keep(list: &KeepList, json: bool) -> io::Result<String> {
    if json {
        let mut out = serde_json::to_string_pretty(list).map_err(io::Error::other)?;
        out.push('\n');
        Ok(out)
    } else {
        Ok(list.iter().fold(String::new(), |mut out, domain| {
            let _ = writeln!(out, "{domain}");
            out
        }))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::PathBuf;

    use super::{render_hosts_text, render_keep};
    use flushr_clean::CookieHosts;
    use flushr_core::cookies::KeepList;

    #[test]
    fn hosts_mark_the_kept_ones() {
        let list = KeepList::from_domains(["github.com"]).unwrap();
        let found = CookieHosts {
            hosts: BTreeSet::from(["api.github.com".to_owned(), "ads.example".to_owned()]),
            errors: vec![(PathBuf::from(r"C:\x\Cookies"), "locked".to_owned())],
        };
        assert_eq!(
            render_hosts_text(&list, &found),
            "ads.example\napi.github.com  [kept]\n\n1 databases could not be read:\n  C:\\x\\Cookies: locked\n"
        );
    }

    #[test]
    fn keep_list_renders_one_domain_per_line_or_json() {
        let list = KeepList::from_domains(["b.com", "a.com"]).unwrap();
        assert_eq!(render_keep(&list, false).unwrap(), "a.com\nb.com\n");
        assert_eq!(
            render_keep(&list, true).unwrap(),
            "[\n  \"a.com\",\n  \"b.com\"\n]\n"
        );
    }
}
