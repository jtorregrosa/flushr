# Proposal

## Why

A read-only survey of the owner's machine (2026-12-07) looked for more developer waste after Git turned out to hold little (1.25 GiB of `.git` across 37 repositories, about 100 MiB recoverable by `git gc`, which would mean running `git` inside every repository). Three rebuildable caches that no source covers today stood out:

- VS Code keeps old versions of updated extensions until it gets round to removing them: 435 MiB in three folders listed in `%UserProfile%\.vscode\extensions\.obsolete`.
- The Android Gradle plugin's native build cache, `.cxx` next to the app's `build.gradle`: 215 MiB in one project.
- The C/C++ extension's caches in `%LocalAppData%\Microsoft\vscode-cpptools`: IntelliSense precompiled headers (`ipch`) and code browsing databases (`<hash>\.BROWSE.VC.DB`), 211 MiB.

None of them is in BleachBit: its `vscode` cleaner empties VS Code's own caches and logs, not extension folders or extension caches.

## What Changes

- New flushr-only search `flushr.obsolete`: the folders a VS Code-style `.obsolete` file in the action's folder lists as obsolete, each with everything in it. Names that are not a single plain folder name are ignored.
- New flushr-authored cleaner `vscode_extensions` (_VS Code extensions_, Developer tools) with two options:
  - `obsolete` (_Old extension versions_): `flushr.obsolete` over the extension folders of VS Code, VS Code Insiders, VSCodium and Cursor. No tag, on by default.
  - `cpptools_ipch` (_C/C++ IntelliSense cache_): empties `vscode-cpptools\ipch` and deletes the `.BROWSE.VC.DB*` files beside it. `SLOW`, because IntelliSense rebuilds them; off by default like other tagged options.
  - Skipped while VS Code, Insiders, VSCodium or Cursor runs for the user.
- `projects` › `gradle_build` also deletes `.cxx` next to `build.gradle*`.
- **Not included:** opencode's `~\.cache\opencode` (936 MiB). It is almost all `npm`, the installed opencode plugins; deleting it leaves opencode without its plugins until it reinstalls them in the background, and an unpinned plugin may come back at a newer version. It is configuration, not cache.

## Capabilities

### New Capabilities

### Modified Capabilities

- `cleaner-rules`: a new requirement for `flushr.obsolete` and the `vscode_extensions` cleaner; the projects cleaner's `gradle_build` gains `.cxx`.

## Impact

- `flushr-core` (`Search::Obsolete`), `flushr-scan` (the search), `flushr-cleanerml` (rules, load tests, snapshot), `flushr-core` catalog.
- No UI or binding change: the new cleaner is an ordinary source row in Developer tools.
