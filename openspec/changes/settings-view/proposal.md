## Why

The settings engine (`flushr-settings`) exists, but the app has no screen to change anything: the theme can only be cycled from the status bar and the cookies keep list and custom locations can only be edited from the CLI. The Settings screen (Figma `Settings`, Paper `7:2120`, Ink `8:2572`) closes that gap.

## What Changes

- `flushr-app` exposes the settings as a `SettingsView` and accepts changes one at a time (`set_setting`), saving them at once. Changing *Custom locations* or *Community cleaners* rebuilds the rules and catalog and rescans.
- The cookies keep list is edited from the screen: add a site by typing it or by picking from the cookie hosts found in the browsers' databases, remove a site. A domain covers its subdomains.
- Custom locations are edited from the screen: add a folder or a file through the native picker, remove one. Locations in protected places are listed with a *Protected* note; a flush refuses them.
- The UI gains a second screen. `Ctrl ,` or the *Settings* button in the top bar opens it, `Esc` or *Back* returns. It is one scrolling page with a section index (General, Cleaning, Cookies to keep, Custom locations, Updates, Advanced) and controls that apply as they are changed.
- New controls: setting row, segmented control, select, site list with picker, location list.

Out of scope: the command palette (#12), the first-run questions (#13), downloading or checking for updates, and acting on *Language* (English only in v1) and *Debug log* beyond saving them.

## Capabilities

### New Capabilities

- `settings-view`: the Settings screen, its controls, the cookies keep list and custom locations editors.

### Modified Capabilities

- none (the Clean view only gains the entry point, which the new capability specifies).

## Impact

- `crates/flushr-app`: settings view model, state methods, IPC commands, `tauri-plugin-dialog` for the native picker.
- `ui`: screen routing in the store, Settings page and its controls, API layer (Tauri and demo), Vitest and Playwright tests.
- Docs: README status and `docs/architecture.md`.
