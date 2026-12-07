# cleaner-rules Specification

## Purpose

Turns the CleanerML rule base embedded in flushr into a validated, Windows-only set of cleaners, options and actions that the scan and flush engines can trust.

## Requirements

### Requirement: Rules are embedded in the binary

flushr SHALL load its CleanerML rules only from data compiled into the executable. It MUST NOT read rule files from the installation directory, the user profile or the working directory.

#### Scenario: Extra file next to the executable

- **GIVEN** a file `evil.xml` with a valid cleaner sits next to `flushr.exe`
- **WHEN** flushr loads its rules
- **THEN** the cleaner in `evil.xml` is not part of the rule set

### Requirement: Only Windows rules are kept

flushr SHALL keep a cleaner, option, action, variable value or running detector only when its `os` attribute is absent or matches Windows. A leading `!` negates the match; a comma list matches any entry.

#### Scenario: Linux-only action

- **WHEN** an option has one action with `os="linux"` and one with no `os`
- **THEN** the loaded option contains only the action with no `os`

#### Scenario: Negated os

- **WHEN** a cleaner has `os="!windows"`
- **THEN** the cleaner is not loaded

#### Scenario: Option left without actions

- **WHEN** every action of an option is filtered out by `os`
- **THEN** the option is not loaded

### Requirement: Rule model keeps CleanerML meaning

Each loaded cleaner SHALL expose its id, label, optional description, running detectors, variables and options. Each option SHALL expose its id, label, description, optional warning and ordered actions. Path templates (`$$var$$`, `%EnvVar%`) MUST be kept unexpanded.

#### Scenario: Chrome cache option

- **WHEN** the rules are loaded
- **THEN** cleaner `google_chrome` has label `Google Chrome`, a running detector for `chrome.exe` with same-user set, and option `cache` whose first action deletes `$$base$$/Safe Browsing Channel IDs-journal` with search `file`

#### Scenario: Warning preserved

- **WHEN** an option in the XML has a `<warning>`
- **THEN** the loaded option carries that warning text

### Requirement: Malformed rules are isolated

A rule that fails validation SHALL be dropped at the smallest enclosing unit (action's option, or the cleaner when the cleaner element itself is invalid) and reported with the file name, the cleaner and option ids when known, and the reason. Loading MUST continue with the remaining rules.

#### Scenario: Option without description

- **WHEN** one option lacks `<description>`
- **THEN** that option is dropped, the other options of the cleaner load, and a report entry names the file, cleaner, option and missing element

#### Scenario: Invalid regex

- **WHEN** an action's `regex` attribute is not a valid regular expression
- **THEN** the option containing it is dropped and reported

#### Scenario: Undefined variable

- **WHEN** an action path uses `$$cache$$` and the cleaner declares no variable `cache`
- **THEN** the option containing it is dropped and reported

#### Scenario: Unparsable file

- **WHEN** a file is not well-formed XML
- **THEN** no cleaner from that file loads and every other file still loads

### Requirement: Document type declarations are rejected

flushr SHALL reject any rule file that contains a document type declaration or entity definition, before reading any rule from it.

#### Scenario: Entity expansion attempt

- **WHEN** a rule file declares `<!DOCTYPE cleaner [<!ENTITY x "...">]>`
- **THEN** the file is rejected and reported, and no entity is expanded

### Requirement: Unsupported commands are explicit

Every action command SHALL map to a known action kind. A command flushr does not execute SHALL load as an unsupported action that names the command. A command not defined by CleanerML MUST drop its option and be reported.

#### Scenario: Process termination

- **WHEN** an option contains a `process.terminate` action
- **THEN** the loaded option contains an unsupported action naming `process.terminate`

#### Scenario: Unknown command

- **WHEN** an action has `command="format_disk"`
- **THEN** its option is dropped and reported as an unknown command

### Requirement: Shipped rules load cleanly

The rule set compiled into a release SHALL load with zero rejected rules, and the loaded rule set SHALL be stable across builds from the same sources. The shipped rule set SHALL consist of the vendored BleachBit CleanerML corpus, except the files flushr retires, plus the CleanerML files authored by flushr, which MUST be kept in a separate folder that the corpus sync script never modifies. A retired file SHALL stay vendored unchanged and SHALL NOT be embedded.

#### Scenario: Release build

- **WHEN** the embedded rules are loaded in a test build
- **THEN** the rejection report is empty and the cleaner and option ids match the recorded snapshot

#### Scenario: flushr-authored System cleaner

- **WHEN** the embedded rules are loaded
- **THEN** cleaner `system` with label `System` is present with options `tmp`, `windows_tmp`, `logs`, `memory_dump`, `prefetch`, `muicache`, `recycle_bin`, `dns_cache`, `clipboard` and `updates`

#### Scenario: Corpus sync keeps authored rules

- **WHEN** the vendored corpus is re-synced with `scripts/sync-cleaners.ps1`
- **THEN** the flushr-authored rule files are unchanged

#### Scenario: Deep scan retired

- **WHEN** the embedded rules are loaded
- **THEN** `deepscan.xml` is still in the vendored folder, no cleaner `deepscan` is loaded, and cleaner `leftovers` with label `Leftover files` is present with options `thumbs_db`, `ds_store` and `office_tmp`

### Requirement: Rules can be inspected from the command line

The `flushr rules` command SHALL list every loaded cleaner with its options, mark options containing unsupported actions, and print the rejection report. It SHALL exit with a non-zero status when any rule was rejected.

#### Scenario: Listing rules

- **WHEN** the user runs `flushr rules`
- **THEN** the output lists `google_chrome` with its option ids and the process exits with status 0

### Requirement: Developer tool cleaners ship

The shipped rule set SHALL include flushr-authored cleaners for developer tool caches: `npm`, `yarn`, `cargo`, `nuget`, `pip`, `poetry`, `gradle`, `maven`, `go`, `playwright`, `puppeteer`, `jetbrains`, `visual_studio`, `composer`, `dart`, `deno`, `vcpkg`, `coursier`, `pnpm` (`%LocalAppData%\pnpm\store`), `bun` (`%UserProfile%\.bun\install\cache`) and `conda` (the `pkgs` folder of per-user Miniforge, Miniconda and Anaconda installs, `%UserProfile%\.conda\pkgs` and `%LocalAppData%\conda\conda\pkgs`). Their actions SHALL only empty fixed cache folders below `%LocalAppData%` or `%UserProfile%`. They MUST NOT touch installed tools (`.cargo\bin`, pub `bin` and `global_packages`, Coursier `arc`), settings or credentials (`%AppData%\JetBrains`, `%AppData%\Composer`), Poetry `virtualenvs`, conda environments and base installs, or a project's own folders.

#### Scenario: Cargo keeps installed tools

- **GIVEN** `%UserProfile%\.cargo` holds `registry\cache\x.crate` and `bin\tool.exe`
- **WHEN** the `cargo` cleaner is scanned
- **THEN** `x.crate` is yielded and `tool.exe` is not

#### Scenario: Poetry keeps environments

- **GIVEN** `%LocalAppData%\pypoetry\Cache` holds `cache\a`, `artifacts\b` and `virtualenvs\env\c`
- **WHEN** the `poetry` cleaner is scanned
- **THEN** `a` and `b` are yielded and nothing under `virtualenvs` is

#### Scenario: IDE running

- **GIVEN** `idea64.exe` runs for the signed-in user
- **WHEN** a flush includes the `jetbrains` cleaner
- **THEN** the source is skipped with the running-application notice

#### Scenario: pnpm running

- **GIVEN** `pnpm.exe` runs for the signed-in user
- **WHEN** a flush includes the `pnpm` cleaner
- **THEN** the source is skipped with the running-application notice

#### Scenario: conda keeps environments

- **GIVEN** `%UserProfile%\miniforge3` holds `pkgs\python-3.13.conda`, `pkgs\python-3.13\python.exe`, `envs\work\python.exe` and `python.exe`
- **WHEN** the `conda` cleaner is scanned
- **THEN** both files under `pkgs` are yielded and nothing outside `pkgs` is

### Requirement: Project actions name artifacts relative to a project

An action with `search="flushr.project"` SHALL name an artifact folder by a plain relative `path` (one or more names separated by `\`), with an optional `marker` (a file or folder name glob that must sit next to the artifact) and an optional `inside` (a plain name that must sit inside it). The loader MUST reject, as a malformed action, a `path` that is empty, absolute, holds a variable, a wildcard, a drive or a `.` or `..` step; a `marker` or `inside` that holds a separator, a drive or a variable; and an `inside` with wildcards.

#### Scenario: Valid project action

- **WHEN** a rule has `<action command="delete" search="flushr.project" path="node_modules" marker="package.json"/>`
- **THEN** it loads with search `Project`, marker `package.json` and no `inside`

#### Scenario: Escaping the project is rejected

- **WHEN** a project action has `path="..\x"` or `path="%Temp%\x"`
- **THEN** the option is dropped with an invalid-attribute issue naming `path`

### Requirement: The projects cleaner ships

The shipped rule set SHALL include a flushr-authored `projects` cleaner whose actions all use `flushr.project`: `node_modules` (next to `package.json`), `js_build_cache` (`.next\cache`, `.nuxt`, `.svelte-kit`, `.parcel-cache`, `.turbo` next to `package.json`, `.angular\cache` next to `angular.json`), `rust_target` (`target` next to `Cargo.toml`), `rust_incremental` (`target\debug\incremental` and `target\release\incremental` next to `Cargo.toml`), `maven_target` (`target` next to `pom.xml`), `gradle_build` (`build` and `.gradle` next to `build.gradle*` or `settings.gradle*`, and `.cxx` next to `build.gradle*`), `dotnet_build` (`bin` and `obj` next to `*.csproj`, `*.fsproj` or `*.vbproj`), `flutter_build` (`build` and `.dart_tool` next to `pubspec.yaml`), `python_venv` (`.venv` and `venv` holding `pyvenv.cfg`) and `python_cache` (`__pycache__`, `.pytest_cache`, `.mypy_cache`, `.ruff_cache`, `.tox`).

#### Scenario: Node dependencies need a package.json

- **WHEN** the shipped rules are loaded
- **THEN** `projects` › `node_modules` has one action with path `node_modules` and marker `package.json`

#### Scenario: Virtual environments need pyvenv.cfg

- **WHEN** the shipped rules are loaded
- **THEN** every action of `projects` › `python_venv` requires `pyvenv.cfg` inside

#### Scenario: Android native build cache

- **WHEN** the shipped rules are loaded
- **THEN** `projects` › `gradle_build` has an action with path `.cxx` and marker `build.gradle*`

### Requirement: The Docker engine cleaner ships

The shipped rule set SHALL include a flushr-authored `docker_engine` cleaner labelled `Docker engine` with options `stopped_containers`, `build_cache`, `dangling_images`, `unused_images` and `anonymous_volumes`, in that order, each using only its `flushr.docker.*` native command. `stopped_containers`, `build_cache`, `unused_images` and `anonymous_volumes` SHALL carry a warning.

#### Scenario: Shipped Docker cleaner

- **WHEN** the embedded rules are loaded
- **THEN** cleaner `docker_engine` is present with those five options, `stopped_containers` first, and no file action

### Requirement: The virtual disks cleaner ships

The shipped rule set SHALL include a flushr-authored `virtual_disks` cleaner labelled `Virtual disks` with options `docker_disk` (`flushr.vhdx.docker`) and `wsl_disks` (`flushr.vhdx.wsl`), each with a warning that compaction can take minutes. The cleaner SHALL have no running detectors: its native commands check each disk themselves, so a running distribution or Docker Desktop leaves only its own disks alone.

#### Scenario: WSL running

- **WHEN** the process `vmmemWSL` runs and a flush selects `virtual_disks/wsl_disks`
- **THEN** the source is not blocked, and only the disks held open are skipped

### Requirement: The Android emulator cleaner ships

The shipped rule set SHALL include a flushr-authored `android_emulator` cleaner labelled `Android Emulator` with one option, `quick_boot`, that deletes the folder `snapshots\default_boot` of every virtual device in `%UserProfile%\.android\avd\*.avd`, with its contents, and carries a warning about the cold boot. It MUST NOT touch other snapshot folders (saved by hand) or any other file of a virtual device. The cleaner SHALL be skipped while `emulator.exe` or a `qemu-system-*` emulator process runs for the signed-in user. The option SHALL be tagged `SLOW` (caution) and be off by default.

#### Scenario: Saved snapshots stay

- **GIVEN** a virtual device holds `snapshots\default_boot\ram.img`, `snapshots\before_login\ram.img` and `userdata-qemu.img.qcow2`
- **WHEN** the `android_emulator` cleaner is scanned
- **THEN** `default_boot` and its `ram.img` are yielded and nothing else is

#### Scenario: Emulator running

- **GIVEN** `qemu-system-x86_64.exe` runs for the signed-in user
- **WHEN** a flush includes the `android_emulator` cleaner
- **THEN** the source is skipped with the running-application notice

### Requirement: The uv cleaner ships

The shipped rule set SHALL include a flushr-authored `uv` cleaner labelled `uv` with one option, `cache_prune`, that uses only `flushr.uv.cache_prune`. The cleaner SHALL be skipped while `uv.exe` runs for the signed-in user. The option SHALL carry no risk tag and SHALL be off by default.

#### Scenario: Shipped uv cleaner

- **WHEN** the embedded rules are loaded and the catalog is built
- **THEN** cleaner `uv` has option `cache_prune` with one native action, and it is off by default

### Requirement: Obsolete extension folders are read from their list

An action with `search="flushr.obsolete"` SHALL yield, for the folder its `path` names, each folder that the `.obsolete` JSON file in that folder lists with the value `true`, with everything in it, the folder last. A listed name SHALL count only when it is a single plain folder name (no separator, drive, `.` or `..`) and names an existing folder directly inside the action's folder. A missing `.obsolete` file SHALL yield nothing; an unreadable or malformed one SHALL yield nothing and be reported as a scan problem.

#### Scenario: Listed versions are yielded

- **GIVEN** `extensions` holds `a.b-1.0.0`, `a.b-2.0.0` and `.obsolete` with `{"a.b-1.0.0": true}`
- **WHEN** an action `flushr.obsolete` over `extensions` is scanned
- **THEN** `a.b-1.0.0` and everything in it are yielded, and nothing of `a.b-2.0.0` is

#### Scenario: Names outside the folder are ignored

- **GIVEN** `.obsolete` lists `..\other`, `C:\x` and `a.b-1.0.0` with `false`
- **WHEN** the action is scanned
- **THEN** nothing is yielded

### Requirement: The VS Code extensions cleaner ships

The shipped rule set SHALL include a flushr-authored `vscode_extensions` cleaner labelled `VS Code extensions` with options `obsolete` (`flushr.obsolete` over `%UserProfile%\.vscode\extensions`, `.vscode-insiders\extensions`, `.vscode-oss\extensions` and `.cursor\extensions`) and `cpptools_ipch` (everything below `%LocalAppData%\Microsoft\vscode-cpptools\ipch` and the `.BROWSE.VC.DB*` files of the folders beside it), in that order. `cpptools_ipch` SHALL carry a warning. The source SHALL be skipped while `Code.exe`, `Code - Insiders.exe`, `VSCodium.exe` or `Cursor.exe` runs for the signed-in user. It MUST NOT touch an extension folder that `.obsolete` does not list, or VS Code's settings.

#### Scenario: Shipped cleaner

- **WHEN** the embedded rules are loaded
- **THEN** cleaner `vscode_extensions` is present with `obsolete` first and `cpptools_ipch` second, and every action of `obsolete` uses `flushr.obsolete`

#### Scenario: VS Code running

- **GIVEN** `Code.exe` runs for the signed-in user
- **WHEN** a flush includes the `vscode_extensions` cleaner
- **THEN** the source is skipped with the running-application notice
