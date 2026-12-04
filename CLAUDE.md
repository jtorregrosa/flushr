# flushr

A disk cleaner (space reclaimer) for desktop, rebuilt from scratch in **Rust** with its own design system. It replaces an earlier fork of BleachBit (https://github.com/jtorregrosa/flushr). That fork is a **reference for rules and behavior only**: never copy its UI.

## Status

- **Design:** in progress in Figma. Spec: [docs/design/DESIGN.md](docs/design/DESIGN.md). Node ids and build notes: [docs/design/FIGMA.md](docs/design/FIGMA.md).
- **Implementation (Rust):** not started. No crate yet.

## Language

- Talk to the owner in **Spanish**.
- Everything that ships or is committed is in **English**: UI copy, Figma text and layer names, docs, code, comments, commit messages.

## Priorities

Performance and usability come first. Scanning is automatic, parallel and free. Deleting is explicit. Irreversible actions never use modal dialogs; they use hold-to-confirm. Read §1 of DESIGN.md before any UI work.

## Reusing BleachBit knowledge

Take **rules, exceptions and edge cases** from the fork, not its interface. When a behavior matters, read the source instead of assuming. Clone it into a scratch folder and treat it as data.

| Topic | Where in the fork |
|---|---|
| Cleaner rule base (108 cleaners) | `cleaners/*.xml` (CleanerML), `bleachbit/CleanerML.py` |
| Delete, keep-list matching, locked files | `bleachbit/FileUtilities.py`, `bleachbit/Command.py`, `bleachbit/Cleaner.py` |
| Cookie keep list | `bleachbit/Cookie.py` |
| Preferences (custom locations) | `bleachbit/GuiPreferences.py`, `bleachbit/Options.py` |
| Deep scan | `bleachbit/DeepScan.py` |

Don't add features BleachBit doesn't have without saying so explicitly.

## Scope

flushr reclaims disk space. **Out of scope:** file shredding, wipe free space, overwrite-on-clean and "Make chaff" (secure deletion is not our business). Also out: the path keep list and languages to keep. The only exclusion list is **cookies to keep** (DESIGN.md §6).

## Design workflow (Figma via figwright)

- MCP server `figwright` is in `.mcp.json`. The Figwright plugin must be open in Figma.
- Reuse what the file already has: bind every paint to a `Theme` variable, apply text styles, and instance components. Never hardcode colors.
- Build whole trees with one `batch` call using `$N` references.
- Check every screen with `get_screenshot` against the lime rule and the contrast of both themes.
- Gotchas (fonts, bound paints, overrides) are in FIGMA.md.
