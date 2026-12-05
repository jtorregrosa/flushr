## Context

The scan already starts on launch, so a first-run screen is the Clean view in its Scanning state with different content in the list column. No new screen or route is needed.

## Goals / Non-Goals

**Goals:** one screen, answers saved immediately, nothing blocks the scan or the rest of the app, the same cookie picker as Settings.

**Non-Goals:** onboarding tour, telemetry about the answers, a separate persisted "answers" file.

## Decisions

### D1. Persist in settings

`general.first_run_done` and `general.main_browser` are ordinary settings, so they are saved by the existing `set_setting` command, appear in `flushr settings list` and survive a damaged-file recovery like any other value. A user who deletes `settings.toml` sees the first run again, which is the expected behaviour.

### D2. The view model carries the questions

`CleanView.firstRun` is `Some` while `first_run_done` is false. It holds the browsers found by the scan (empty while it runs, so the select shows *Detecting browsers…*), the main browser and the expert flag. The UI needs no extra command: answers go through `set_setting` (`general.main_browser`, `cleaning.expert`, `general.first_run_done`).

### D3. Main browser ordering

The browser is moved to the front of its category in `build()`, so the Browsers group and the receipt follow. An id that is not in the list changes nothing.

### D4. Keep you signed in

*Yes* opens the Settings screen scrolled to *Cookies to keep* with the picker open (the existing `openSettings` + `openPicker`). Closing Settings returns to the first-run screen. *No* leaves the list as it is. The control is a two-way segmented switch that only triggers the action; the list itself is the source of truth.

### D5. Continue

*Continue* sets `first_run_done`. It is always enabled: the owner may skip every question. `Esc` does nothing here so a stray key press cannot dismiss the questions.

## Risks / Trade-offs

- Existing installs (all development ones) see the first run once after upgrading; acceptable for a pre-release.
- The main browser is not editable from the Settings page in this change; the setting is documented for the CLI.
