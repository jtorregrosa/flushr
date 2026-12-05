## 1. Settings model and commands (flushr-app)

- [ ] 1.1 `settings_view` module: `SettingsView` (general, cleaning, sites, locations, updates, advanced) built from settings and the keep list, with unit tests
- [ ] 1.2 `State`: `settings_view()`, `set_setting`, `add_site`, `remove_site`, `add_location`, `remove_location`; rebuild rules and catalog when custom locations or community cleaners change; tests on a fixture state
- [ ] 1.3 `list_cookie_hosts` (hosts with browsers and kept flag) and `pick_location` with `tauri-plugin-dialog`
- [ ] 1.4 IPC commands registered with tauri-specta; regenerate `bindings.ts`

## 2. UI

- [ ] 2.1 API layer (Tauri and demo) and store: settings state, screen routing, `Ctrl ,`, Esc and Back
- [ ] 2.2 `SettingRow`, `Segmented`, `Select` and the Back mode of the top bar
- [ ] 2.3 Settings page with section index and the General, Cleaning, Updates and Advanced sections
- [ ] 2.4 Cookies to keep (list, add by typing, picker) and Custom locations (list, add folder or file)

## 3. Tests and docs

- [ ] 3.1 Vitest for the controls and lists; Playwright for open, change, persist, back, add and remove
- [ ] 3.2 README status and `docs/architecture.md` Settings section

## 4. Wrap-up

- [ ] 4.1 `pwsh scripts/ci.ps1` green
- [ ] 4.2 PR with screenshots of Paper and Ink
