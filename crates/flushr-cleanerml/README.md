# flushr-cleanerml

Parses BleachBit's CleanerML rule files into the `flushr_core::rules` model.

## Vendored rules

`cleaners/*.xml` is a verbatim copy of `cleaners/` from the BleachBit fork
[jtorregrosa/flushr-old](https://github.com/jtorregrosa/flushr-old). The files are
GPL-3.0-or-later, authored by the BleachBit contributors. `cleaners/UPSTREAM` records the
commit and date they were taken from.

Do not edit the XML by hand. To update, run from the repository root:

```powershell
pwsh scripts/sync-cleaners.ps1 -Ref <commit-or-branch>
cargo nextest run -p flushr-cleanerml   # corpus test and snapshot
```

If upstream changed the set of cleaners or options, the snapshot test fails. Review the diff
in `tests/snapshots/` and accept it with `cargo insta review` (or rerun with
`INSTA_UPDATE=always`). If the corpus test reports rejected rules, fix the parser or decide
explicitly how to handle the new construct before merging.

## flushr-authored rules

`rules/*.xml` holds CleanerML written for flushr itself, such as `system.xml` (the *System*
source: temporary files, logs, memory dumps, prefetch, MUI cache) and one file per developer
tool cache (`npm.xml`, `cargo.xml`, `gradle.xml`, …; not in BleachBit), `projects.xml` (build
output of developer projects) and `leftovers.xml` (the harmless name matches of BleachBit's deep
scan). The sync script never
touches this folder, so edit these files by hand. A file name may exist in only one of the
two folders; the build fails on a duplicate.

## How the files are used

`build.rs` embeds every `cleaners/*.xml` and `rules/*.xml` with `include_str!`, except the
vendored files flushr retires (its `RETIRED` list: `deepscan.xml`, replaced by `projects.xml`
and `leftovers.xml`). Retired files stay in `cleaners/` so the sync keeps a clean diff. At startup `load_embedded()`
parses them, keeps only rules for Windows, and returns a `RuleSet` plus a `LoadReport` of
anything rejected. Nothing is read from disk at runtime.

`flushr rules` prints the loaded rules and the report.
