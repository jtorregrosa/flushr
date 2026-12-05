## 1. Backend

- [x] 1.1 `flushr-settings`: drop `general.first_run_done` and `general.main_browser`; test that a file carrying them still loads
- [x] 1.2 `flushr-app`: drop `first_run`, `FirstRunView`, `BrowserChoice` and main-browser ordering from the view-model; regenerate bindings

## 2. UI

- [x] 2.1 Remove `FirstRunPanel`, its unit and e2e tests, `?demo=firstrun`, store actions and the hero's `First run` eyebrow

## 3. Docs and design

- [x] 3.1 DESIGN.md, FIGMA.md, architecture.md, CLAUDE.md
- [x] 3.2 Figma: delete the First run frames (or mark them removed in FIGMA.md)

## 4. Wrap up

- [x] 4.1 `pwsh scripts/ci.ps1` green
