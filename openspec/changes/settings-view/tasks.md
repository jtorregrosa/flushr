## 1. Settings model and commands (flushr-app)

- [x] 1.1 `settings_view` module: `SettingsView` (general, cleaning, sites, locations, updates, advanced) built from settings and the keep list, with unit tests
- [x] 1.2 `State`: `settings_view()`, `set_setting`, `add_site`, `remove_site`, `add_location`, `remove_location`; rebuild rules and catalog when custom locations or community cleaners change; tests on a fixture state
- [x] 1.3 `list_cookie_hosts` (hosts with browsers and kept flag) and `pick_location` with `tauri-plugin-dialog`
- [x] 1.4 IPC commands registered with tauri-specta; regenerate `bindings.ts`

## 2. UI

- [x] 2.1 API layer (Tauri and demo) and store: settings state, screen routing, `Ctrl ,`, Esc and Back
- [x] 2.2 `SettingRow`, `Segmented`, `Select` and the Back mode of the top bar
- [x] 2.3 Settings page with section index and the General, Cleaning, Updates and Advanced sections
- [x] 2.4 Cookies to keep (list, add by typing, picker) and Custom locations (list, add folder or file)

## 3. Tests and docs

- [x] 3.1 Vitest for the controls and lists; Playwright for open, change, persist, back, add and remove
- [x] 3.2 README status and `docs/architecture.md` Settings section

## 4. Wrap-up

- [x] 4.1 `pwsh scripts/ci.ps1` green
- [x] 4.2 PR with screenshots of Paper and Ink
