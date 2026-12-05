## Why

flushr builds and runs, but there is no way to hand it to anyone: no tagged release, no checksums, no way to learn that a newer version exists (issue #14). The installer is already configured (NSIS, per user); what is missing is the release pipeline and the update path the *Check for updates* and *Include beta releases* settings promise.

## What Changes

- A release workflow that runs on a `v*` tag: builds the NSIS installer on Windows, writes `SHA256SUMS.txt`, a CycloneDX SBOM and the updater manifest `latest.json`, and creates a **draft** GitHub Release with those files. Nothing is published until the owner publishes the draft.
- Updater artifacts: `bundle.createUpdaterArtifacts`, the updater plugin with a minisign public key (compiled in from `FLUSHR_UPDATER_PUBKEY`) and a GitHub Releases endpoint; the private key lives only in the `TAURI_SIGNING_PRIVATE_KEY` repository secret. The owner generates the pair once (`docs/releasing.md`).
- The app checks for an update at start when *Check for updates* is on (the *beta* channel when *Include beta releases* is on). A newer version shows as an *Update* notice with *Install and restart*; nothing is downloaded until the owner asks.
- ADR 0009 records the distribution decisions: unsigned installer for 0.1.0 and the options for signing it, the updater key, and draft releases.
- `docs/releasing.md`: how to cut a release.

Out of scope: buying or configuring a code-signing certificate (cost and account decision for the owner), publishing a release, MSI or Microsoft Store packaging, delta updates.

## Capabilities

### New Capabilities

- `release-packaging`: the release pipeline and the in-app update check.

### Modified Capabilities

- none (the update notice reuses the existing notice row)

## Impact

- `flushr-app`: `tauri-plugin-updater`, `check_update` at start and `install_update` command, `Update` notice kind, bindings.
- Release workflow passes `createUpdaterArtifacts`; no change to `tauri.conf.json`.
- `.github/workflows/release.yml`, `docs/releasing.md`, `docs/adr/0009-distribution.md`.
- `ui`: notice action dispatch, demo API `?demo=update`, tests.
