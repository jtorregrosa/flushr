## Why

Clearing cookies signs the user out of every site, which is why the Cookies option carries the `SIGNS OUT` tag and is off by default. Most people would clean cookies if they could keep the handful of sites they actually stay signed in to. DESIGN.md §6 defines a single *cookies to keep* list for that, and it is the only exclusion list flushr has. Today the flush engine skips every `cookie` item as "not available yet", so browser cookie options do nothing.

## What Changes

- A pure keep-list model in `flushr-core`: domains are normalized (trimmed, leading dots removed, lower case) and a kept domain also keeps its subdomains (`google.com` keeps `mail.google.com`, not `notgoogle.com`).
- `flushr-settings` gains its first real code: a config folder (overridable with `FLUSHR_CONFIG_DIR`) and the keep list stored as `cookies-to-keep.json`, a JSON array of domain strings, written atomically. A missing file is an empty list; an unreadable or malformed file is an error, never an empty list.
- The flush engine runs `cookie` items:
  - keep list unreadable → the item fails with a clear reason and the cookie file is untouched; other options still run (fail safe);
  - empty keep list → the cookie database is deleted together with its `-wal`/`-shm` side files;
  - otherwise → rows of hosts that are not kept are deleted from Chromium (`cookies.host_key`) or Firefox (`moz_cookies.host`) databases, then the database is vacuumed; unknown schemas are skipped untouched; a locked database is skipped as in use;
  - dry run deletes nothing and estimates the bytes from the share of rows that would go.
- A read-only helper lists the distinct cookie hosts found in the scanned cookie databases, so a picker can suggest real sites.
- CLI: `flushr cookies hosts [--json]` and `flushr cookies keep [--add <domain>]... [--remove <domain>]... [--json]`; `flushr flush` uses the stored keep list.

Out of scope: the UI pieces (Cookies row detail, Settings → Cookies to keep, first-run question), which land with the view changes; the other row-level commands (`chrome.*`, `mozilla.*`, `json`, …) handled by `app-data-cleaners` (#25).

## Capabilities

### New Capabilities
- `cookies-to-keep`: the keep list model, its storage, the host listing and the `flushr cookies` commands.

### Modified Capabilities
- `flush-engine`: `cookie` items are now executed (keep-list aware); the "not yet available" requirement no longer covers them.

## Impact

- Crates: `flushr-core` (new `cookies` module), `flushr-settings` (config folder + keep list; new deps `flushr-core`, `serde_json`, `directories`, `thiserror`), `flushr-clean` (cookie execution, host listing, new skip/fail reasons, `Flusher::with_keep_list`), `flushr-cli` (`cookies` subcommand, `flush` loads the list).
- Report JSON gains `SkipReason::NotCookieDatabase` and `FailReason::KeepListUnreadable`.
- No new third-party crates; `rusqlite` is already in use.
- Tests run only on databases created in temporary folders; the sandbox run covers a real flush.
