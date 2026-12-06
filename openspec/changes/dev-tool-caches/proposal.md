## Why

Developers keep tens of GiB in tool caches: on the owner's machine npm, Gradle, NuGet, Maven, Playwright, Cargo and pip alone hold about 21 GiB. BleachBit covers almost none of them (only Android Studio's Gradle cache), so flushr cannot reclaim that space today. The developer-cleaners spike (`docs/spikes/developer-cleaners.md`, tier 1) found this to be the cheapest tier: fixed folders, expressible as plain CleanerML, no engine change. Issue #51. These are features BleachBit does not have.

## What Changes

- 18 new flushr-authored CleanerML cleaners in `crates/flushr-cleanerml/rules/`, one per tool, all in the Developer tools category: npm, Yarn, Cargo, NuGet, pip, Poetry, Gradle, Maven, Go, Playwright, Puppeteer, JetBrains IDEs, Visual Studio, Composer, Dart and Flutter (pub), Deno, vcpkg, Coursier.
- Each option deletes the contents of fixed cache folders below `%LocalAppData%` or `%UserProfile%` (never the folder itself, never tools, settings, credentials or environments).
- Risk tags: package caches carry `LOSES DOWNLOADS`, build caches and IDE indexes `SLOW`; both are off by default. Logs and download caches without side effects are on by default, as usual.
- IDE cleaners (JetBrains, Visual Studio, NuGet's global packages) are skipped while the IDE runs; Cargo while `cargo.exe` runs.
- Left out for now: caches hard-linked into projects (pnpm store, uv, Bun, conda), whose sizes would overstate what a flush frees until sizes account for hard links (follow-up issue); installed toolchains and SDKs; Hugging Face models; JVM diagnostic files.

## Capabilities

### New Capabilities

### Modified Capabilities

- `cleaner-rules`: the shipped rule set includes the developer tool cleaners.
- `source-catalog`: they join the Developer tools category with their risk tags.

## Impact

- `crates/flushr-cleanerml/rules/*.xml` (18 new files), the embedded file count and the shipped-rules snapshot.
- `crates/flushr-core/src/catalog/catalog.toml`: 18 rows.
- No engine, UI or dependency change.
