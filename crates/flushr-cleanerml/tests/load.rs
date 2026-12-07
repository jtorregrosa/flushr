//! Behaviour of the loader against small inline rule files and the shipped corpus.

use flushr_cleanerml::{IssueReason, load, load_embedded};
use flushr_core::rules::{
    ActionKind, NativeCommand, OptionId, ProjectMatch, RunningDetector, Search,
};

/// Lines 1–3 of every fixture; the first option starts on line 4.
const HEAD: &str = "<cleaner id=\"t\">\n  <label>T</label>\n  <var name=\"base\"><value>%LocalAppData%\\T</value></var>\n";

/// An option `o` on lines 4–6 whose first action is on line 7.
fn option(actions: &str) -> String {
    format!(
        "  <option id=\"o\">\n    <label>O</label>\n    <description>D</description>\n{actions}  </option>\n"
    )
}

/// A valid option `keep`, so the cleaner survives when `o` is dropped.
const KEEP: &str = "  <option id=\"keep\">\n    <label>K</label>\n    <description>D</description>\n    <action command=\"delete\" search=\"file\" path=\"$$base$$\\k.log\"/>\n  </option>\n";

fn cleaner(body: &str) -> String {
    format!("{HEAD}{body}{KEEP}</cleaner>\n")
}

/// Loads one fixture file and returns its issues as display strings.
fn issues(xml: &str) -> Vec<String> {
    let (rules, report) = load([("t.xml", xml)]);
    // Whatever was rejected, the valid option survives when the cleaner itself is fine.
    if let Some(t) = rules.cleaner("t") {
        assert!(t.option("keep").is_some());
    }
    report.issues.iter().map(ToString::to_string).collect()
}

fn action_issue(action: &str) -> Vec<String> {
    issues(&cleaner(&option(&format!("    {action}\n"))))
}

// --- Spec: the model keeps the meaning of the rules -------------------------------------------

#[test]
fn google_chrome_is_modelled() {
    let (rules, report) = load_embedded();
    assert!(report.is_empty(), "{:#?}", report.issues);

    let chrome = rules.cleaner("google_chrome").expect("google_chrome ships");
    assert_eq!(chrome.label, "Google Chrome");
    assert!(chrome.running.contains(&RunningDetector::Exe {
        name: "chrome.exe".into(),
        same_user: true
    }));

    let cache = chrome.option("cache").expect("cache option");
    let first = &cache.actions[0];
    assert_eq!(first.kind, ActionKind::Delete);
    assert_eq!(first.search, Some(Search::File));
    assert_eq!(
        first.path.as_ref().map(ToString::to_string).as_deref(),
        Some("$$base$$/Safe Browsing Channel IDs-journal")
    );
}

#[test]
fn warnings_are_preserved() {
    let (rules, _) = load_embedded();
    let brave = rules.cleaner("brave").expect("brave ships");
    assert!(
        brave
            .options
            .iter()
            .any(|o| o.warning.as_deref() == Some("This option will delete your saved passwords."))
    );
}

#[test]
fn shipped_rules_load_cleanly() {
    let (rules, report) = load_embedded();
    assert!(report.is_empty(), "{:#?}", report.issues);
    assert!(!rules.cleaners.is_empty());
    // 63 Windows cleaners from the vendored corpus (the deep scan is retired) plus the 29
    // flushr-authored cleaners in `rules/`.
    assert!(rules.cleaners.len() <= 92, "only Windows cleaners are kept");
    assert!(rules.cleaners.windows(2).all(|w| w[0].id < w[1].id));
}

#[test]
fn shipped_rules_include_the_authored_system_cleaner() {
    let (rules, _) = load_embedded();
    let system = rules.cleaner("system").expect("system cleaner");
    assert_eq!(system.label, "System");
    let ids: Vec<&str> = system.options.iter().map(|o| o.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "tmp",
            "windows_tmp",
            "logs",
            "memory_dump",
            "prefetch",
            "muicache",
            "recycle_bin",
            "dns_cache",
            "clipboard",
            "updates"
        ]
    );
    let updates = system.option("updates").expect("updates");
    assert_eq!(
        updates.warning.as_deref(),
        Some("Removing downloaded updates may prevent uninstalling some updates.")
    );
    assert_eq!(updates.actions[0].search, Some(Search::WalkAll));
    assert!(
        system
            .options
            .iter()
            .all(|o| o.unsupported_commands().is_empty())
    );
}

/// Ids of the developer tool cleaners authored by flushr.
const DEVELOPER_TOOLS: [&str; 18] = [
    "cargo",
    "composer",
    "coursier",
    "dart",
    "deno",
    "go",
    "gradle",
    "jetbrains",
    "maven",
    "npm",
    "nuget",
    "pip",
    "playwright",
    "poetry",
    "puppeteer",
    "vcpkg",
    "visual_studio",
    "yarn",
];

#[test]
fn shipped_rules_include_the_developer_tool_cleaners() {
    let (rules, _) = load_embedded();
    for id in DEVELOPER_TOOLS {
        let cleaner = rules.cleaner(id).unwrap_or_else(|| panic!("{id} ships"));
        assert!(
            cleaner
                .options
                .iter()
                .all(|o| o.unsupported_commands().is_empty() && !o.actions.is_empty()),
            "{id}"
        );
    }
    let jetbrains = rules.cleaner("jetbrains").expect("jetbrains");
    assert!(jetbrains.running.contains(&RunningDetector::Exe {
        name: "idea64.exe".into(),
        same_user: true
    }));
}

#[test]
fn developer_tool_cleaners_never_touch_tools_settings_or_environments() {
    let (rules, _) = load_embedded();
    let paths: Vec<String> = DEVELOPER_TOOLS
        .iter()
        .filter_map(|id| rules.cleaner(id))
        .flat_map(|c| c.options.iter())
        .flat_map(|o| o.actions.iter())
        .filter_map(|a| a.path.as_ref().map(|p| p.raw().to_lowercase()))
        .collect();
    assert_ne!(paths, Vec::<String>::new());
    for forbidden in [
        r"\.cargo\bin",
        r"%appdata%\jetbrains",
        r"%appdata%\composer",
        r"pub\cache\bin",
        "global_packages",
        "virtualenvs",
        r"coursier\cache\arc",
        "pnpm",
        r"\uv\",
        ".bun",
    ] {
        assert!(
            paths.iter().all(|p| !p.contains(forbidden)),
            "{forbidden} is touched"
        );
    }
    // Only fixed folders below the profile or local app data.
    assert!(
        paths
            .iter()
            .all(|p| p.starts_with(r"%localappdata%\") || p.starts_with(r"%userprofile%\")),
        "{paths:#?}"
    );
}

#[test]
fn shipped_rules_snapshot() {
    let (rules, _) = load_embedded();
    let mut out = String::new();
    for cleaner in &rules.cleaners {
        out.push_str(cleaner.id.as_str());
        out.push('\n');
        for option in &cleaner.options {
            out.push_str("  ");
            out.push_str(option.id.as_str());
            let unsupported = option.unsupported_commands();
            if !unsupported.is_empty() {
                out.push_str("  [unsupported: ");
                out.push_str(&unsupported.join(", "));
                out.push(']');
            }
            out.push('\n');
        }
    }
    insta::assert_snapshot!(out);
}

// --- Spec: only rules for Windows are kept ------------------------------------------------------

#[test]
fn non_windows_cleaners_are_skipped_silently() {
    for os in ["linux", "!windows", "unix,!macos"] {
        let xml = cleaner("").replacen(
            "<cleaner id=\"t\">",
            &format!("<cleaner id=\"t\" os=\"{os}\">"),
            1,
        );
        let (rules, report) = load([("t.xml", xml.as_str())]);
        assert!(rules.cleaners.is_empty(), "os={os}");
        assert!(report.is_empty(), "os={os}");
    }
}

#[test]
fn non_windows_actions_and_options_are_dropped_silently() {
    let body = option(
        "    <action command=\"delete\" search=\"file\" path=\"$$base$$\\a\" os=\"linux\"/>\n    <action command=\"delete\" search=\"file\" path=\"$$base$$\\b\"/>\n",
    ) + "  <option id=\"linux_only\">\n    <label>L</label>\n    <description>D</description>\n    <action command=\"delete\" search=\"file\" path=\"~/.cache\" os=\"linux\"/>\n  </option>\n"
        + "  <option id=\"mac\" os=\"macos\">\n    <label>M</label>\n    <description>D</description>\n    <action command=\"delete\" search=\"file\" path=\"$$base$$\\m\"/>\n  </option>\n";
    let xml = cleaner(&body);
    let (rules, report) = load([("t.xml", xml.as_str())]);
    assert!(report.is_empty(), "{:#?}", report.issues);

    let t = rules.cleaner("t").expect("cleaner kept");
    let ids: Vec<&str> = t.options.iter().map(|o| o.id.as_str()).collect();
    assert_eq!(ids, ["o", "keep"]);
    let o = t.option("o").expect("o kept");
    assert_eq!(o.actions.len(), 1);
    assert_eq!(
        o.actions[0]
            .path
            .as_ref()
            .map(ToString::to_string)
            .as_deref(),
        Some("$$base$$\\b")
    );
}

// --- Spec: unsupported commands are explicit -----------------------------------------------------

#[test]
#[allow(clippy::too_many_lines, reason = "one table row per Windows command")]
fn windows_commands_map_to_kinds() {
    let table: &[(&str, &str, ActionKind)] = &[
        (
            "delete",
            "search=\"file\" path=\"$$base$$\\x\"",
            ActionKind::Delete,
        ),
        (
            "sqlite.vacuum",
            "search=\"file\" path=\"$$base$$\\x\"",
            ActionKind::SqliteVacuum,
        ),
        (
            "winreg",
            "path=\"HKCU\\Software\\T\" name=\"V\"",
            ActionKind::WinReg {
                name: Some("V".into()),
            },
        ),
        (
            "cookie",
            "search=\"file\" path=\"$$base$$\\x\"",
            ActionKind::Cookie,
        ),
        (
            "chrome.autofill",
            "search=\"file\" path=\"$$base$$\\x\"",
            ActionKind::ChromeAutofill,
        ),
        (
            "chrome.databases_db",
            "search=\"file\" path=\"$$base$$\\x\"",
            ActionKind::ChromeDatabasesDb,
        ),
        (
            "chrome.favicons",
            "search=\"file\" path=\"$$base$$\\x\"",
            ActionKind::ChromeFavicons,
        ),
        (
            "chrome.history",
            "search=\"file\" path=\"$$base$$\\x\"",
            ActionKind::ChromeHistory,
        ),
        (
            "chrome.keywords",
            "search=\"file\" path=\"$$base$$\\x\"",
            ActionKind::ChromeKeywords,
        ),
        (
            "mozilla.favicons",
            "search=\"file\" path=\"$$base$$\\x\"",
            ActionKind::MozillaFavicons,
        ),
        (
            "mozilla.url.history",
            "search=\"file\" path=\"$$base$$\\x\"",
            ActionKind::MozillaUrlHistory,
        ),
        (
            "json",
            "search=\"file\" path=\"$$base$$\\x\" address=\"a/b\"",
            ActionKind::Json {
                address: "a/b".into(),
            },
        ),
        (
            "ini",
            "search=\"file\" path=\"$$base$$\\x\" section=\"s\"",
            ActionKind::Ini {
                section: "s".into(),
                parameter: None,
            },
        ),
        (
            "office_registrymodifications",
            "search=\"file\" path=\"$$base$$\\x\"",
            ActionKind::OfficeRegistryModifications,
        ),
        ("process", "cmd=\"x.exe\"", unsupported("process")),
        (
            "process.terminate",
            "name=\"x.exe\"",
            unsupported("process.terminate"),
        ),
        (
            "win.shell.change.notify",
            "",
            ActionKind::Native(NativeCommand::ShellChangeNotify),
        ),
    ];
    assert_eq!(table.len(), 17);

    for (command, attrs, expected) in table {
        let xml = cleaner(&option(&format!(
            "    <action command=\"{command}\" {attrs}/>\n"
        )));
        let (rules, report) = load([("t.xml", xml.as_str())]);
        assert!(report.is_empty(), "{command}: {:#?}", report.issues);
        let action = &rules
            .cleaner("t")
            .and_then(|t| t.option("o"))
            .expect(command)
            .actions[0];
        assert_eq!(&action.kind, expected, "{command}");
    }
}

fn unsupported(command: &str) -> ActionKind {
    ActionKind::Unsupported {
        command: command.into(),
    }
}

#[test]
fn unsupported_commands_are_listed_on_the_option() {
    let xml = cleaner(&option(
        "    <action command=\"process.terminate\" name=\"x.exe\"/>\n    <action command=\"delete\" search=\"file\" path=\"$$base$$\\x\"/>\n",
    ));
    let (rules, _) = load([("t.xml", xml.as_str())]);
    let o = rules
        .cleaner("t")
        .and_then(|t| t.option("o"))
        .expect("o kept");
    assert_eq!(o.unsupported_commands(), ["process.terminate"]);
}

#[test]
fn native_commands_need_no_search_or_path() {
    let xml = cleaner(&option(
        "    <action command=\"flushr.recycle_bin\"/>\n    <action command=\"flushr.dns_cache\"/>\n    <action command=\"flushr.clipboard\"/>\n",
    ));
    let (rules, report) = load([("t.xml", xml.as_str())]);
    assert_eq!(report.issues.len(), 0);
    let o = rules
        .cleaner("t")
        .and_then(|t| t.option("o"))
        .expect("o kept");
    let kinds: Vec<_> = o.actions.iter().map(|a| a.kind.clone()).collect();
    assert_eq!(
        kinds,
        [
            ActionKind::Native(NativeCommand::RecycleBin),
            ActionKind::Native(NativeCommand::DnsCache),
            ActionKind::Native(NativeCommand::Clipboard),
        ]
    );
    assert!(
        o.actions
            .iter()
            .all(|a| a.search.is_none() && a.path.is_none())
    );
    assert_eq!(o.unsupported_commands().len(), 0);
}

#[test]
fn native_commands_reject_a_path() {
    assert_eq!(
        action_issue("<action command=\"flushr.recycle_bin\" path=\"$$base$$\\x\"/>"),
        ["t.xml:7 [t/o]: `<action>` has invalid `path=\"$$base$$\\x\"`"]
    );
    assert_eq!(
        action_issue("<action command=\"flushr.clipboard\" search=\"file\"/>"),
        ["t.xml:7 [t/o]: `<action>` has invalid `search=\"file\"`"]
    );
}

#[test]
fn unknown_command_drops_the_option() {
    assert_eq!(
        action_issue("<action command=\"format_disk\" search=\"file\" path=\"C:\\\"/>"),
        ["t.xml:7 [t/o]: unknown command `format_disk`"]
    );
}

// --- Spec: malformed rules are isolated ----------------------------------------------------------

#[test]
fn missing_attribute() {
    assert_eq!(
        action_issue("<action search=\"file\" path=\"$$base$$\\x\"/>"),
        ["t.xml:7 [t/o]: `<action>` is missing attribute `command`"]
    );
    assert_eq!(
        action_issue("<action command=\"delete\" path=\"$$base$$\\x\"/>"),
        ["t.xml:7 [t/o]: `<action>` is missing attribute `search`"]
    );
    assert_eq!(
        action_issue("<action command=\"delete\" search=\"file\"/>"),
        ["t.xml:7 [t/o]: `<action>` is missing attribute `path`"]
    );
}

#[test]
fn invalid_attribute() {
    assert_eq!(
        action_issue("<action command=\"delete\" search=\"walk\" path=\"$$base$$\\x\"/>"),
        ["t.xml:7 [t/o]: `<action>` has invalid `search=\"walk\"`"]
    );
    assert_eq!(
        action_issue(
            "<action command=\"delete\" search=\"walk.all\" type=\"x\" path=\"$$base$$\\x\"/>"
        ),
        ["t.xml:7 [t/o]: `<action>` has invalid `type=\"x\"`"]
    );
}

#[test]
fn invalid_regex() {
    let (_, report) = load([(
        "t.xml",
        cleaner(&option("    <action command=\"delete\" search=\"walk.files\" path=\"$$base$$\" regex=\"(\"/>\n"))
            .as_str(),
    )]);
    let [issue] = report.issues.as_slice() else {
        panic!("{:#?}", report.issues)
    };
    assert_eq!(
        (issue.line, issue.option.as_ref().map(OptionId::as_str)),
        (7, Some("o"))
    );
    assert!(
        matches!(&issue.reason, IssueReason::InvalidRegex { attribute, .. } if attribute == "regex")
    );
}

#[test]
fn undefined_variable() {
    assert_eq!(
        action_issue("<action command=\"delete\" search=\"walk.all\" path=\"$$cache$$\"/>"),
        ["t.xml:7 [t/o]: undefined variable `$$cache$$`"]
    );
}

#[test]
fn builtin_variables_need_no_declaration() {
    assert_eq!(
        action_issue(
            "<action command=\"delete\" search=\"walk.all\" path=\"$$ProgramFiles$$\\T\"/>"
        ),
        Vec::<String>::new()
    );
}

#[test]
fn invalid_path() {
    let found = action_issue("<action command=\"delete\" search=\"walk.all\" path=\"$$base\"/>");
    assert_eq!(found.len(), 1);
    assert!(
        found[0].starts_with("t.xml:7 [t/o]: invalid path `$$base`"),
        "{found:?}"
    );
}

#[test]
fn missing_element() {
    let body = "  <option id=\"o\">\n    <label>O</label>\n    <action command=\"delete\" search=\"file\" path=\"$$base$$\\x\"/>\n  </option>\n";
    assert_eq!(
        issues(&cleaner(body)),
        ["t.xml:4 [t/o]: `<option>` is missing `<description>`"]
    );
}

#[test]
fn duplicate_element() {
    let body = "  <option id=\"o\">\n    <label>O</label>\n    <label>O2</label>\n    <description>D</description>\n    <action command=\"delete\" search=\"file\" path=\"$$base$$\\x\"/>\n  </option>\n";
    assert_eq!(
        issues(&cleaner(body)),
        ["t.xml:6 [t/o]: `<option>` has more than one `<label>`"]
    );
}

#[test]
fn unknown_element_in_option() {
    assert_eq!(
        issues(&cleaner(&option("    <shred/>\n"))),
        ["t.xml:7 [t/o]: `<option>` has unknown child `<shred>`"]
    );
}

#[test]
fn empty_option() {
    assert_eq!(
        issues(&cleaner(&option(""))),
        ["t.xml:4 [t/o]: option has no actions"]
    );
}

#[test]
fn duplicate_option_keeps_the_first() {
    let body =
        option("    <action command=\"delete\" search=\"file\" path=\"$$base$$\\first\"/>\n")
            + &option(
                "    <action command=\"delete\" search=\"file\" path=\"$$base$$\\second\"/>\n",
            );
    let xml = cleaner(&body);
    let (rules, report) = load([("t.xml", xml.as_str())]);
    let found: Vec<String> = report.issues.iter().map(ToString::to_string).collect();
    assert_eq!(
        found,
        ["t.xml:9 [t/o]: duplicate option id; the first one is kept"]
    );
    let o = rules
        .cleaner("t")
        .and_then(|t| t.option("o"))
        .expect("first kept");
    assert_eq!(
        o.actions[0]
            .path
            .as_ref()
            .map(ToString::to_string)
            .as_deref(),
        Some("$$base$$\\first")
    );
}

#[test]
fn cleaner_faults_drop_the_cleaner_only() {
    let broken = "<cleaner id=\"broken\">\n  <label>B</label>\n  <gadget/>\n</cleaner>\n";
    let missing_label = "<cleaner id=\"nolabel\">\n  <option id=\"o\"/>\n</cleaner>\n";
    let no_id = "<cleaner>\n  <label>X</label>\n</cleaner>\n";
    let good = cleaner("");
    let (rules, report) = load([
        ("a.xml", broken),
        ("b.xml", missing_label),
        ("c.xml", no_id),
        ("t.xml", good.as_str()),
    ]);
    let found: Vec<String> = report.issues.iter().map(ToString::to_string).collect();
    assert_eq!(
        found,
        [
            "a.xml:3 [broken]: `<cleaner>` has unknown child `<gadget>`",
            "b.xml:1 [nolabel]: `<cleaner>` is missing `<label>`",
            "c.xml:1: `<cleaner>` is missing attribute `id`",
        ]
    );
    let ids: Vec<&str> = rules.cleaners.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["t"]);
}

#[test]
fn duplicate_cleaner_keeps_the_first_file() {
    let xml = cleaner("");
    let (rules, report) = load([("z.xml", xml.as_str()), ("a.xml", xml.as_str())]);
    let found: Vec<String> = report.issues.iter().map(ToString::to_string).collect();
    assert_eq!(
        found,
        ["z.xml:1 [t]: duplicate cleaner id, already loaded from `a.xml`"]
    );
    assert_eq!(rules.cleaners.len(), 1);
}

#[test]
fn file_level_faults() {
    let (rules, report) = load([
        (
            "doctype.xml",
            "<?xml version=\"1.0\"?>\n<!DOCTYPE cleaner [<!ENTITY x \"boom\">]>\n<cleaner id=\"d\"><label>&x;</label></cleaner>\n",
        ),
        (
            "entity.xml",
            "<cleaner id=\"e\">\n  <label>&x;</label>\n</cleaner>\n",
        ),
        ("malformed.xml", "<cleaner id=\"m\">\n  <label>M</label>\n"),
        ("root.xml", "<rules/>\n"),
    ]);
    assert!(rules.cleaners.is_empty());
    let reasons: Vec<(&str, usize, &IssueReason)> = report
        .issues
        .iter()
        .map(|i| (i.file.as_str(), i.line, &i.reason))
        .collect();
    assert_eq!(reasons.len(), 4, "{reasons:#?}");
    assert_eq!(reasons[0], ("doctype.xml", 2, &IssueReason::DocType));
    assert_eq!(
        reasons[1],
        (
            "entity.xml",
            2,
            &IssueReason::UnexpectedEntity { name: "x".into() }
        )
    );
    assert!(matches!(
        reasons[2],
        ("malformed.xml", _, IssueReason::MalformedXml { .. })
    ));
    assert_eq!(
        reasons[3],
        (
            "root.xml",
            1,
            &IssueReason::NotACleaner {
                element: "rules".into()
            }
        )
    );
}

#[test]
fn shipped_rules_include_the_projects_cleaner() {
    let (rules, _) = load_embedded();
    let projects = rules.cleaner("projects").expect("projects ships");
    let actions: Vec<_> = projects
        .options
        .iter()
        .flat_map(|o| o.actions.iter())
        .collect();
    assert!(actions.iter().all(|a| a.search == Some(Search::Project)));
    let node = projects.option("node_modules").expect("node_modules");
    assert_eq!(
        node.actions[0].project,
        Some(ProjectMatch {
            marker: Some("package.json".into()),
            inside: None
        })
    );
    let venv = projects.option("python_venv").expect("python_venv");
    assert!(venv.actions.iter().all(|a| {
        a.project
            .as_ref()
            .is_some_and(|p| p.inside.as_deref() == Some("pyvenv.cfg"))
    }));
    let gradle = projects.option("gradle_build").expect("gradle_build");
    assert!(gradle.actions.iter().any(|a| {
        a.path.as_ref().map(flushr_core::rules::PathTemplate::raw) == Some(".cxx")
            && a.project.as_ref().and_then(|p| p.marker.as_deref()) == Some("build.gradle*")
    }));
}

#[test]
fn shipped_rules_include_the_vscode_extensions_cleaner() {
    let (rules, _) = load_embedded();
    let cleaner = rules
        .cleaner("vscode_extensions")
        .expect("vscode_extensions ships");
    let ids: Vec<_> = cleaner.options.iter().map(|o| o.id.as_str()).collect();
    assert_eq!(ids, ["obsolete", "cpptools_ipch"]);
    let obsolete = &cleaner.options[0];
    assert_eq!(obsolete.actions.len(), 4);
    assert!(
        obsolete
            .actions
            .iter()
            .all(|a| a.search == Some(Search::Obsolete))
    );
    assert!(cleaner.options[1].warning.is_some());
    assert!(cleaner.running.contains(&RunningDetector::Exe {
        name: "Code.exe".into(),
        same_user: true
    }));
}

#[test]
fn project_actions_need_plain_relative_paths_and_names() {
    let valid = [
        r#"<action command="delete" search="flushr.project" path="node_modules" marker="package.json"/>"#,
        r#"<action command="delete" search="flushr.project" path=".next\cache" marker="*.json"/>"#,
        r#"<action command="delete" search="flushr.project" path=".venv" inside="pyvenv.cfg"/>"#,
    ];
    for action in valid {
        assert_eq!(action_issue(action), Vec::<String>::new(), "{action}");
    }
    let invalid = [
        (
            r#"<action command="delete" search="flushr.project" path="%Temp%\x"/>"#,
            r#"`<action>` has invalid `path="%Temp%\x"`"#,
        ),
        (
            r#"<action command="delete" search="flushr.project" path="..\x"/>"#,
            r#"`<action>` has invalid `path="..\x"`"#,
        ),
        (
            r#"<action command="delete" search="flushr.project" path="C:\x"/>"#,
            r#"`<action>` has invalid `path="C:\x"`"#,
        ),
        (
            r#"<action command="delete" search="flushr.project" path="*.tmp"/>"#,
            r#"`<action>` has invalid `path="*.tmp"`"#,
        ),
        (
            r#"<action command="delete" search="flushr.project" path="x" marker="a\b"/>"#,
            r#"`<action>` has invalid `marker="a\b"`"#,
        ),
        (
            r#"<action command="delete" search="flushr.project" path="x" inside="*.cfg"/>"#,
            r#"`<action>` has invalid `inside="*.cfg"`"#,
        ),
    ];
    for (action, message) in invalid {
        assert_eq!(
            action_issue(action),
            [format!("t.xml:7 [t/o]: {message}")],
            "{action}"
        );
    }
}
