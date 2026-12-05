# 0008. Run unelevated; restart as administrator on demand

- Status: Superseded by [0010](0010-always-elevated.md)
- Date: 2026-12-04

## Context

Some Windows sources (system temp, Windows Update cache, system logs, other users' data) can only be read or deleted with administrator rights. The options were:

1. Never elevate; show a notice row on the affected sources.
2. Run unelevated and, when the user asks for it, restart the whole app elevated.
3. Ship a separate elevated helper process that the unelevated UI talks to.

Option 3 adds an IPC boundary that is itself attack surface (a privileged process taking paths from an unprivileged one) and doubles the packaging work. Option 1 leaves real space on the table for users who want it.

## Decision

flushr **always starts unelevated** (`asInvoker` manifest). Sources that need rights the process does not have are scanned as far as possible and marked as needing admin; they are never selected by default.

A *Notice row* on those sources offers **Restart as administrator**. It relaunches the same executable through `ShellExecuteExW` with the `runas` verb (UAC prompt), passing only a fixed flag (`--elevated-restart`), never paths or a selection. The unelevated instance exits once the elevated one has started. The elevated instance rescans from scratch; settings come from the same per-user config file.

## Consequences

- No privileged helper, no privileged IPC; the elevated process is the normal app with the same deletion safety rules (plan, denylist, no link following).
- The single-instance plugin must hand over to the elevated instance instead of focusing the old window.
- A scan result never crosses the privilege boundary, so the user sees the rescan before anything is deleted.
- Running elevated changes which user profile `%AppData%` resolves to only if a different account approves UAC; the elevated instance shows a notice when the account differs from the one that started the app.
- Lives in the `flush-engine` change (OS layer in `flushr-clean`) and the `clean-view` UI change.
