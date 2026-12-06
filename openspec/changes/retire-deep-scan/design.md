## Context

`deepscan.xml` is vendored BleachBit (`crates/flushr-cleanerml/cleaners/`), embedded by `build.rs` like every other file. The catalog marked it `expert = true`, which hid the source unless `cleaning.expert` was on, kept its options off by default, made the CLI refuse it, and made the app and CLI pass an empty deep-root list. Projects (`projects.xml`, #51/#52) now cover its developer options. The spike (§5b) approved retiring it.

## Goals / Non-Goals

**Goals:**
- Stop shipping `deepscan` without forking the vendored corpus.
- Keep the useful, harmless part as an ordinary source anyone sees.
- Remove Expert mode everywhere, with no dead setting left behind.

**Non-Goals:**
- Honouring `skip_open` (Vim swap files come back with it).
- Office owner files (`~$*.docx`) whose document is gone: needs a sibling check the engine does not have.
- Name-matched backups (`*.bak`, `foo~`): user data, stays out.

## Decisions

1. **Retire by not embedding.** `build.rs` keeps a `RETIRED` list (`deepscan.xml`) and skips it when embedding. Alternatives: deleting the file (breaks the clean upstream diff `scripts/sync-cleaners.ps1` relies on) or hiding it in the catalog (keeps dead rules loaded and scanned by the CLI). Not embedding is the smallest change with no dead code.
2. **New authored file `rules/leftovers.xml`.** The regexes are copied from upstream with credit in the header (GPL). Option `tmp` is renamed `office_tmp` and relabelled so it no longer clashes with *System › Temporary files*.
3. **Category System, no tags.** The files are tiny and regenerated (`Thumbs.db`) or crash debris, so they are on by default like other untagged options. `SLOW` tags were only there to keep the old source quiet.
4. **System heads its group.** Sorting by label put *Leftover files* before *System*. The sort key now ranks `system` first within its category; the rest stay by label. Matches DESIGN.md, where System is the first row.
5. **Deep roots are always the profile.** `deep_roots()` in the app and CLI no longer reads settings. The existing rule that leaves out deep options that are off still applies, so turning *Leftover files* off removes the profile walk.
6. **Old settings files load.** `Settings` does not deny unknown fields, so `expert = true` is ignored; a test pins that. `settings set cleaning.expert` now fails as an unknown key.

## Risks / Trade-offs

- [A default scan now walks the user profile] → In release builds it reads the NTFS index (ADR 0010), and walks inside the profile share their listing with the deep walk. Dev builds unelevated walk the profile; acceptable for development.
- [Scripts using `--cleaner deepscan` or `cleaning.expert` break] → Pre-1.0, no public release yet; the error names the unknown cleaner or key.
- [Feature not in BleachBit?] → No: a subset of BleachBit's deep scan, regrouped. Nothing new is matched.
