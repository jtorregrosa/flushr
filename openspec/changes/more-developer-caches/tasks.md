# Tasks

## 1. Search

- [x] 1.1 Add `Search::Obsolete` (`flushr.obsolete`) in `flushr-core`, with its parse test
- [x] 1.2 Implement the search in `flushr-scan`: read `.obsolete`, keep `true` entries with a plain folder name that exists, yield each folder with everything in it; tests for listed, unlisted, unsafe names and a malformed file

## 2. Rules

- [x] 2.1 Add `rules/vscode_extensions.xml` (`obsolete`, `cpptools_ipch`, running editors) and its catalog entry
- [x] 2.2 Add `.cxx` next to `build.gradle*` to `projects` › `gradle_build`
- [x] 2.3 Update the load tests and the shipped-rules snapshot

## 3. Check

- [x] 3.1 `pwsh scripts/ci.ps1` green
- [x] 3.2 Dry run of the new sources on the owner's machine (no deletion)
