# flushr

Measure what can go, show the receipt, let it go.

flushr is a fast desktop disk cleaner written in Rust. It scans automatically, shows reclaimable space as a receipt you can edit, and deletes only what you put on it. It reclaims space; it does not do secure deletion (no shredding, no free-space wiping).

It builds on what BleachBit learned (cleaner rules, exceptions, edge cases) but has a new interface.

- Design system and screens: [docs/design/DESIGN.md](docs/design/DESIGN.md)
- Status: design phase; the Rust implementation has not started.
