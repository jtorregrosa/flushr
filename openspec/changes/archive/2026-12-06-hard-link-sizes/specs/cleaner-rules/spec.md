## MODIFIED Requirements

### Requirement: Developer tool cleaners ship
The shipped rule set SHALL include flushr-authored cleaners for developer tool caches: `npm`, `yarn`, `cargo`, `nuget`, `pip`, `poetry`, `gradle`, `maven`, `go`, `playwright`, `puppeteer`, `jetbrains`, `visual_studio`, `composer`, `dart`, `deno`, `vcpkg`, `coursier`, `pnpm` (`%LocalAppData%\pnpm\store`) and `bun` (`%UserProfile%\.bun\install\cache`). Their actions SHALL only empty fixed cache folders below `%LocalAppData%` or `%UserProfile%`. They MUST NOT touch installed tools (`.cargo\bin`, pub `bin` and `global_packages`, Coursier `arc`), settings or credentials (`%AppData%\JetBrains`, `%AppData%\Composer`), Poetry `virtualenvs`, or a project's own folders.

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
