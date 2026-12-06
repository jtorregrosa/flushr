## MODIFIED Requirements

### Requirement: The projects cleaner ships
The shipped rule set SHALL include a flushr-authored `projects` cleaner whose actions all use `flushr.project`: `node_modules` (next to `package.json`), `js_build_cache` (`.next\cache`, `.nuxt`, `.svelte-kit`, `.parcel-cache`, `.turbo` next to `package.json`, `.angular\cache` next to `angular.json`), `rust_target` (`target` next to `Cargo.toml`), `rust_incremental` (`target\debug\incremental` and `target\release\incremental` next to `Cargo.toml`), `maven_target` (`target` next to `pom.xml`), `gradle_build` (`build` and `.gradle` next to `build.gradle*` or `settings.gradle*`), `dotnet_build` (`bin` and `obj` next to `*.csproj`, `*.fsproj` or `*.vbproj`), `flutter_build` (`build` and `.dart_tool` next to `pubspec.yaml`), `python_venv` (`.venv` and `venv` holding `pyvenv.cfg`) and `python_cache` (`__pycache__`, `.pytest_cache`, `.mypy_cache`, `.ruff_cache`, `.tox`).

#### Scenario: Node dependencies need a package.json
- **WHEN** the shipped rules are loaded
- **THEN** `projects` › `node_modules` has one action with path `node_modules` and marker `package.json`

#### Scenario: Virtual environments need pyvenv.cfg
- **WHEN** the shipped rules are loaded
- **THEN** every action of `projects` › `python_venv` requires `pyvenv.cfg` inside
