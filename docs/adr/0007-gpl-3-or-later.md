# 0007. GPL-3.0-or-later

- Status: Accepted
- Date: 2026-12-04

## Context

flushr embeds BleachBit's CleanerML files, which are GPL-3.0-or-later.

## Decision

License flushr as **GPL-3.0-or-later**. `cargo deny` allows only GPL-compatible licenses for dependencies.

## Consequences

- Embedding the rules is straightforward and the BleachBit credit stays in the README.
- Dependencies under GPL-incompatible licenses (e.g. some with advertising clauses, SSPL) are rejected in CI.
