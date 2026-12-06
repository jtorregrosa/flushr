## ADDED Requirements

### Requirement: Project actions name artifacts relative to a project
An action with `search="flushr.project"` SHALL name an artifact folder by a plain relative `path` (one or more names separated by `\`), with an optional `marker` (a file or folder name glob that must sit next to the artifact) and an optional `inside` (a plain name that must sit inside it). The loader MUST reject, as a malformed action, a `path` that is empty, absolute, holds a variable, a wildcard, a drive or a `.` or `..` step; a `marker` or `inside` that holds a separator, a drive or a variable; and an `inside` with wildcards.

#### Scenario: Valid project action
- **WHEN** a rule has `<action command="delete" search="flushr.project" path="node_modules" marker="package.json"/>`
- **THEN** it loads with search `Project`, marker `package.json` and no `inside`

#### Scenario: Escaping the project is rejected
- **WHEN** a project action has `path="..\x"` or `path="%Temp%\x"`
- **THEN** the option is dropped with an invalid-attribute issue naming `path`

### Requirement: The projects cleaner ships
The shipped rule set SHALL include a flushr-authored `projects` cleaner whose actions all use `flushr.project`: `node_modules` (next to `package.json`), `js_build_cache` (`.next\cache`, `.nuxt`, `.svelte-kit`, `.parcel-cache`, `.turbo` next to `package.json`, `.angular\cache` next to `angular.json`), `rust_target` (`target` next to `Cargo.toml`), `maven_target` (`target` next to `pom.xml`), `gradle_build` (`build` and `.gradle` next to `build.gradle*` or `settings.gradle*`), `dotnet_build` (`bin` and `obj` next to `*.csproj`, `*.fsproj` or `*.vbproj`), `flutter_build` (`build` and `.dart_tool` next to `pubspec.yaml`), `python_venv` (`.venv` and `venv` holding `pyvenv.cfg`) and `python_cache` (`__pycache__`, `.pytest_cache`, `.mypy_cache`, `.ruff_cache`, `.tox`).

#### Scenario: Node dependencies need a package.json
- **WHEN** the shipped rules are loaded
- **THEN** `projects` › `node_modules` has one action with path `node_modules` and marker `package.json`

#### Scenario: Virtual environments need pyvenv.cfg
- **WHEN** the shipped rules are loaded
- **THEN** every action of `projects` › `python_venv` requires `pyvenv.cfg` inside
