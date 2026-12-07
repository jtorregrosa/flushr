## Context

`scan::run` detects the running applications once, before scanning, and `AppState::finish_scan` stores them; `view::build` turns each into a *SKIPPED* notice. `flush::run` detects them again right before planning and again before acting, so a flush is never wrong, only the notice is stale.

## Goals / Non-Goals

**Goals:** the notice follows reality without a rescan; cheap enough to run every few seconds.

**Non-Goals:** watching process start and stop events (WMI or ETW); rechecking during a scan or a flush (the flush has its own checks); changing what the scan measures (it already measures a running source).

## Decisions

- **Poll plus focus, not process events.** Enumerating processes is a single snapshot call and the rules are already loaded; a 3-second interval while the view is `ready` and `document.visibilityState` is `visible`, plus a check on `focus`, covers the usual path (close the browser, come back) at once and the rest within seconds. Process events would need WMI or ETW for a notice.
- **Backend decides whether anything changed.** `refresh_running` returns `Option<CleanView>`: `None` when the set is the same, so the UI does not re-render every 3 seconds. It does nothing (returns `None`) while a scan or flush runs or before the first scan, because `running` is only meaningful next to a report.
- **Detection runs outside the state lock.** The command clones the rule set `Arc`, detects, then locks only to compare and store.

## Risks / Trade-offs

- A poll every 3 seconds costs a process snapshot (well under a millisecond of work at typical process counts) → acceptable; it stops when the window is hidden or the view is not ready.
- A notice can be up to 3 seconds behind when the window is visible but not focused → acceptable; the flush checks again anyway.
