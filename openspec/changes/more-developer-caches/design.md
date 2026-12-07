# Design

## Context

VS Code installs each extension version in its own folder under `%UserProfile%\.vscode\extensions`. After an update it records the old folder in `.obsolete`, a JSON object such as `{"ms-python.python-2025.1.0": true}`, and removes the folder later, when it next cleans up. Until then the folder stays; on the owner's machine three such folders hold 435 MiB. VS Code forks (Insiders, VSCodium in `.vscode-oss`, Cursor in `.cursor`) use the same layout.

## Decisions

- **A search, not a glob.** Which versions are old is VS Code's decision, written in `.obsolete`; guessing from version numbers in folder names would risk deleting the version in use. `flushr.obsolete` reads that file and yields only the listed folders. It runs inside the scanner like the other searches (no program, no API), so the plan, dry run and protected-path checks apply unchanged.
- **Strict names.** A listed name must be one plain path component naming an existing folder directly inside the action's folder: no separator, drive, `.` or `..`, and only entries whose value is `true`. The JSON is read with `serde_json`; a malformed file is a scan problem and yields nothing.
- **One cleaner for VS Code's extensions.** BleachBit's vendored `vscode` cleaner covers VS Code's own caches; the flushr-authored `vscode_extensions` cleaner sits next to it rather than editing the vendored file. Its options: `obsolete` (no tag: VS Code already gave these folders up; on by default) and `cpptools_ipch` (`SLOW`: IntelliSense rebuilds its precompiled headers). The C/C++ extension keeps precompiled headers in `%LocalAppData%\Microsoft\vscode-cpptools\ipch` and, for folders without workspace storage, a code browsing database `.BROWSE.VC.DB` in a hashed folder beside it (94 MiB each on the owner's machine). Both are rebuilt by re-parsing; the option deletes the headers and the database files (with their `-shm`/`-wal`), not the hashed folders. Custom `C_Cpp.intelliSenseCachePath` and browse database paths are not read.
- **Running editors.** The cleaner is skipped while `Code.exe`, `Code - Insiders.exe`, `VSCodium.exe` or `Cursor.exe` runs for the user, so an editor never loses a folder it has open.
- **`.cxx` with Gradle.** The Android Gradle plugin keeps CMake/ndk-build intermediates in `.cxx` next to the module's `build.gradle[.kts]`, beside `build`. It joins `gradle_build` (same marker, same `SLOW` risk) rather than a new option.
- **opencode left out.** `~\.cache\opencode\npm` holds the installed opencode plugins (936 MiB of 940); opencode reinstalls missing ones in the background at start, but until then it runs without them, and unpinned plugins may come back newer. That is configuration, not a cache.

## Risks / Trade-offs

- VS Code may already be removing a listed folder when flushr scans it; the scan sees what exists, and the flush is skipped while VS Code runs.
- A user who set a custom IntelliSense cache or browse database path gets nothing from `cpptools_ipch`.
- Measured with `flushr scan --walk` on the owner's machine: `obsolete` 436 MiB, `cpptools_ipch` 211 MiB, `.cxx` 215 MiB; `flushr flush --dry-run --cleaner vscode_extensions` plans the 434 entries of `obsolete` and nothing else.
