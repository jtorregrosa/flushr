//! Translation of one winapp2 entry into a cleaner option.
//!
//! The mapping follows BleachBit's `Winapp.py` except where `design.md` of the `winapp2-rules`
//! change says otherwise. Everything here is pure: paths stay unexpanded templates, and the
//! scanner decides later what exists.

use flushr_core::rules::{
    Action, ActionKind, CleanerOption, Detection, EntryKind, Exclusion, Filter, OptionId,
    PathTemplate, Pattern, Search,
};

use crate::ini::{Entry, KeyLine};
use crate::{Issue, IssueReason};

/// How an entry says where it belongs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum GroupKey {
    /// `Section=<name>`.
    Section(String),
    /// `LangSecRef=<number>`, as written.
    LangSecRef(String),
}

/// A translated entry. The option id is assigned when the entry joins its source.
#[derive(Debug)]
pub(crate) struct Translated {
    /// Where the entry belongs.
    pub(crate) group: GroupKey,
    /// The option, with an empty id.
    pub(crate) option: CleanerOption,
}

/// `SpecialDetect` codes and the registry keys BleachBit probes for them.
const SPECIAL_DETECT: &[(&str, &str)] = &[
    ("DET_CHROME", r"HKCU\Software\Google\Chrome"),
    ("DET_MOZILLA", r"HKCU\Software\Mozilla\Firefox"),
    ("DET_OPERA", r"HKCU\Software\Opera Software"),
    (
        "DET_THUNDERBIRD",
        r"HKLM\SOFTWARE\Clients\Mail\Mozilla Thunderbird",
    ),
    ("DET_WINDOWS", r"HKCU\Software\Microsoft"),
    ("DET_SPACE_QUEST", r"HKCU\Software\Sierra Games\Space Quest"),
];

/// Registry hives a key may start with.
const HIVES: &[&str] = &[
    "HKCU",
    "HKLM",
    "HKCR",
    "HKU",
    "HKCC",
    "HKEY_CURRENT_USER",
    "HKEY_LOCAL_MACHINE",
    "HKEY_CLASSES_ROOT",
    "HKEY_USERS",
    "HKEY_CURRENT_CONFIG",
];

/// The Windows version flushr runs on, for `DetectOS` (Windows 10 and 11 both report 10.0).
const WINDOWS_VERSION: (u32, u32) = (10, 0);

/// What the keys of one entry add up to.
#[derive(Default)]
struct Parts {
    section: Option<String>,
    langsecref: Option<String>,
    warning: Option<String>,
    detect: Vec<Detection>,
    file_actions: Vec<Action>,
    reg_actions: Vec<(String, Option<String>, Action)>,
    exclusions: Vec<Exclusion>,
    reg_exclusions: Vec<(String, Option<String>)>,
}

impl Parts {
    /// Reads one key. Returns `Ok(false)` when `DetectOS` excludes Windows 10/11.
    fn read(&mut self, key: &KeyLine) -> Result<bool, IssueReason> {
        let value = key.value.as_str();
        match key.stem.as_str() {
            "section" => self.section = Some(value.to_owned()),
            "langsecref" => self.langsecref = Some(value.to_owned()),
            "warning" => self.warning = Some(value.to_owned()),
            "default" => {}
            "detect" => self
                .detect
                .push(Detection::RegistryKey(registry_key(value)?)),
            "detectfile" => self.detect.push(Detection::Path(path(value)?)),
            "specialdetect" => {
                let (_, probe) = SPECIAL_DETECT
                    .iter()
                    .find(|(code, _)| code.eq_ignore_ascii_case(value))
                    .ok_or_else(|| IssueReason::UnknownSpecialDetect {
                        code: value.to_owned(),
                    })?;
                self.detect
                    .push(Detection::RegistryKey((*probe).to_owned()));
            }
            "detectos" => return detect_os(value),
            "filekey" => self.file_actions.extend(file_key(key)?),
            "regkey" => {
                let (key_path, name) = reg_key(value)?;
                let template = PathTemplate::parse(&key_path).map_err(|_| {
                    IssueReason::InvalidRegistryKey {
                        key: key_path.clone(),
                    }
                })?;
                let action = Action {
                    kind: ActionKind::WinReg { name: name.clone() },
                    search: None,
                    path: Some(template),
                    filter: Filter::default(),
                    project: None,
                };
                self.reg_actions.push((key_path, name, action));
            }
            "excludekey" => match exclude_key(key)? {
                Excluded::Files(exclusion) => self.exclusions.push(exclusion),
                Excluded::Registry(key_path, name) => self.reg_exclusions.push((key_path, name)),
            },
            _ => {
                return Err(IssueReason::UnknownKey {
                    key: key.key.clone(),
                });
            }
        }
        Ok(true)
    }

    /// File actions with the exclusions attached, then registry actions not excluded.
    fn actions(self) -> Vec<Action> {
        let Self {
            mut file_actions,
            reg_actions,
            exclusions,
            reg_exclusions,
            ..
        } = self;
        for action in &mut file_actions {
            action.filter.exclude.clone_from(&exclusions);
        }
        let reg_actions = reg_actions
            .into_iter()
            .filter(|(key_path, name, _)| {
                !reg_exclusions.iter().any(|(excluded, value)| {
                    reg_excluded(key_path, name.as_deref(), excluded, value.as_deref())
                })
            })
            .map(|(_, _, action)| action);
        file_actions.into_iter().chain(reg_actions).collect()
    }
}

/// Translates `entry`. Returns `Ok(None)` when `DetectOS` excludes Windows 10/11.
pub(crate) fn translate(entry: &Entry) -> Result<Option<Translated>, Issue> {
    let fail =
        |line: usize, reason: IssueReason| Issue::new(line, Some(entry.name.clone()), reason);
    let mut parts = Parts::default();
    for key in &entry.keys {
        if !parts.read(key).map_err(|reason| fail(key.line, reason))? {
            return Ok(None);
        }
    }
    let group = match (parts.section.take(), parts.langsecref.take()) {
        (Some(section), _) => GroupKey::Section(section),
        (None, Some(number)) => GroupKey::LangSecRef(number),
        (None, None) => return Err(fail(entry.line, IssueReason::MissingGroup)),
    };
    let warning = parts.warning.take();
    let detect = std::mem::take(&mut parts.detect);
    let actions = parts.actions();
    if actions.is_empty() {
        return Err(fail(entry.line, IssueReason::EmptyEntry));
    }
    Ok(Some(Translated {
        group,
        option: CleanerOption {
            id: OptionId::new(""),
            label: option_label(&entry.name),
            description: String::new(),
            warning,
            detect,
            actions,
        },
    }))
}

/// The option label: the entry name without the `*` marker.
pub(crate) fn option_label(name: &str) -> String {
    name.replace('*', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Rewrites and validates a winapp2 path.
pub(crate) fn path(raw: &str) -> Result<PathTemplate, IssueReason> {
    let invalid = || IssueReason::InvalidPath {
        path: raw.to_owned(),
    };
    if raw.contains("$$") || raw.split(['\\', '/']).any(|part| part == "..") {
        return Err(invalid());
    }
    let mut text = raw.trim_end_matches(['\\', '/']).to_owned();
    if is_drive(&text) {
        text.push('\\');
    }
    let rewritten = rewrite_leading_var(&text);
    let starts_well = rewritten.starts_with("$$")
        || is_drive_path(&rewritten)
        || rewritten
            .strip_prefix('%')
            .and_then(|rest| rest.split_once('%'))
            .is_some_and(|(name, _)| !name.is_empty());
    if !starts_well {
        return Err(invalid());
    }
    PathTemplate::parse(&rewritten).map_err(|_| invalid())
}

fn is_drive(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

fn is_drive_path(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'\\'
}

/// `%ProgramFiles%` and `%CommonProgramFiles%` become the multi-valued built-in variables, and
/// `%LocalLowAppData%` the name the scanner knows.
fn rewrite_leading_var(text: &str) -> String {
    let Some((name, rest)) = text.strip_prefix('%').and_then(|t| t.split_once('%')) else {
        return text.to_owned();
    };
    let replacement = match name.to_ascii_lowercase().as_str() {
        "programfiles" => "$$ProgramFiles$$",
        "commonprogramfiles" => "$$CommonProgramFiles$$",
        "locallowappdata" => "%LocalAppDataLow%",
        _ => return text.to_owned(),
    };
    format!("{replacement}{rest}")
}

fn has_wildcard(text: &str) -> bool {
    text.contains(['*', '?'])
}

/// Splits `a;b;;c` into name patterns, treating `*.*` as `*`.
fn name_patterns(raw: &str) -> Vec<String> {
    raw.split(';')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| {
            if p == "*.*" {
                "*".to_owned()
            } else {
                p.to_owned()
            }
        })
        .collect()
}

/// A case-insensitive regex matching whole names against any of the glob patterns.
fn names_regex(patterns: &[String]) -> Result<Pattern, IssueReason> {
    let alternatives: Vec<String> = patterns
        .iter()
        .map(|pattern| {
            pattern
                .split('*')
                .map(|part| {
                    part.split('?')
                        .map(regex::escape)
                        .collect::<Vec<_>>()
                        .join(".")
                })
                .collect::<Vec<_>>()
                .join(".*")
        })
        .collect();
    let source = format!("^(?:{})$", alternatives.join("|"));
    Pattern::new(&source).map_err(|_| IssueReason::InvalidPath {
        path: patterns.join(";"),
    })
}

fn delete(search: Search, path: PathTemplate, filter: Filter) -> Action {
    Action {
        kind: ActionKind::Delete,
        search: Some(search),
        path: Some(path),
        filter,
        project: None,
    }
}

fn files_only() -> Filter {
    Filter {
        kind: Some(EntryKind::File),
        ..Filter::default()
    }
}

/// `FileKey=folder|patterns[|RECURSE|REMOVESELF]` (see the matrix in `design.md`).
fn file_key(key: &KeyLine) -> Result<Vec<Action>, IssueReason> {
    let missing = || IssueReason::MissingPart {
        key: key.key.clone(),
    };
    let mut parts = key.value.split('|');
    let folder_raw = parts.next().unwrap_or_default().trim();
    let patterns = name_patterns(parts.next().ok_or_else(missing)?);
    if folder_raw.is_empty() || patterns.is_empty() {
        return Err(missing());
    }
    let (mut recurse, mut remove_self) = (false, false);
    for flag in parts.map(str::trim).filter(|f| !f.is_empty()) {
        if flag.eq_ignore_ascii_case("RECURSE") {
            recurse = true;
        } else if flag.eq_ignore_ascii_case("REMOVESELF") {
            remove_self = true;
        } else {
            return Err(IssueReason::UnknownFlag {
                flag: flag.to_owned(),
            });
        }
    }
    let folder = path(folder_raw)?;
    let all = patterns.iter().any(|p| p == "*");
    let join = |name: &str| -> Result<PathTemplate, IssueReason> {
        let raw = format!("{}\\{name}", folder.raw().trim_end_matches('\\'));
        PathTemplate::parse(&raw).map_err(|_| IssueReason::InvalidPath { path: raw })
    };

    let mut actions = Vec::new();
    if remove_self || recurse {
        let (search, filter) = if all {
            let search = if remove_self {
                Search::WalkAll
            } else {
                Search::WalkFiles
            };
            (search, Filter::default())
        } else {
            let filter = Filter {
                regex: Some(names_regex(&patterns)?),
                ..Filter::default()
            };
            (Search::WalkFiles, filter)
        };
        actions.push(delete(search, folder.clone(), filter));
        if remove_self {
            let search = if has_wildcard(folder.raw()) {
                Search::Glob
            } else {
                Search::File
            };
            let filter = Filter {
                kind: Some(EntryKind::Dir),
                ..Filter::default()
            };
            actions.push(delete(search, folder, filter));
        }
    } else if all {
        actions.push(delete(Search::Glob, join("*")?, files_only()));
    } else {
        for pattern in &patterns {
            let search = if has_wildcard(folder.raw()) || has_wildcard(pattern) {
                Search::Glob
            } else {
                Search::File
            };
            actions.push(delete(search, join(pattern)?, files_only()));
        }
    }
    Ok(actions)
}

/// Checks the hive and returns the key with trailing separators trimmed.
fn registry_key(raw: &str) -> Result<String, IssueReason> {
    let invalid = || IssueReason::InvalidRegistryKey {
        key: raw.to_owned(),
    };
    let key = raw.trim().trim_end_matches('\\');
    let hive = key.split('\\').next().unwrap_or_default();
    if key.contains("$$") || !HIVES.iter().any(|h| h.eq_ignore_ascii_case(hive)) {
        return Err(invalid());
    }
    Ok(key.to_owned())
}

/// `RegKey=key[|value]`.
fn reg_key(value: &str) -> Result<(String, Option<String>), IssueReason> {
    let (key, name) = match value.split_once('|') {
        Some((key, name)) => (key, Some(name.trim()).filter(|n| !n.is_empty())),
        None => (value, None),
    };
    Ok((registry_key(key)?, name.map(str::to_owned)))
}

enum Excluded {
    Files(Exclusion),
    Registry(String, Option<String>),
}

/// `ExcludeKey=FILE|path[|patterns]`, `PATH|folder[|patterns]` or `REG|key[|value]`.
fn exclude_key(key: &KeyLine) -> Result<Excluded, IssueReason> {
    let missing = || IssueReason::MissingPart {
        key: key.key.clone(),
    };
    let (kind, rest) = key.value.split_once('|').ok_or_else(missing)?;
    let kind = kind.trim();
    if kind.eq_ignore_ascii_case("REG") {
        let (key_path, name) = reg_key(rest)?;
        return Ok(Excluded::Registry(key_path, name));
    }
    if !kind.eq_ignore_ascii_case("FILE") && !kind.eq_ignore_ascii_case("PATH") {
        return Err(IssueReason::UnknownExcludeType {
            kind: kind.to_owned(),
        });
    }
    let (raw_path, raw_names) = rest.split_once('|').unwrap_or((rest, ""));
    if raw_path.trim().is_empty() {
        return Err(missing());
    }
    let excluded_path = path(raw_path.trim())?;
    let patterns = name_patterns(raw_names);
    let names = if patterns.is_empty() || patterns.iter().any(|p| p == "*") {
        Vec::new()
    } else {
        patterns
            .iter()
            .map(|p| names_regex(std::slice::from_ref(p)))
            .collect::<Result<_, _>>()?
    };
    Ok(Excluded::Files(Exclusion {
        path: excluded_path,
        names,
    }))
}

/// Whether a registry action on `key`/`name` is excluded by `excluded`/`value`.
fn reg_excluded(key: &str, name: Option<&str>, excluded: &str, value: Option<&str>) -> bool {
    let key = key.to_ascii_lowercase();
    let excluded = excluded.to_ascii_lowercase();
    match value {
        Some(value) => key == excluded && name.is_some_and(|n| n.eq_ignore_ascii_case(value)),
        None => key == excluded || key.starts_with(&format!("{excluded}\\")),
    }
}

/// `DetectOS=min|max` (either bound may be empty) or a single exact version.
fn detect_os(value: &str) -> Result<bool, IssueReason> {
    let invalid = || IssueReason::InvalidDetectOs {
        value: value.to_owned(),
    };
    let parse = |text: &str| -> Result<Option<(u32, u32)>, IssueReason> {
        let text = text.trim();
        if text.is_empty() {
            return Ok(None);
        }
        let (major, minor) = text.split_once('.').unwrap_or((text, "0"));
        let major = major.trim().parse().map_err(|_| invalid())?;
        let minor = minor.trim().parse().map_err(|_| invalid())?;
        Ok(Some((major, minor)))
    };
    match value.split_once('|') {
        Some((min, max)) => {
            let (min, max) = (parse(min)?, parse(max)?);
            Ok(
                min.is_none_or(|v| WINDOWS_VERSION >= v)
                    && max.is_none_or(|v| WINDOWS_VERSION <= v),
            )
        }
        None => Ok(parse(value)?.ok_or_else(invalid)? == WINDOWS_VERSION),
    }
}

#[cfg(test)]
mod tests {
    use super::{GroupKey, Translated, translate};
    use crate::IssueReason;
    use crate::ini::parse;
    use flushr_core::rules::{ActionKind, Detection, EntryKind, PathTemplate, Search};

    fn one(text: &str) -> Result<Option<Translated>, IssueReason> {
        let parsed = parse(text);
        assert_eq!(parsed.issues, []);
        translate(&parsed.entries[0]).map_err(|issue| issue.reason)
    }

    fn ok(text: &str) -> Translated {
        match one(text) {
            Ok(Some(translated)) => translated,
            other => panic!("expected a translated entry, got {other:?}"),
        }
    }

    fn err(text: &str) -> IssueReason {
        match one(text) {
            Err(reason) => reason,
            other => panic!("expected an issue, got {other:?}"),
        }
    }

    /// `search path [regex] [kind]` of every action.
    fn shape(t: &Translated) -> Vec<String> {
        t.option
            .actions
            .iter()
            .map(|a| {
                let mut out = format!(
                    "{:?} {}",
                    a.search.unwrap_or(Search::File),
                    a.path.as_ref().map(PathTemplate::raw).unwrap_or_default()
                );
                if let Some(regex) = &a.filter.regex {
                    out.push(' ');
                    out.push_str(regex.source());
                }
                match a.filter.kind {
                    Some(EntryKind::File) => out.push_str(" f"),
                    Some(EntryKind::Dir) => out.push_str(" d"),
                    None => {}
                }
                out
            })
            .collect()
    }

    #[test]
    fn file_key_matrix() {
        let cases: &[(&str, &[&str])] = &[
            (r"%Temp%\App|*.*", &[r"Glob %Temp%\App\* f"]),
            (
                r"%Temp%\App\|*.log;*.tmp",
                &[r"Glob %Temp%\App\*.log f", r"Glob %Temp%\App\*.tmp f"],
            ),
            (r"%Temp%\App|state.json", &[r"File %Temp%\App\state.json f"]),
            (
                r"%Temp%\App*|state.json",
                &[r"Glob %Temp%\App*\state.json f"],
            ),
            (r"%Temp%\App|*.*|RECURSE", &[r"WalkFiles %Temp%\App"]),
            (
                r"%Temp%\App|*.log|RECURSE",
                &[r"WalkFiles %Temp%\App ^(?:.*\.log)$"],
            ),
            (
                r"%Temp%\App|*.*|REMOVESELF",
                &[r"WalkAll %Temp%\App", r"File %Temp%\App d"],
            ),
            (
                r"%Temp%\App*|a?.log|REMOVESELF|RECURSE",
                &[
                    r"WalkFiles %Temp%\App* ^(?:a.\.log)$",
                    r"Glob %Temp%\App* d",
                ],
            ),
        ];
        for (value, expected) in cases {
            let t = ok(&format!("[App *]\nLangSecRef=3021\nFileKey1={value}\n"));
            assert_eq!(shape(&t), *expected, "{value}");
            assert!(
                t.option
                    .actions
                    .iter()
                    .all(|a| a.kind == ActionKind::Delete)
            );
        }
    }

    #[test]
    fn paths_use_the_shared_variables() {
        let cases = [
            (r"%ProgramFiles%\App", r"$$ProgramFiles$$\App\*"),
            (r"%commonprogramfiles%\App", r"$$CommonProgramFiles$$\App\*"),
            (r"%LocalLowAppData%\App", r"%LocalAppDataLow%\App\*"),
            (r"C:\", r"C:\*"),
            (r"%SystemDrive%\App", r"%SystemDrive%\App\*"),
        ];
        for (folder, expected) in cases {
            let t = ok(&format!(
                "[App *]\nLangSecRef=3021\nFileKey1={folder}|*.*\n"
            ));
            assert_eq!(shape(&t)[0], format!("Glob {expected} f"));
        }
    }

    #[test]
    fn registry_keys_become_registry_actions() {
        let t = ok(
            "[App *]\nLangSecRef=3021\nRegKey1=HKCU\\Software\\App|Last\nRegKey2=HKEY_CURRENT_USER\\Software\\App\\MRU\\\n",
        );
        let kinds: Vec<_> = t
            .option
            .actions
            .iter()
            .map(|a| (a.kind.clone(), a.path.as_ref().map(|p| p.raw().to_owned())))
            .collect();
        assert_eq!(
            kinds,
            [
                (
                    ActionKind::WinReg {
                        name: Some("Last".into())
                    },
                    Some(r"HKCU\Software\App".into())
                ),
                (
                    ActionKind::WinReg { name: None },
                    Some(r"HKEY_CURRENT_USER\Software\App\MRU".into())
                ),
            ]
        );
    }

    #[test]
    fn registry_exclusions_apply_at_load() {
        let t = ok(
            "[App *]\nLangSecRef=3021\nRegKey1=HKCU\\Software\\App\\Keep\\Sub\nRegKey2=HKCU\\Software\\App\\Other\nRegKey3=HKCU\\Software\\App|Value\nRegKey4=HKCU\\Software\\App|Other\nExcludeKey1=REG|hkcu\\software\\app\\keep\nExcludeKey2=REG|HKCU\\Software\\App|value\n",
        );
        let kept: Vec<_> = t.option.actions.iter().map(|a| a.kind.clone()).collect();
        assert_eq!(kept.len(), 2);
        assert_eq!(
            kept[1],
            ActionKind::WinReg {
                name: Some("Other".into())
            }
        );
        assert_eq!(
            err(
                "[App *]\nLangSecRef=3021\nRegKey1=HKCU\\Software\\App\nExcludeKey1=REG|HKCU\\Software\n"
            ),
            IssueReason::EmptyEntry
        );
    }

    #[test]
    fn file_exclusions_attach_to_file_actions() {
        let t = ok(
            "[App *]\nLangSecRef=3021\nFileKey1=%Temp%\\App|*.*|RECURSE\nFileKey2=%Temp%\\Other|*.log\nExcludeKey1=PATH|%Temp%\\App\\Keep\\|*.*\nExcludeKey2=FILE|%Temp%\\App\\|*.db;*.ini\n",
        );
        for action in &t.option.actions {
            let exclude = &action.filter.exclude;
            assert_eq!(exclude.len(), 2);
            assert_eq!(exclude[0].path.raw(), r"%Temp%\App\Keep");
            assert_eq!(exclude[0].names.len(), 0);
            let names: Vec<_> = exclude[1]
                .names
                .iter()
                .map(|n| n.source().to_owned())
                .collect();
            assert_eq!(names, [r"^(?:.*\.db)$", r"^(?:.*\.ini)$"]);
        }
    }

    #[test]
    fn detection_warning_and_group() {
        let t = ok(
            "[My App  *]\nSection=Games\nDetect=HKCU\\Software\\App\nDetectFile=%AppData%\\App*\nSpecialDetect=DET_CHROME\nDetectOS=6.1|\nWarning=Careful.\nDefault=False\nFileKey1=%AppData%\\App|*.log\n",
        );
        assert_eq!(t.group, GroupKey::Section("Games".into()));
        assert_eq!(t.option.label, "My App");
        assert_eq!(t.option.warning.as_deref(), Some("Careful."));
        assert_eq!(t.option.description, "");
        assert_eq!(t.option.detect.len(), 3);
        assert_eq!(
            t.option.detect[0],
            Detection::RegistryKey(r"HKCU\Software\App".into())
        );
        assert!(matches!(&t.option.detect[1], Detection::Path(p) if p.raw() == r"%AppData%\App*"));
        assert_eq!(
            t.option.detect[2],
            Detection::RegistryKey(r"HKCU\Software\Google\Chrome".into())
        );
        assert_eq!(
            ok("[A *]\nLangSecRef=3029\nSection=Games\nFileKey1=C:\\A|*.*\n").group,
            GroupKey::Section("Games".into())
        );
        assert_eq!(
            ok("[A *]\nLangSecRef=3029\nFileKey1=C:\\A|*.*\n").group,
            GroupKey::LangSecRef("3029".into())
        );
    }

    #[test]
    fn detect_os_outside_windows_10_skips_the_entry() {
        let entry = |os: &str| {
            one(&format!(
                "[A *]\nLangSecRef=3021\nDetectOS={os}\nFileKey1=C:\\A|*.*\n"
            ))
        };
        assert!(matches!(entry("|6.1"), Ok(None)));
        assert!(matches!(entry("6.2|6.3"), Ok(None)));
        assert!(matches!(entry("6.1|"), Ok(Some(_))));
        assert!(matches!(entry("10.0|10.0"), Ok(Some(_))));
        assert!(matches!(entry("10.0"), Ok(Some(_))));
        assert!(matches!(
            entry("x|"),
            Err(IssueReason::InvalidDetectOs { .. })
        ));
    }

    #[test]
    fn one_issue_per_reason() {
        let base = "[A *]\nLangSecRef=3021\n";
        let cases: Vec<(String, IssueReason)> = vec![
            (
                format!("{base}Wipe=1\nFileKey1=C:\\A|*.*\n"),
                IssueReason::UnknownKey { key: "Wipe".into() },
            ),
            (
                format!("{base}FileKey1=C:\\A|*.*|WIPE\n"),
                IssueReason::UnknownFlag {
                    flag: "WIPE".into(),
                },
            ),
            (
                format!("{base}FileKey1=%LocalAppData%\\Dropbox\\\n"),
                IssueReason::MissingPart {
                    key: "FileKey1".into(),
                },
            ),
            (
                format!("{base}FileKey1=C:\\A|;\n"),
                IssueReason::MissingPart {
                    key: "FileKey1".into(),
                },
            ),
            (
                format!("{base}FileKey1=App\\Cache|*.*\n"),
                IssueReason::InvalidPath {
                    path: "App\\Cache".into(),
                },
            ),
            (
                format!("{base}FileKey1=%Temp%\\..\\Windows|*.*\n"),
                IssueReason::InvalidPath {
                    path: "%Temp%\\..\\Windows".into(),
                },
            ),
            (
                format!("{base}FileKey1=$$profile$$\\x|*.*\n"),
                IssueReason::InvalidPath {
                    path: "$$profile$$\\x".into(),
                },
            ),
            (
                format!("{base}RegKey1=HKXX\\.\n"),
                IssueReason::InvalidRegistryKey {
                    key: "HKXX\\.".into(),
                },
            ),
            (
                format!("{base}FileKey1=C:\\A|*.*\nExcludeKey1=DIR|C:\\A\n"),
                IssueReason::UnknownExcludeType { kind: "DIR".into() },
            ),
            (
                format!("{base}FileKey1=C:\\A|*.*\nExcludeKey1=FILE\n"),
                IssueReason::MissingPart {
                    key: "ExcludeKey1".into(),
                },
            ),
            (
                format!("{base}SpecialDetect=DET_NOPE\nFileKey1=C:\\A|*.*\n"),
                IssueReason::UnknownSpecialDetect {
                    code: "DET_NOPE".into(),
                },
            ),
            (
                "[A *]\nFileKey1=C:\\A|*.*\n".to_owned(),
                IssueReason::MissingGroup,
            ),
            (
                format!("{base}Detect=HKCU\\Software\\A\n"),
                IssueReason::EmptyEntry,
            ),
        ];
        for (text, expected) in cases {
            assert_eq!(err(&text), expected, "{text}");
        }
    }
}
