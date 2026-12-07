## ADDED Requirements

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

## MODIFIED Requirements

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
