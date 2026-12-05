## 1. Updater in the app

- [ ] 1.1 Generate the minisign key pair; public key and endpoint in `tauri.conf.json`, `createUpdaterArtifacts`, private key in the repository secret
- [ ] 1.2 `flushr-app`: updater plugin, `update` module (check with channel, `UpdateInfo`), `Update` notice kind in the view model, `install_update` command, startup check; unit tests; regenerate bindings
- [ ] 1.3 UI: notice action by kind, demo API `?demo=update`, tests

## 2. Release pipeline

- [ ] 2.1 `.github/workflows/release.yml`: tag build, checksums, SBOM, `latest.json`, draft release, beta channel upload; `workflow_dispatch` dry run
- [ ] 2.2 ADR 0009 and `docs/releasing.md`; README install note

## 3. Wrap-up

- [ ] 3.1 `pwsh scripts/ci.ps1` green
- [ ] 3.2 PR
