## Context

flushr embeds BleachBit's corpus (`cleaners/`) and its own CleanerML (`rules/`, until now only `system.xml`). Cleaners are shown when the presence check finds any item, so a cleaner for a tool that is not installed costs nothing on screen. The catalog adds category, risk tag and safe default per option.

## Goals / Non-Goals

**Goals:**
- Reclaim the common tool caches with plain CleanerML: no engine change.
- One source per tool, so the user decides per tool, like any app.
- Never delete what is not a cache: tools, settings, credentials, environments, project files.

**Non-Goals:**
- Hard-link-aware sizes (pnpm, uv, Bun, conda): their caches stay out until sizes count hard links once (follow-up issue).
- Caches moved by environment variables (`CARGO_HOME`, `GOCACHE`, `NUGET_PACKAGES`, …): an undefined `%VAR%` in a rule reports a scan issue, so only defaults are covered.
- Project artifacts and Docker (later changes in the spike's order).

## Decisions

- **One file and one cleaner per tool**, in `rules/`, named after the cleaner id (none collide with the vendored corpus). Alternative: one `devtools` cleaner with an option per tool. Rejected: a source row is "app → options" (DESIGN.md §5), and tools are apps.
- **`walk.all` on fixed folders.** Folders stay, their contents go, so tools find the folder they expect. Globs only where the folder name carries a version (`JetBrains\*\caches`, `VisualStudio\*\ComponentModelCache`, `daemon\*\*.log`).
- **Tags by the cost of losing it.** Downloads → `LOSES DOWNLOADS`; local rebuilds → `SLOW`. Logs, NuGet's HTTP cache (restores use the global packages folder) and Gradle daemon logs carry no tag and are on by default.
- **Running detectors only where deleting under a running process is harmful:** JetBrains IDEs and Visual Studio (open caches), NuGet with Visual Studio, Cargo with `cargo.exe`. Command-line tools that run for seconds (npm, pip, go) have none: a locked file is reported busy and left.
- **Overlap with Android Studio's `gradle_cache`.** That upstream option deletes all of `.gradle\caches`; the Gradle cleaner targets `build-cache-1` only. The plan deduplicates items across options, so both on deletes each file once.
- **Maven's local repository** also holds artifacts installed with `mvn install`; its warning says they must be built again.

## Risks / Trade-offs

- [A tool changes its default folder] → nothing is found and the source hides; no wrong deletion.
- [Totals count an overlapping Gradle file twice when both Gradle options are on] → existing behaviour for overlapping sources (BleachBit plus winapp2); the plan and the receipt count it once.

## Migration Plan

None. New options follow the catalog defaults.

## Open Questions

None.
