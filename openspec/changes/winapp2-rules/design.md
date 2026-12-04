# Design: winapp2-rules

## Context

winapp2.ini (MoscaDotTo/Winapp2) is an INI file of about 4,000 entries. The file of 2026-11-21
(`; Version: 261121`, 1.8 MB) contains these keys: `FileKey` (14,121), `RegKey` (3,677),
`DetectFile` (3,322), `LangSecRef` (2,523), `Section` (1,545), `Detect` (1,444), `ExcludeKey`
(86) and `Warning` (5). `SpecialDetect`, `DetectOS` and `Default` are documented but unused
today. Each entry has exactly one of `LangSecRef` and `Section`, and every `FileKey` path
starts with an environment variable. BleachBit's `Winapp.py` (in our fork) is the reference
translation into CleanerML actions. We follow its semantics unless this document says otherwise.

ADR 0004 treats the file as untrusted downloaded data. Downloading and the settings switch are
out of scope here.

## Goals / Non-Goals

**Goals:** a strict parser, a faithful mapping onto `flushr-core` rules, one rule set for the
scanner, catalog integration and CLI inspection.

**Non-Goals:** downloading, caching or updating the file; UI; merging winapp2 options into
CleanerML sources; `DetectOS` beyond Windows 10/11; parsing CCleaner's other INI files.

## Decisions

### D1 Parser shape

The parser is a hand-written line parser in `flushr-winapp2::ini`, with no INI crate. winapp2
needs case-insensitive keys, repeated sections reported rather than merged, line numbers and a
size cap. The parser produces `Entry { name, line, keys: Vec<(Key, String, line)> }`. A key name
is split into a lower-cased stem and an optional numeric suffix. Lines before the first section
are comments or blank; any other line there is an issue. A line without `=` inside a section is
an issue for that entry. The size cap is 16 MiB, checked on the byte length before parsing.

### D2 Translation (`flushr-winapp2::translate`)

Paths are rewritten before parsing them as `PathTemplate`: a leading `%ProgramFiles%` becomes
`$$ProgramFiles$$`, `%CommonProgramFiles%` becomes `$$CommonProgramFiles$$`, and
`%LocalLowAppData%` becomes `%LocalAppDataLow%` (case-insensitively). Raw `$$` is rejected
first, so a file cannot reach cleaner variables. A path must start with `%Name%` or a drive
(`C:\`). The scanner already rejects anything that is not absolute after expansion.

`FileKey` (from `__make_file_provider`): split on `|`. The folder is part 1 with any trailing
`\` trimmed; a bare drive keeps `X:\`. The patterns are part 2, split on `;`; empty parts are
dropped and an empty list is an error. The remaining parts are flags (`RECURSE`, `REMOVESELF`,
case-insensitive); anything else is an error.

| Flags | Pattern `*.*` or `*` | Other pattern `p` |
|---|---|---|
| none | `glob folder\*`, `type=f` | `glob folder\p` (`file` when `p` has no wildcard) |
| RECURSE | `walk.files folder` | `walk.files folder`, `regex=^glob(p)$` |
| REMOVESELF | `walk.all folder` | `walk.files folder`, `regex=^glob(p)$` |

REMOVESELF also adds `delete folder` with `type=d`, searched as `glob` when the folder has a
wildcard and as `file` otherwise. Name patterns become regexes by escaping everything except
`*` (`.*`) and `?` (`.`). `*.*` matches names without a dot too, as on Windows. Unlike
BleachBit, we need no separate dot-file action, because our glob already includes dot files.

Removing a folder (REMOVESELF, `walk.all`) relies on the flush-engine rule that a folder is
deleted only once it is empty. A folder that still holds excluded or unreadable files stays.
This is recorded as an input for `flush-engine`.

`RegKey`: `key[|value]` becomes `ActionKind::WinReg { name }` with `path` = key. The key must start
with a known hive (`HKCU`, `HKLM`, `HKCR`, `HKU`, `HKCC` or their long names), so `HKXX\…` is an
entry error. `ExcludeKey=REG|k` drops registry actions whose key
equals `k` or lies below it (case-insensitive, `\` boundaries). This happens at load time,
because registry exclusions are static strings.

`ExcludeKey=FILE|PATH`: `TYPE|path[|patterns]`. `path` is rewritten as above, with the trailing
`\` trimmed. Patterns follow FileKey; `*.*` alone means the whole folder, as in BleachBit. The
exclusion is attached to every file action of the entry.

`Detect`: a registry key → `Detection::RegistryKey`. `DetectFile`: path → `Detection::Path`.
`SpecialDetect`: the fixed BleachBit map to registry keys. `DetectOS=min|max`: compare
`(major, minor)` with `(10, 0)`; an empty bound is open. An unparsable value is an entry error.

Options get an empty `description`; the UI shows the source label. Entries without actions after
REG exclusions are entry errors (`EmptyEntry`).

### D3 Grouping, ids and dedupe

The group key is the `Section` value, or else the `LangSecRef` number. A fixed table maps the
known numbers:

| Number | Grouped as | Category | CleanerML equivalent |
|---|---|---|---|
| 3001 | Internet Explorer | browsers | `internet_explorer` |
| 3005, 3006 | Microsoft Edge | browsers | `microsoft_edge` |
| 3021 | per entry | apps | |
| 3022 | per entry | apps | |
| 3023 | per entry | media | |
| 3024 | per entry | apps | |
| 3025 | per entry | system | |
| 3026 | Firefox | browsers | `firefox` |
| 3027 | Opera | browsers | `opera` |
| 3028 | Safari | browsers | `safari_windows` |
| 3029 | Google Chrome | browsers | `google_chrome` |
| 3030 | Thunderbird | apps | `thunderbird` |
| 3031 | Windows Store | system | |
| 3032 | CCleaner Browser | browsers | |
| 3033 | Vivaldi | browsers | `vivaldi` |
| 3034 | Brave | browsers | `brave` |
| 3035 | Opera GX | browsers | |
| 3036 | Spotify | media | |
| 3037 | Avast Secure Browser | browsers | |
| 3038 | AVG Secure Browser | browsers | |
| 3039 | Arc | browsers | |
| 3043 | Norton Secure Browser | browsers | |
| 3044 | Avira Secure Browser | browsers | |

Unknown numbers are grouped per entry, with category `other`. Category for `Section` values:
`Games` → `media`; a value ending in `Browser` (case-insensitive) → `browsers`; anything else →
`apps`.

Ids use `slug(label)`: lower-cased ASCII; runs of anything other than `[a-z0-9]` become `_`;
leading and trailing `_` are trimmed. An empty slug becomes `entry`. Collisions get `_2`, `_3`, …
in file order.

Dedupe: `norm(s)` = lower-cased ASCII alphanumerics of `s` with a trailing ` web browser`
removed. A group is dropped when its number has a CleanerML equivalent that is loaded. A group
is also dropped when `norm(label)` equals `norm(cleaner.label)` or `norm(cleaner.id)` for any
loaded CleanerML cleaner. Dropped groups are returned as `Skipped { label, cleaner }`.

### D4 Model additions in `flushr-core::rules`

```rust
pub enum Detection { RegistryKey(String), Path(PathTemplate) }
pub struct Exclusion { pub path: PathTemplate, pub names: Vec<Pattern> }
CleanerOption { …, pub detect: Vec<Detection> }   // CleanerML: empty
Filter { …, pub exclude: Vec<Exclusion> }         // CleanerML: empty
impl RuleSet { pub fn merge(&mut self, other: RuleSet) -> Vec<CleanerId> } // ids dropped as duplicates
```

`CleanerOption` and `Filter` gain fields. The CleanerML converter and the tests construct them
with `Default`/`Vec::new()`. `Pattern` is reused for name patterns, so exclusion names are
case-insensitive.

### D5 Public API of `flushr-winapp2`

```rust
pub const MAX_FILE_BYTES: usize = 16 * 1024 * 1024;
pub fn load(text: &str, shipped: &RuleSet) -> Community;
pub struct Community {
    pub version: Option<String>,
    pub rules: RuleSet,                         // only winapp2_ cleaners
    pub categories: BTreeMap<CleanerId, Category>,
    pub skipped: Vec<Skipped>,
    pub issues: Vec<Issue>,                     // { line, entry: Option<String>, reason: IssueReason }
}
```

`load` strips a BOM. Callers read the file as bytes and decode it with `str::from_utf8`. The CLI
reports a decoding failure as exit 2. Building cleaners: one `Cleaner` per group, with
`description = Some("Community cleaner from winapp2.ini")`, no running detectors, no vars, and
options in file order.

### D6 Scanner

Detection: before the actions, `scan_option` evaluates `detect`. Registry entries use
`Registry::key_exists` (unsupported hive → not detected, no issue). Path entries expand with
`expand` (errors → not detected, no issue) and are tested with the existing glob search, which
counts existing files, folders or links. If no detection entry matches, the option ends as
`Complete` with no items. Results are not cached across options: winapp2 repeats `Detect` keys,
but probes are cheap compared with walks.

Exclusions: when an action is scanned, each exclusion expands to `glob::Pattern`s (escaped
substituted text, the same options as the glob search). `filter::keep` gets the compiled list.
An item is removed when the item path or any of its ancestors matches the pattern. With name
patterns, the item must also be a file whose name matches one of them. The ancestor test uses
string prefixes of the normalized path at `\` boundaries.

### D7 Catalog

`Source` gains `community: bool`. `Catalog::add_community(&mut self, rules: &RuleSet,
categories: &BTreeMap<CleanerId, Category>)` appends sources and re-sorts them. A missing
category maps to `other` without an issue. Each option gets `risk = warning.map(|_| Risk {
Irreversible, Caution })`, `admin = false`, `expert = false`, `supported` as usual and
`default_on = false`. `visible` treats community sources like any other source.

### D8 CLI

`catalog` and `scan` get `--winapp2 <FILE>`. They read the file (an error → exit 2 with `cannot
read <file>: …`), decode it (→ exit 2) and `load` it against the shipped rules. `catalog` adds
the community sources, marks them `[community]` in text mode and prints the issues as
`winapp2.ini:<line> [<entry>]: <reason>`. It prints a skipped count in text mode and lists the
skipped sources in JSON. `scan` merges the rule set into the shipped one, so `--cleaner` accepts
community ids. Its text output lists the winapp2 issues first under the shared issue heading;
its JSON keeps them apart in a `ruleIssues` array of strings, because they have a line and entry
rather than a cleaner, option and path.

### D9 Tests

The tests use fixtures written for flushr, never upstream text. The parser tests cover the
header, BOM, CRLF, comments, numbered keys, duplicates and the size cap. Translation is
table-driven over the FileKey matrix, RegKey, ExcludeKey, detection and the path rewrites, with
one test for each error reason. Grouping and dedupe tests use a small shipped `RuleSet` built
with `flushr-cleanerml`. Scanner integration tests cover detection and exclusions with temp
folders and `MemoryRegistry`. The catalog tests cover community sources. An ignored test reads
the file named by `FLUSHR_WINAPP2` and prints the counts and every issue; it does not assert
zero issues, because the upstream file has a few genuine faults (version 261121: a `FileKey`
without a pattern part and two paths starting `%Package\`, which is not a variable). It is run
locally against the current upstream file and the numbers go in the PR.

## Risks / Trade-offs

- **Dedupe by name is heuristic.** A community app called like a CleanerML cleaner is hidden even
  if it differs. This is accepted: CleanerML is the curated source, and the skipped list makes
  it visible.
- **Strict validation may drop entries BleachBit would load.** This is accepted for untrusted
  data. The ignored full-file test tells us how many entries are dropped.
- **Broad community patterns** (for example a `RECURSE` under `%WinDir%`) are dangerous. They
  are off by default and need explicit selection, and the flush-engine's protected-path denylist
  still applies.
- **Detection on every option costs extra registry and glob probes.** These are small next to
  walks. Measure in the PR.
