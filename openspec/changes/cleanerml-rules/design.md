# Design

## Context

- `flushr-cleanerml` and the `rules` part of `flushr-core` are empty. `flushr-core` must stay I/O-free (see `docs/architecture.md`).
- The source of truth is the flushr fork, `https://github.com/jtorregrosa/flushr-old`, at commit `d6606acb0e389f1a2f036410a831c5989f8dfbcf` (2026-12-03): 108 files under `cleaners/`, 326 KB in total, schema in `doc/cleaner_markup_language.xsd`.
- The fork's parser (`bleachbit/CleanerML.py`) is the behavioral reference: OS filtering on every element, `<label>` and `<description>` required on options, `<warning>` optional, an unknown command fails the option, DTDs rejected (`reject_xml_dtd`), and `process`/`process.terminate` ignored for untrusted cleaners.
- Commands used by the Windows-applicable actions, by count: `delete` 1129, `sqlite.vacuum` 229, `winreg` 118, `json` 97, `cookie` 28, `chrome.history`/`chrome.favicons`/`chrome.autofill` 7 each, `office_registrymodifications` 7, `chrome.databases_db` 6, `chrome.keywords` 5, `mozilla.url.history` 5, `mozilla.favicons` 4, `ini` 3, `process` 1, `process.terminate` 1, `win.shell.change.notify` 1.
- Search kinds: `file` 841, `walk.all` 383, `glob` 173, `walk.files` 123, `deep` 12, `walk.top` 2. Variable values can use `search="glob"` (81) or `search="winreg"`.
- The only lookaround regexes are in `localizations.xml`, which is Unix-only and not loaded.

## Goals / Non-Goals

**Goals:**
- Give the scan and flush engines a typed rule model with no stringly-typed commands.
- Make a bad upstream update fail loudly in CI and gracefully at runtime.
- Keep rule loading fast enough to run on every start (target: under 30 ms in release on a mid-range laptop).

**Non-Goals:**
- Expanding variables, environment variables, globs or registry values. That needs the file system and registry, so it belongs to `scan-engine`.
- Executing any action. That belongs to `scan-engine` (measuring) and `flush-engine` (deleting).
- Translations. Labels load in English; the `translate` and `translators` attributes are ignored.
- `<localizations>` (Unix only) and winapp2.ini (`winapp2-rules`).
- Risk classification (`SIGNS OUT`, `IRREVERSIBLE`, …). BleachBit's free-text warnings are kept so a later `source-catalog` change can map them onto risk tags.

## Decisions

### D1. Vendor the XML, pinned, with a refresh script
Copy `cleaners/*.xml` into `crates/flushr-cleanerml/cleaners/` and record the commit in `crates/flushr-cleanerml/cleaners/UPSTREAM` (repo URL, commit, date). `scripts/sync-cleaners.ps1 -Ref <commit>` downloads that tree, replaces the folder, rewrites `UPSTREAM`, and the developer reviews the diff and the snapshot test (D8).
*Alternative:* git submodule. Rejected: it drags the whole Python fork into every clone and CI, and loses the reviewable diff of just the rules.

### D2. Embed with a generated table, not a crate
`build.rs` lists `cleaners/*.xml` in sorted order and writes `OUT_DIR/embedded.rs` containing `pub(crate) static FILES: &[(&str, &str)] = &[("google_chrome.xml", include_str!(...)), …];`, and emits `cargo:rerun-if-changed=cleaners`. Sorting makes the order stable (spec: stable across builds).
*Alternative:* `include_dir`. Rejected: one more dependency for 20 lines of build script.
Filtering to Windows stays at runtime so tests can exercise the OS filter on the real corpus. Files whose root has `os` not matching Windows are still embedded; that costs a few KB.

### D3. Event-based parsing with `quick-xml::Reader`, not serde
A hand-written reader over `quick-xml` events gives byte positions (turned into line numbers for reports), lets us reject `Event::DocType` before anything else, and isolates errors per option. `quick-xml` never expands custom entities, but rejecting the DOCTYPE outright matches the fork and the spec.
*Alternative:* `quick-xml` + serde derive. Rejected: one error fails the whole document, and positions are lost.
Unknown attributes are ignored (upstream may add some); unknown child elements of `<cleaner>`, `<option>` and `<var>` are a validation error for that unit. Boolean attributes accept `true`/`false` case-insensitively, as the XSD does.

### D4. Rule model in `flushr-core::rules`
```rust
pub struct RuleSet { pub cleaners: Vec<Cleaner> }            // sorted by id
pub struct Cleaner { pub id: CleanerId, pub label: String, pub description: Option<String>,
                     pub running: Vec<RunningDetector>, pub vars: Vec<Var>, pub options: Vec<CleanerOption> }
pub struct CleanerOption { pub id: OptionId, pub label: String, pub description: String,
                           pub warning: Option<String>, pub actions: Vec<Action> }
pub struct Action { pub kind: ActionKind, pub search: Option<Search>, pub path: Option<PathTemplate>, pub filter: Filter }
// search is None for `winreg` (and may be for unsupported commands); path is None only for `deep`
// searches, which run over user-chosen folders. For `winreg`, path holds the registry key.
pub enum Search { File, Glob, WalkAll, WalkFiles, WalkTop, Deep }
pub enum ActionKind { Delete, SqliteVacuum, WinReg { name: Option<String> }, Cookie,
                      ChromeAutofill, ChromeDatabasesDb, ChromeFavicons, ChromeHistory, ChromeKeywords,
                      MozillaFavicons, MozillaUrlHistory, Unsupported { command: String } }
pub struct Filter { pub regex: Option<Pattern>, pub nregex: Option<Pattern>, pub wholeregex: Option<Pattern>,
                    pub nwholeregex: Option<Pattern>, pub kind: Option<EntryKind> }
pub struct Var { pub name: String, pub values: Vec<VarValue> }
pub enum VarValue { Literal(PathTemplate), Glob(PathTemplate), WinReg { key: String, name: Option<String> } }
pub enum RunningDetector { Exe { name: String, same_user: bool }, Path(PathTemplate) }
```
`PathTemplate` keeps the raw string and a parsed list of segments (`Literal`, `Var(name)`, `Env(name)`). Parsing is pure, so it lives in core and lets the loader check that every `$$name$$` refers to a declared variable or a built-in one (`ProgramFiles`, `CommonProgramFiles`, `WindowsSystem`, as in the fork's `default_vars`). `Pattern` wraps a compiled `regex::Regex` together with its source. Ids are newtypes so a cleaner id can't be passed where an option id is expected. All types are `Debug + Clone`; serialization to the UI comes later through view models, not these types.
`Unsupported` covers `process`, `process.terminate`, `ini`, `json`, `office_registrymodifications` and `win.shell.change.notify`. Supporting them later means adding a variant, not changing the parser's shape.

### D5. Validate regexes with the `regex` crate
Patterns are compiled at load time. Python's `re` and Rust's `regex` agree on everything the Windows corpus uses; the only lookaround in the corpus is Unix-only. If a future rule needs lookaround, D8's test fails in CI and we decide then (`fancy-regex` for that pattern, or patching the rule).

### D6. Report, don't fail
`load(files) -> (RuleSet, LoadReport)`; `LoadReport { issues: Vec<RuleIssue> }`, `RuleIssue { file, line, cleaner: Option<CleanerId>, option: Option<OptionId>, reason: IssueReason }` where `IssueReason` is a `thiserror` enum. Duplicate cleaner ids keep the first by file name and report the second. Dropping for being non-Windows is silent, not an issue: a cleaner, option or action whose `os` excludes Windows; an option left with no actions because all of them were for other systems; and a cleaner left with no options for the same reason. An option with no `<action>` at all is reported (`EmptyOption`). The app logs issues with `tracing::warn!`; the CLI prints them.

### D7. `flushr rules`
A `rules` subcommand in `flushr-cli` (clap) prints `cleaner_id  Label` and indented `option_id  Label  [unsupported: cmd]` lines, then the report; exit code 1 if the report is not empty. `--json` prints the same structure for scripting. It does not touch the file system.

### D8. Tests
- Unit tests per element with inline XML fixtures (OS filter, negation, required elements, DOCTYPE, bad regex, unknown command, undefined variable).
- A corpus test loads the embedded set, asserts an empty report, and snapshots the `cleaner → [option ids]` map with `insta`. Updating the rules shows up as a snapshot diff in review.
- A timing check in the CLI (`flushr rules --timings`, debug aid) rather than a flaky timing assertion in tests.

## Risks / Trade-offs

- **Upstream schema drift** → the corpus test and snapshot catch it at sync time, not on users' machines.
- **Regex dialect mismatch** → caught by D5/D8 at sync time; a mismatch drops only that option at runtime.
- **Embedding Unix-only files** wastes a few KB → accepted for test realism; revisit if binary size matters.
- **Startup cost** → parsing 326 KB is cheap; if it ever shows up in profiles, move parsing to `build.rs` and embed a precomputed form.
- **GPL headers** → kept verbatim in the vendored files; the README and About credit BleachBit.

## Open Questions

- Should the `rules` command also run in the shipped app as a hidden diagnostics view? Deferred to the settings or diagnostics work.
