//! The rule model: what flushr knows how to clean.
//!
//! Rules come from BleachBit's CleanerML files (parsed by `flushr-cleanerml`) and from the
//! community winapp2.ini (parsed by `flushr-winapp2`). Both map onto these types. Everything here is pure data: paths stay as
//! unexpanded [`PathTemplate`]s and nothing touches the file system or the registry.

mod custom;
mod os;
mod template;

use std::fmt;

pub use custom::{CUSTOM, CUSTOM_OPTION, custom_cleaner};
pub use os::os_matches_windows;
pub use template::{PathTemplate, Segment, TemplateError};

/// Variables every cleaner may use without declaring them (`bleachbit/CleanerML.py`,
/// `default_vars`).
pub const BUILTIN_VARS: &[&str] = &["ProgramFiles", "CommonProgramFiles", "WindowsSystem"];

macro_rules! id_type {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(
            Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize,
            serde::Deserialize,
        )]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            /// Wraps an id as written in the rule.
            #[must_use]
            pub fn new(id: impl Into<String>) -> Self {
                Self(id.into())
            }

            /// The id as a string slice.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

id_type!(
    /// Identifies a cleaner (an app or system area), e.g. `google_chrome`.
    CleanerId
);
id_type!(
    /// Identifies an option within its cleaner, e.g. `cache`.
    OptionId
);

/// Every cleaner flushr loaded, sorted by id.
#[derive(Debug, Clone, Default)]
pub struct RuleSet {
    /// Cleaners sorted by [`CleanerId`].
    pub cleaners: Vec<Cleaner>,
}

impl RuleSet {
    /// Finds a cleaner by id.
    #[must_use]
    pub fn cleaner(&self, id: &str) -> Option<&Cleaner> {
        self.cleaners
            .binary_search_by(|c| c.id.as_str().cmp(id))
            .ok()
            .and_then(|i| self.cleaners.get(i))
    }

    /// Adds the cleaners of `other`, keeping the set sorted by id. A cleaner whose id is
    /// already present is not added; the ids of those cleaners are returned.
    pub fn merge(&mut self, other: RuleSet) -> Vec<CleanerId> {
        let mut dropped = Vec::new();
        for cleaner in other.cleaners {
            match self.cleaners.binary_search_by(|c| c.id.cmp(&cleaner.id)) {
                Ok(_) => dropped.push(cleaner.id),
                Err(at) => self.cleaners.insert(at, cleaner),
            }
        }
        dropped
    }
}

/// An application or system area with options the user can switch on.
#[derive(Debug, Clone)]
pub struct Cleaner {
    /// Stable id.
    pub id: CleanerId,
    /// Display name, e.g. `Google Chrome`.
    pub label: String,
    /// One-line description, when the rule has one.
    pub description: Option<String>,
    /// How to tell the application is running (flushr skips it while it is).
    pub running: Vec<RunningDetector>,
    /// Variables usable as `$$name$$` in this cleaner's paths.
    pub vars: Vec<Var>,
    /// Options in rule order.
    pub options: Vec<CleanerOption>,
}

impl Cleaner {
    /// Finds an option by id.
    #[must_use]
    pub fn option(&self, id: &str) -> Option<&CleanerOption> {
        self.options.iter().find(|o| o.id.as_str() == id)
    }
}

/// One thing the user can clean within a cleaner, e.g. Chrome's cache.
#[derive(Debug, Clone)]
pub struct CleanerOption {
    /// Stable id within the cleaner.
    pub id: OptionId,
    /// Display name.
    pub label: String,
    /// What the option removes.
    pub description: String,
    /// Upstream free-text warning, mapped to a risk tag by the source catalog.
    pub warning: Option<String>,
    /// Probes telling whether the application is installed. When there are any, the option
    /// only finds something if at least one of them matches. CleanerML options have none.
    pub detect: Vec<Detection>,
    /// Actions in rule order.
    pub actions: Vec<Action>,
}

/// A probe telling whether an application is installed (winapp2 `Detect`, `DetectFile`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Detection {
    /// The registry key exists, e.g. `HKCU\Software\App`.
    RegistryKey(String),
    /// Something exists at the path, which may contain wildcards.
    Path(PathTemplate),
}

/// Entries an action must leave alone (winapp2 `ExcludeKey=FILE|…` and `PATH|…`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exclusion {
    /// A file or folder; everything at or below it is excluded. May contain wildcards.
    pub path: PathTemplate,
    /// When not empty, only files below `path` whose name matches one of these are excluded.
    pub names: Vec<Pattern>,
}

impl CleanerOption {
    /// Commands of the actions flushr cannot run yet, without duplicates, in order.
    #[must_use]
    pub fn unsupported_commands(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for action in &self.actions {
            if let ActionKind::Unsupported { command } = &action.kind
                && !out.contains(&command.as_str())
            {
                out.push(command);
            }
        }
        out
    }
}

/// What to do and where.
#[derive(Debug, Clone)]
pub struct Action {
    /// The operation.
    pub kind: ActionKind,
    /// How to find the targets. `None` for actions that are not file searches (`winreg`).
    pub search: Option<Search>,
    /// Where to look (a registry key for `winreg`). `None` only for `deep` searches, which run
    /// over user-chosen folders.
    pub path: Option<PathTemplate>,
    /// Restrictions on the entries found.
    pub filter: Filter,
    /// What makes a folder a project, for `flushr.project` searches; `None` otherwise.
    pub project: Option<ProjectMatch>,
}

/// How a `flushr.project` action recognises a project and its artifact.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ProjectMatch {
    /// A name pattern (`package.json`, `*.csproj`) one entry of the project folder must match.
    /// `None` when the artifact is recognised by its name or by `inside` alone.
    pub marker: Option<String>,
    /// An entry the artifact folder must contain (`pyvenv.cfg`).
    pub inside: Option<String>,
}

/// How an action finds its targets (CleanerML `search` attribute).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Search {
    /// Exactly the path.
    File,
    /// A glob pattern.
    Glob,
    /// Every file and folder below the path, not the path itself.
    WalkAll,
    /// Every file below the path, recursively.
    WalkFiles,
    /// Every file and folder below the path, then the path itself.
    WalkTop,
    /// Deep scan over user folders (expert mode only).
    Deep,
    /// Project artifacts below the project roots (flushr-only `flushr.project`): the action's
    /// path is relative to a project folder, which [`Action::project`] identifies.
    Project,
    /// Folders a VS Code-style `.obsolete` file lists (flushr-only `flushr.obsolete`): the
    /// action's path is the folder holding `.obsolete` and the listed folders.
    Obsolete,
}

impl Search {
    /// Parses a CleanerML `search` value.
    #[must_use]
    pub fn from_attr(value: &str) -> Option<Self> {
        Some(match value {
            "file" => Self::File,
            "glob" => Self::Glob,
            "walk.all" => Self::WalkAll,
            "walk.files" => Self::WalkFiles,
            "walk.top" => Self::WalkTop,
            "deep" => Self::Deep,
            "flushr.project" => Self::Project,
            "flushr.obsolete" => Self::Obsolete,
            _ => return None,
        })
    }
}

/// The operation an action performs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActionKind {
    /// Delete the matched files or folders.
    Delete,
    /// Compact a SQLite database.
    SqliteVacuum,
    /// Delete a registry key, or one value of it when `name` is set.
    WinReg {
        /// Value name within the key.
        name: Option<String>,
    },
    /// Delete browser cookies, honouring the cookies-to-keep list.
    Cookie,
    /// Clear autofill entries from a Chromium database.
    ChromeAutofill,
    /// Clean a Chromium `Databases.db`.
    ChromeDatabasesDb,
    /// Clear Chromium favicons.
    ChromeFavicons,
    /// Clear Chromium history.
    ChromeHistory,
    /// Clear Chromium search-engine keywords.
    ChromeKeywords,
    /// Clear Firefox favicons.
    MozillaFavicons,
    /// Clear Firefox URL history.
    MozillaUrlHistory,
    /// Remove keys from a JSON file (`json`).
    Json {
        /// Slash-separated key path; `*` matches every key at its level.
        address: String,
    },
    /// Remove a section, or one parameter of it, from an INI file (`ini`).
    Ini {
        /// Section name, matched exactly.
        section: String,
        /// Parameter name, matched case-insensitively. `None` removes the whole section.
        parameter: Option<String>,
    },
    /// Remove the history entries from a LibreOffice/OpenOffice `registrymodifications.xcu`.
    OfficeRegistryModifications,
    /// An operation that has no path: a Windows facility (Recycle Bin, DNS cache, clipboard,
    /// shell refresh) or an object store reached through its API (Docker).
    Native(NativeCommand),
    /// A CleanerML command flushr does not run (yet). The option says so in the UI.
    Unsupported {
        /// The command as written, e.g. `process.terminate`.
        command: String,
    },
}

/// An operation implemented natively: a Windows facility, Docker objects pruned through the
/// Docker Engine API, or virtual disks compacted through the Virtual Disk API (ADR 0012). Commands take neither `search` nor `path`; all but
/// `win.shell.change.notify` are flushr-only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum NativeCommand {
    /// Empty the Recycle Bin of every drive (`flushr.recycle_bin`).
    RecycleBin,
    /// Flush the DNS resolver cache (`flushr.dns_cache`).
    DnsCache,
    /// Empty the clipboard (`flushr.clipboard`).
    Clipboard,
    /// Tell Explorer that associations changed so it refreshes (`win.shell.change.notify`).
    ShellChangeNotify,
    /// Docker build cache not in use (`flushr.docker.build_cache`).
    DockerBuildCache,
    /// Untagged Docker images no container uses (`flushr.docker.dangling_images`).
    DockerDanglingImages,
    /// Tagged Docker images no container uses (`flushr.docker.unused_images`).
    DockerUnusedImages,
    /// Anonymous Docker volumes no container uses (`flushr.docker.anonymous_volumes`).
    DockerAnonymousVolumes,
    /// Docker containers that are not running (`flushr.docker.stopped_containers`).
    DockerStoppedContainers,
    /// uv's cache entries nothing reaches, pruned by uv (`flushr.uv.cache_prune`).
    UvCachePrune,
    /// Compact Docker Desktop's data disk (`flushr.vhdx.docker`).
    DockerDisk,
    /// Compact the disks of the WSL 2 distributions (`flushr.vhdx.wsl`).
    WslDisks,
}

impl NativeCommand {
    /// Every native command.
    pub const ALL: [Self; 12] = [
        Self::RecycleBin,
        Self::DnsCache,
        Self::Clipboard,
        Self::ShellChangeNotify,
        Self::DockerBuildCache,
        Self::DockerDanglingImages,
        Self::DockerUnusedImages,
        Self::DockerAnonymousVolumes,
        Self::DockerStoppedContainers,
        Self::UvCachePrune,
        Self::DockerDisk,
        Self::WslDisks,
    ];

    /// The rule command, e.g. `flushr.recycle_bin`.
    #[must_use]
    pub fn command(self) -> &'static str {
        match self {
            Self::RecycleBin => "flushr.recycle_bin",
            Self::DnsCache => "flushr.dns_cache",
            Self::Clipboard => "flushr.clipboard",
            Self::ShellChangeNotify => "win.shell.change.notify",
            Self::DockerBuildCache => "flushr.docker.build_cache",
            Self::DockerDanglingImages => "flushr.docker.dangling_images",
            Self::DockerUnusedImages => "flushr.docker.unused_images",
            Self::DockerAnonymousVolumes => "flushr.docker.anonymous_volumes",
            Self::DockerStoppedContainers => "flushr.docker.stopped_containers",
            Self::UvCachePrune => "flushr.uv.cache_prune",
            Self::DockerDisk => "flushr.vhdx.docker",
            Self::WslDisks => "flushr.vhdx.wsl",
        }
    }

    /// Parses a rule command.
    #[must_use]
    pub fn from_command(command: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|native| native.command() == command)
    }
}

/// Commands CleanerML defines that flushr loads but does not execute.
pub const UNSUPPORTED_COMMANDS: &[&str] = &[
    "apt.autoclean",
    "apt.autoremove",
    "apt.clean",
    "dnf.autoremove",
    "dnf.clean_all",
    "journald.clean",
    "macos.orphaned_framework_versions",
    "pacman.cache",
    "process",
    "process.terminate",
    "shred",
    "snap.disabled",
    "truncate",
    "yum.clean_all",
];

/// The action attributes some commands take.
#[derive(Debug, Clone, Copy, Default)]
pub struct CommandAttrs<'a> {
    /// `name` (`winreg` value name).
    pub name: Option<&'a str>,
    /// `address` (`json` key path).
    pub address: Option<&'a str>,
    /// `section` (`ini`).
    pub section: Option<&'a str>,
    /// `parameter` (`ini`).
    pub parameter: Option<&'a str>,
}

/// Why a command could not be mapped to an action kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandError {
    /// CleanerML does not define the command.
    Unknown,
    /// The command needs this attribute.
    MissingAttribute(&'static str),
}

impl ActionKind {
    /// Maps a CleanerML `command` and its attributes to an action kind.
    ///
    /// # Errors
    /// [`CommandError::Unknown`] for a command CleanerML does not define, and
    /// [`CommandError::MissingAttribute`] when `json` lacks `address` or `ini` lacks `section`.
    pub fn from_command(command: &str, attrs: CommandAttrs<'_>) -> Result<Self, CommandError> {
        Ok(match command {
            "delete" => Self::Delete,
            "sqlite.vacuum" => Self::SqliteVacuum,
            "winreg" => Self::WinReg {
                name: attrs.name.map(str::to_owned),
            },
            "json" => Self::Json {
                address: attrs
                    .address
                    .filter(|a| !a.trim().is_empty())
                    .ok_or(CommandError::MissingAttribute("address"))?
                    .to_owned(),
            },
            "ini" => Self::Ini {
                section: attrs
                    .section
                    .filter(|s| !s.is_empty())
                    .ok_or(CommandError::MissingAttribute("section"))?
                    .to_owned(),
                parameter: attrs.parameter.filter(|p| !p.is_empty()).map(str::to_owned),
            },
            "office_registrymodifications" => Self::OfficeRegistryModifications,
            "cookie" => Self::Cookie,
            "chrome.autofill" => Self::ChromeAutofill,
            "chrome.databases_db" => Self::ChromeDatabasesDb,
            "chrome.favicons" => Self::ChromeFavicons,
            "chrome.history" => Self::ChromeHistory,
            "chrome.keywords" => Self::ChromeKeywords,
            "mozilla.favicons" => Self::MozillaFavicons,
            "mozilla.url.history" => Self::MozillaUrlHistory,
            c if UNSUPPORTED_COMMANDS.contains(&c) => Self::Unsupported {
                command: c.to_owned(),
            },
            c => Self::Native(NativeCommand::from_command(c).ok_or(CommandError::Unknown)?),
        })
    }

    /// The CleanerML command this kind was read from, e.g. `sqlite.vacuum`.
    #[must_use]
    pub fn command(&self) -> &str {
        match self {
            Self::Delete => "delete",
            Self::SqliteVacuum => "sqlite.vacuum",
            Self::WinReg { .. } => "winreg",
            Self::Cookie => "cookie",
            Self::ChromeAutofill => "chrome.autofill",
            Self::ChromeDatabasesDb => "chrome.databases_db",
            Self::ChromeFavicons => "chrome.favicons",
            Self::ChromeHistory => "chrome.history",
            Self::ChromeKeywords => "chrome.keywords",
            Self::MozillaFavicons => "mozilla.favicons",
            Self::MozillaUrlHistory => "mozilla.url.history",
            Self::Json { .. } => "json",
            Self::Ini { .. } => "ini",
            Self::OfficeRegistryModifications => "office_registrymodifications",
            Self::Native(native) => native.command(),
            Self::Unsupported { command } => command,
        }
    }

    /// Whether the action works on files found by a `search` (as opposed to the registry,
    /// native operations or unsupported commands, which may have no search).
    #[must_use]
    pub fn needs_search(&self) -> bool {
        !matches!(
            self,
            Self::WinReg { .. } | Self::Native(_) | Self::Unsupported { .. }
        )
    }
}

/// Restrictions on the entries an action matches.
#[derive(Debug, Clone, Default)]
pub struct Filter {
    /// Basename must match.
    pub regex: Option<Pattern>,
    /// Basename must not match.
    pub nregex: Option<Pattern>,
    /// Full path must match.
    pub wholeregex: Option<Pattern>,
    /// Full path must not match.
    pub nwholeregex: Option<Pattern>,
    /// Only files or only directories.
    pub kind: Option<EntryKind>,
    /// Entries to leave alone. CleanerML actions have none.
    pub exclude: Vec<Exclusion>,
}

/// File or directory (CleanerML `type` attribute).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    /// `type="f"`.
    File,
    /// `type="d"`.
    Dir,
}

/// A compiled regular expression together with its source.
///
/// Patterns match case-insensitively, as BleachBit does on Windows.
#[derive(Clone)]
pub struct Pattern {
    source: String,
    regex: regex::Regex,
}

impl Pattern {
    /// Compiles a pattern.
    ///
    /// # Errors
    ///
    /// Returns the `regex` error when the source is not a valid expression.
    pub fn new(source: &str) -> Result<Self, regex::Error> {
        let regex = regex::RegexBuilder::new(source)
            .case_insensitive(true)
            .build()?;
        Ok(Self {
            source: source.to_owned(),
            regex,
        })
    }

    /// The expression as written in the rule.
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Whether the text matches anywhere (Python `re.search` semantics).
    #[must_use]
    pub fn is_match(&self, text: &str) -> bool {
        self.regex.is_match(text)
    }
}

impl fmt::Debug for Pattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Pattern").field(&self.source).finish()
    }
}

impl PartialEq for Pattern {
    fn eq(&self, other: &Self) -> bool {
        self.source == other.source
    }
}

impl Eq for Pattern {}

/// A cleaner variable: one name, one or more candidate values. Paths using it are tried
/// once per value.
#[derive(Debug, Clone)]
pub struct Var {
    /// Name used as `$$name$$`.
    pub name: String,
    /// Candidate values in rule order.
    pub values: Vec<VarValue>,
}

/// One candidate value of a [`Var`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VarValue {
    /// A path.
    Literal(PathTemplate),
    /// A glob; every match is a value.
    Glob(PathTemplate),
    /// A registry value read at scan time.
    WinReg {
        /// Registry key, e.g. `HKCU\Software\Foo`.
        key: String,
        /// Value name; the default value when `None`.
        name: Option<String>,
    },
}

/// How to tell whether the application a cleaner belongs to is running.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunningDetector {
    /// A process with this executable name.
    Exe {
        /// Executable name, e.g. `chrome.exe`.
        name: String,
        /// Only processes of the current user count.
        same_user: bool,
    },
    /// A file whose existence means the application is running (a lock file).
    Path(PathTemplate),
}

#[cfg(test)]
mod tests {
    use super::{
        ActionKind, Cleaner, CleanerId, CommandAttrs, CommandError, NativeCommand, Pattern,
        RuleSet, Search,
    };

    fn cleaner(id: &str) -> Cleaner {
        Cleaner {
            id: CleanerId::new(id),
            label: id.to_owned(),
            description: None,
            running: Vec::new(),
            vars: Vec::new(),
            options: Vec::new(),
        }
    }

    #[test]
    fn merge_keeps_order_and_first_cleaner() {
        let mut rules = RuleSet {
            cleaners: vec![cleaner("a"), cleaner("c")],
        };
        let dropped = rules.merge(RuleSet {
            cleaners: vec![cleaner("b"), cleaner("c"), cleaner("d")],
        });
        let ids: Vec<&str> = rules.cleaners.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["a", "b", "c", "d"]);
        assert_eq!(dropped, [CleanerId::new("c")]);
    }

    #[test]
    fn search_values() {
        assert_eq!(Search::from_attr("walk.files"), Some(Search::WalkFiles));
        assert_eq!(Search::from_attr("walk"), None);
        assert_eq!(Search::from_attr("flushr.obsolete"), Some(Search::Obsolete));
    }

    #[test]
    fn winreg_keeps_value_name() {
        let attrs = CommandAttrs {
            name: Some("Foo"),
            ..CommandAttrs::default()
        };
        assert_eq!(
            ActionKind::from_command("winreg", attrs),
            Ok(ActionKind::WinReg {
                name: Some("Foo".into())
            })
        );
        assert_eq!(
            ActionKind::from_command("format_disk", CommandAttrs::default()),
            Err(CommandError::Unknown)
        );
    }

    #[test]
    fn app_data_commands_keep_their_parameters() {
        let json = CommandAttrs {
            address: Some("net/http_server_properties/servers"),
            ..CommandAttrs::default()
        };
        assert_eq!(
            ActionKind::from_command("json", json),
            Ok(ActionKind::Json {
                address: "net/http_server_properties/servers".into()
            })
        );
        let ini = CommandAttrs {
            section: Some("RecentsMRL"),
            ..CommandAttrs::default()
        };
        assert_eq!(
            ActionKind::from_command("ini", ini),
            Ok(ActionKind::Ini {
                section: "RecentsMRL".into(),
                parameter: None
            })
        );
        assert_eq!(
            ActionKind::from_command("json", CommandAttrs::default()),
            Err(CommandError::MissingAttribute("address"))
        );
        assert_eq!(
            ActionKind::from_command("ini", CommandAttrs::default()),
            Err(CommandError::MissingAttribute("section"))
        );
        assert_eq!(
            ActionKind::from_command("win.shell.change.notify", CommandAttrs::default()),
            Ok(ActionKind::Native(NativeCommand::ShellChangeNotify))
        );
        assert_eq!(
            ActionKind::from_command("process.terminate", CommandAttrs::default()),
            Ok(ActionKind::Unsupported {
                command: "process.terminate".into()
            })
        );
    }

    #[test]
    fn patterns_ignore_case() {
        let p = Pattern::new(r"^cache\.db$").unwrap();
        assert!(p.is_match("Cache.DB"));
        assert!(Pattern::new("(").is_err());
    }
}
