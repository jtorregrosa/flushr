# 0004. Embed CleanerML; add winapp2.ini

- Status: Accepted
- Date: 2026-12-04

## Context

Writing cleaners from scratch would take years to reach BleachBit's coverage. BleachBit's CleanerML (108 cleaners, 64 for Windows) is GPL-3.0 and reviewed; winapp2.ini is a large community rule set for Windows that BleachBit can also read.

## Decision

- Vendor BleachBit's `cleaners/*.xml` from the flushr fork at a pinned commit and **embed** them in the binary; parse at startup. No rule files are read from disk.
- Support **winapp2.ini** as an opt-in rule source (Settings → *Community cleaners*, off by default), mapped onto the same rule model, in a later change.

## Consequences

- Users can't inject rules by dropping files; updating rules requires a release.
- Upstream rule changes arrive through a reviewed sync (script + snapshot diff).
- winapp2.ini is downloaded data, so its parser treats it as untrusted: no command execution, same path safety as CleanerML.
- Update (winapp2-download change): winapp2.ini is never bundled (CC BY-SA 4.0, frequent upstream releases). It is downloaded only when asked (`flushr community update`, later the Settings screen), over HTTPS, capped at 16 MiB, and stores replace the previous copy only when the new text parses as winapp2 with at least one source. The stored copy lives in the per-user app data folder; turning the setting off keeps it.
