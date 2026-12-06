## Why

Since `mft-index`, an elevated scan reads the file records of C: before any option starts. On the owner's machine that takes about two seconds and sends no progress, so the Clean view sits on *Measuring what can go…* with zero options done and the scan looks stuck.

## What Changes

- The scanner reports when it starts indexing a volume (`ScanEvent::VolumeIndexing`), next to the existing `VolumeIndexed`.
- Options that walk no folder (file, glob, registry and native searches only) scan while the index builds, instead of waiting for it. Options with walk roots and deep options still wait.
- The Clean view names the volume being indexed in the hero sentence and the status line while no option is being read.

## Capabilities

### Modified Capabilities

- `scan-engine`: indexing start event; options that walk nothing do not wait for the index.
- `clean-view`: progress while a volume is indexed.

## Impact

- `flushr-scan`: `model.rs` (event), `index.rs` (start callback), `scanner.rs` (overlap).
- `flushr-app`: `scan.rs` (`ScanUpdate`), `state.rs` (live counts), `view.rs` (sentence and status).
- No IPC type changes; `bindings.ts` is unchanged.
