# Tasks

## 1. Vendored corpus

- [ ] 1.1 Write `scripts/sync-cleaners.ps1 -Ref <commit>` (downloads `cleaners/*.xml` from `jtorregrosa/flushr-old` at that ref, replaces `crates/flushr-cleanerml/cleaners/`, writes `UPSTREAM` with repo, commit, date); verify by running it with `d6606acb0e389f1a2f036410a831c5989f8dfbcf` and checking that 108 XML files and `UPSTREAM` exist
- [ ] 1.2 Document the refresh procedure (run script, review diff, update snapshot) in `crates/flushr-cleanerml/README.md`; verify the documented command matches the script's parameters
- [ ] 1.3 Add `build.rs` generating the sorted `FILES` table with `include_str!` and `rerun-if-changed`; verify with a unit test that `FILES.len() == 108` and names are sorted

## 2. Rule model in `flushr-core`

- [ ] 2.1 Add `regex` to the workspace catalog and `flushr-core`; verify `cargo deny check licenses` still passes
- [ ] 2.2 Implement `rules` module types from design D4 (ids as newtypes, `ActionKind`, `Search`, `Filter`, `Var`, `VarValue`, `RunningDetector`); verify `cargo clippy -p flushr-core -- -D warnings` is clean
- [ ] 2.3 Implement `PathTemplate` parsing into `Literal`/`Var`/`Env` segments with `referenced_vars()`; verify unit tests for `$$profile$$/Temp/`, `%LocalAppData%\Google`, mixed, and an unterminated `$$x` (error), plus a proptest that `raw()` round-trips
- [ ] 2.4 Implement `os` attribute matching (absent, list, negation, unknown names) for Windows; verify unit tests for `windows`, `linux`, `!windows`, `linux,windows`, `unix`

## 3. Parser in `flushr-cleanerml`

- [ ] 3.1 Implement the quick-xml event reader for `<cleaner>`, `<label>`, `<description>`, `<running>`, `<var>`/`<value>`, `<option>`, `<warning>`, `<action>`, with byte offsets mapped to line numbers; verify a fixture test that reproduces the `google_chrome` scenario from the spec
- [ ] 3.2 Reject DOCTYPE/entities before reading rules; verify the spec's entity-expansion fixture is rejected with a report entry
- [ ] 3.3 Implement validation and per-unit isolation (missing label/description, unknown child element, invalid regex, unknown command, undefined variable, option left without actions, duplicate cleaner id); verify one fixture test per reason, each asserting the reported file, ids, line and reason
- [ ] 3.4 Map every command from design D4 to `ActionKind`, with the six unsupported commands as `Unsupported`; verify a table-driven test covering all 17 Windows commands plus an unknown one
- [ ] 3.5 Expose `load_embedded() -> (RuleSet, LoadReport)` and `load(files)`; document the public API with rustdoc examples; verify `cargo test --doc -p flushr-cleanerml` passes

## 4. Corpus guarantees

- [ ] 4.1 Add the corpus test: embedded set loads with an empty report; verify it passes on the pinned corpus
- [ ] 4.2 Add an `insta` snapshot of `cleaner id → [option ids]` (and unsupported markers); verify `cargo insta test` produces a committed snapshot with 64 or fewer Windows cleaners and that the snapshot is stable on a second run

## 5. CLI

- [ ] 5.1 Add `flushr rules [--json] [--timings]` per design D7; verify an integration test (assert_cmd or `std::process::Command`) that the output contains `google_chrome` and exits 0, and a unit test that a non-empty report maps to exit code 1
- [ ] 5.2 Mention `flushr rules` in `README.md` (Development section); verify the command runs as written

## 6. Integration

- [ ] 6.1 Run the full gate (`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo deny check`, `cargo machete`); verify all pass
- [ ] 6.2 Run `flushr rules --timings` in release and record the load time in the PR description; verify it is under 30 ms or open a follow-up issue

## Workflow follow-up

- Archive the change after review (`openspec archive cleanerml-rules`), then confirm `openspec/specs/cleaner-rules/spec.md` exists.
