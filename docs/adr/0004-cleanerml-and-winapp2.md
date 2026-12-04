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
