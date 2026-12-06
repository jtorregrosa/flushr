## Why

The deep scan is BleachBit's catch-all, vendored unchanged: nine name-matched options for three unrelated audiences, behind an Expert mode that gates nothing else (spike `docs/spikes/developer-cleaners.md` §5b). Its developer options are now done properly by the Projects source (marker-checked, whole folders, idle rule), its backups can be the user's own files, and Vim swap files of open sessions would be offered because flushr does not honour `skip_open`. What is left worth keeping is tiny and useful to everyone: `Thumbs.db`, `.DS_Store` and Office crash temporaries. Issue #53.

## What Changes

- **BREAKING (CLI)**: `deepscan` is no longer a source. `deepscan.xml` stays vendored so the corpus sync keeps a clean diff, but it is not embedded. `flushr flush --cleaner deepscan` now fails as an unknown cleaner.
- New flushr-authored **Leftover files** source (`leftovers`, category System): `thumbs_db`, `ds_store`, `office_tmp`, matched by name across the user profile with `search="deep"`. No risk tag, so on by default. `backup` and `vim_swap_user` stay out.
- **BREAKING (settings)**: Expert mode is removed: the `cleaning.expert` setting, the catalog `expert` field (source and option), the CLI `[expert]` markers and refusal, and the Settings row. An old `settings.toml` with `expert` still loads; the key is ignored.
- Deep searches always cover the user profile (no setting turns them off); a deep option that is off is still left out of the scan, as today.
- *System* heads its category in the catalog order, so the new *Leftover files* row sorts after it.
- Docs: DESIGN.md (Settings table, first-launch note, Inherit list), README, CLAUDE.md product decisions.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `source-catalog`: safe defaults and visibility lose Expert mode; `flushr catalog` loses the Expert marker; System sorts first in its group; the Leftover files source replaces the deep scan.
- `settings`: `cleaning.expert` is removed; old files with it still load.
- `settings-view`: the Cleaning section loses the Expert mode row.
- `system-native`: Expert mode no longer gates sources; deep searches cover the user profile.
- `clean-view`: the "deep options off are not scanned" scenarios use Leftover files.
- `cleaner-rules`: retired vendored files are not embedded; the shipped rule set includes `leftovers`.

## Impact

- Crates: `flushr-cleanerml` (build script, new rule file, snapshot), `flushr-core` (catalog data and model), `flushr-settings`, `flushr-app` (view, state, settings view, bindings), `flushr-cli` (catalog, flush, context).
- UI: `SettingsPage.svelte`, demo API, e2e settings test. `ui/src/lib/bindings.ts` regenerated.
- Performance: Leftover files is on by default, so a default scan walks the user profile. In release builds (always elevated) that walk reads the NTFS index; turning the source off removes the walk.
