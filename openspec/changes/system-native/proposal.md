## Why

The System source ships only the file-based options BleachBit expresses in Python (`tmp`, `windows_tmp`, `logs`, `memory_dump`, `prefetch`, `muicache`). The most visible System options — Recycle Bin, DNS cache, clipboard and Windows Update leftovers — are missing, and the `settings` change stores `cleaning.custom_locations` and `cleaning.expert` without anything reading them (issue #21).

## What Changes

- Three flushr-only commands for the authored `system.xml`: `flushr.recycle_bin`, `flushr.dns_cache` and `flushr.clipboard`. They take no path; the scanner reports one item per command through a pluggable *native probe*, and the flush engine runs them through a pluggable *native operations* object. The Windows implementations live in `flushr-clean`'s OS layer (the only crate allowed `unsafe`).
- New System options `recycle_bin`, `dns_cache`, `clipboard` (native) and `updates` (Windows Update download cache, file based, admin, with a warning).
- Catalog entries: Recycle Bin and clipboard are IRREVERSIBLE (danger / caution) so they are off by default; Windows Update leftovers IRREVERSIBLE caution, admin; DNS cache has no risk tag.
- *Custom* source: when `cleaning.custom_locations` is not empty a `custom` cleaner (System group) is built at run time with option `locations`; it deletes files that are listed and the contents of listed folders, never the folder itself. Off by default (IRREVERSIBLE caution).
- Expert mode: with `cleaning.expert` on, expert-only sources (deep scan) can be selected from the CLI and the deep scan walks the user profile; with it off they are rejected.
- The engine never runs a native operation unless the caller supplies one: library default is "not available", so tests can never empty the real Recycle Bin.

## Capabilities

### New Capabilities
- `system-native`: native System operations, Custom locations source, Expert mode consumption.

### Modified Capabilities
- `cleaner-rules`: the authored System cleaner lists the new options.
- `flush-engine`: native commands are no longer skipped as unavailable when an implementation is supplied.

## Impact

- `flushr-core` (new action kind, custom cleaner builder, catalog entries), `flushr-cleanerml` (`system.xml`, snapshot), `flushr-scan` (native items, probe), `flushr-clean` (native operations, Windows OS layer: `SHQueryRecycleBinW`, `SHEmptyRecycleBinW`, `DnsFlushResolverCache`, clipboard), `flushr-cli` (`scan`/`flush`/`catalog` read settings).
- New `windows-sys` features for the clipboard and dynamic loading (`Win32_System_DataExchange`, `Win32_System_LibraryLoader`); `DnsFlushResolverCache` is undocumented, so it is loaded dynamically from `dnsapi.dll`.
- Real native operations are only exercised in Windows Sandbox.
