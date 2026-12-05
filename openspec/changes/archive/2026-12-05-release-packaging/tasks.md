## 1. Updater in the app

- [x] 1.1 Updater key setup documented (the owner generates the pair; public key via `FLUSHR_UPDATER_PUBKEY`, private key as a secret); `createUpdaterArtifacts` is passed by the release workflow
- [x] 1.2 `flushr-app`: updater plugin, `update` module (check with channel, `UpdateInfo`), `Update` notice kind in the view model, `install_update` command, startup check; unit tests; regenerate bindings
- [x] 1.3 UI: notice action by kind, demo API `?demo=update`, tests

## 2. Release pipeline

- [x] 2.1 `.github/workflows/release.yml`: tag build, checksums, SBOM, `latest.json`, draft release, beta channel upload; `workflow_dispatch` dry run
- [x] 2.2 ADR 0009 and `docs/releasing.md`; README install note

## 3. Wrap-up

- [x] 3.1 `pwsh scripts/ci.ps1` green
- [x] 3.2 PR


