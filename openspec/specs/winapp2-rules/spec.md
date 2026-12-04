# winapp2-rules Specification

## Purpose
Load the community winapp2.ini file as untrusted data and turn its entries into sources on the
shared rule model, so they can be scanned and listed next to the shipped CleanerML rules without
repeating applications those rules already cover.

## Requirements

### Requirement: winapp2 text is parsed as untrusted data
flushr SHALL parse winapp2.ini from text. It SHALL accept UTF-8, with or without a byte-order mark, and CRLF or LF line endings. It SHALL ignore blank lines and lines starting with `;`, and SHALL read the `; Version:` header comment as the file version when present. Key names SHALL be case-insensitive and MAY carry a numeric suffix (`FileKey12`). A file larger than 16 MiB SHALL be rejected as a whole. flushr MUST NOT execute, open or follow anything named in the file while parsing.

#### Scenario: Version header
- **WHEN** a file starting with `; Version: 261121` is parsed
- **THEN** the reported version is `261121`

#### Scenario: Oversized file
- **WHEN** a 17 MiB file is loaded
- **THEN** nothing is loaded and the report holds one issue saying the file is too large

### Requirement: File keys become delete actions
Each `[Name *]` entry SHALL become one cleaner option labelled with the entry name without the trailing `*`. Each `FileKeyN=<folder>|<patterns>[|RECURSE|REMOVESELF]` SHALL become one delete action per `;`-separated pattern. Without a flag the patterns SHALL be matched directly in the folder, and `*.*` and `*` SHALL match files only. `RECURSE` SHALL find matching files below the folder. `REMOVESELF` SHALL find files and folders below the folder and the folder itself.

#### Scenario: Recursive file key
- **WHEN** an entry has `FileKey1=%LocalAppData%\App\Cache|*.tmp;*.log|RECURSE`
- **THEN** its option has two delete actions that find, below `%LocalAppData%\App\Cache`, files named `*.tmp` and `*.log` respectively

#### Scenario: Remove-self file key
- **WHEN** an entry has `FileKey1=%AppData%\App\Updates|*.*|REMOVESELF`
- **THEN** its option finds every file and folder below `%AppData%\App\Updates` and the folder itself

### Requirement: Paths use the shared variables
flushr SHALL write `%ProgramFiles%` and `%CommonProgramFiles%` in winapp2 paths as the built-in multi-value variables, so the native and 32-bit folders are both searched. It SHALL read `%LocalLowAppData%` as `%LocalAppDataLow%`. Other environment variables SHALL resolve as in CleanerML rules.

#### Scenario: Program Files
- **WHEN** an entry has `FileKey1=%ProgramFiles%\App|*.log`
- **THEN** the action path uses the `ProgramFiles` built-in variable

### Requirement: Registry keys become registry actions
`RegKeyN=<key>[|<value>]` SHALL become a registry action on the key or on the named value. `ExcludeKeyN=REG|<key>` SHALL drop the entry's registry actions on that key and below it.

#### Scenario: Registry value
- **WHEN** an entry has `RegKey1=HKCU\Software\App|LastFile`
- **THEN** its option has a registry action on key `HKCU\Software\App`, value `LastFile`

#### Scenario: Excluded registry key
- **WHEN** an entry has `RegKey1=HKCU\Software\App\Settings` and `ExcludeKey1=REG|HKCU\Software\App`
- **THEN** its option has no registry action

### Requirement: Other entry keys are honoured
`ExcludeKeyN=FILE|<path>[|<patterns>]` and `PATH|<folder>[|<patterns>]` SHALL become exclusions on every file action of the entry. `DetectN=<key>` and `DetectFileN=<path pattern>` SHALL become detection on the option. `SpecialDetect` codes SHALL become registry detection on the key BleachBit uses for that code. `DetectOS=<min>|<max>` SHALL keep the entry only when NT 10.0 lies within the range. `Warning` SHALL become the option warning. `Default` SHALL be ignored.

#### Scenario: Detection
- **WHEN** an entry has `Detect1=HKCU\Software\App`
- **THEN** its option is detected by that registry key

#### Scenario: Old operating system
- **WHEN** an entry has `DetectOS=|6.1`
- **THEN** the entry is not loaded and no issue is reported

### Requirement: Faulty entries are isolated
An entry that flushr cannot translate safely SHALL be dropped with one issue naming its line and the entry, and the other entries SHALL load normally. This SHALL cover unknown keys, `FileKey` flags, `ExcludeKey` types and `SpecialDetect` codes; a `FileKey` without a pattern; a path that is relative or contains `$$`; a missing group; and an entry without actions. A duplicate entry name SHALL be reported and the first entry kept.

#### Scenario: Unknown flag
- **WHEN** an entry has `FileKey1=%Temp%\App|*.tmp|WIPE`
- **THEN** the entry is dropped, the issue names its line and `WIPE`, and the next entry loads

#### Scenario: Relative path
- **WHEN** an entry has `FileKey1=App\Cache|*.*`
- **THEN** the entry is dropped with an issue

### Requirement: Entries are grouped into sources
Entries with the same `Section` value SHALL become one source labelled with that value, and so SHALL entries with the same application-specific `LangSecRef`, labelled with that application's name. Entries under the generic `LangSecRef` groups 3021–3025, or under an unknown number, SHALL each become their own source.

#### Scenario: Section groups a browser
- **WHEN** three entries carry `Section=Thorium Web Browser`
- **THEN** one source labelled `Thorium Web Browser` holds three options

#### Scenario: Application group
- **WHEN** entries carry `LangSecRef=3035`
- **THEN** they form one source labelled `Opera GX`

### Requirement: Community ids are stable and unique
Source ids SHALL be `winapp2_` followed by the label in lower-case ASCII letters and digits, with `_` between words, and a numeric suffix SHALL keep them unique. Option ids SHALL be built the same way from the entry name and SHALL be unique within their source.

#### Scenario: Generic group
- **WHEN** entries `4Sync *` and `7-Zip *` carry `LangSecRef=3024`
- **THEN** they become sources `winapp2_4sync` and `winapp2_7_zip`, each with one option

#### Scenario: Section id
- **WHEN** entries carry `Section=Thorium Web Browser`
- **THEN** their source id is `winapp2_thorium_web_browser`

### Requirement: Applications covered by CleanerML are not repeated
A community source SHALL be dropped when its normalized label (without a trailing ` Web Browser`, lower-case letters and digits only) equals the normalized label or id of a loaded CleanerML cleaner. The same SHALL apply to the fixed `LangSecRef` numbers of Internet Explorer, Microsoft Edge, Firefox, Opera, Safari, Google Chrome, Thunderbird, Vivaldi and Brave. Each dropped source SHALL be listed in the load result and is not an issue.

#### Scenario: Chrome stays CleanerML
- **WHEN** entries with `LangSecRef=3029` are loaded next to the shipped rules
- **THEN** no `winapp2_` source for Google Chrome exists and the drop is listed

#### Scenario: Discord stays CleanerML
- **WHEN** entry `Discord *` with `LangSecRef=3022` is loaded next to the shipped rules
- **THEN** it is dropped and listed

### Requirement: Community rules merge with shipped rules
The winapp2 result SHALL be a rule set that merges with the CleanerML rule set into one rule set sorted by id. Each source SHALL keep a category derived from its group: browsers for browser groups and `Section` values ending in `Browser`, `apps` for 3021, 3022 and 3024, `media` for 3023 and `Games`, `system` for 3025 and 3031, and `other` for anything else.

#### Scenario: One rule set
- **WHEN** a winapp2 file is merged with the shipped rules
- **THEN** the scanner receives one rule set containing `google_chrome` and the `winapp2_` sources

### Requirement: Command-line access
`flushr catalog --winapp2 <FILE>` and `flushr scan --winapp2 <FILE>` SHALL load the file alongside the shipped rules. Its issues SHALL be listed with the other issues, and the catalog command SHALL exit non-zero when there are any. An unreadable or non-UTF-8 file SHALL exit with status 2 and a message.

#### Scenario: Missing file
- **WHEN** `flushr scan --winapp2 missing.ini` runs
- **THEN** it exits with status 2 and names the file
