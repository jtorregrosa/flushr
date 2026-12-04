# 0002. Windows only

- Status: Accepted
- Date: 2026-12-04

## Context

Most of flushr's value is in per-app cleaners, the Recycle Bin, browser profiles and the registry, which are platform-specific. Supporting three platforms triples the test matrix before the product exists.

## Decision

Target **Windows 10/11 x64** only. CI builds and tests on `windows-latest`; `cargo deny` targets `x86_64-pc-windows-msvc`.

## Consequences

- Rules are filtered to `os` matching Windows; Unix-only CleanerML parts (localizations) are ignored.
- The OS layer can use the `windows` crate directly without abstraction layers.
- Platform-neutral crates (`flushr-core`, parsers) stay portable, so a later port is possible but not designed for.
