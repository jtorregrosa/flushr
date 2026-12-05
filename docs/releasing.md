# Releasing

Releases are built by `.github/workflows/release.yml` and created as drafts. See [ADR 0009](adr/0009-distribution.md) for why.

## One-time setup

1. Generate the updater key pair (free; it is not a code-signing certificate):

   ```powershell
   pnpm --filter flushr-ui tauri signer generate -w "$env:USERPROFILE\.tauri\flushr.key"
   ```

   Keep the private key file somewhere safe outside the repository. Losing it means installed copies can never update again.

2. In the GitHub repository settings add:
   - secret `TAURI_SIGNING_PRIVATE_KEY`: the content of the private key file;
   - secret `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`: the password you chose (empty is fine);
   - variable `FLUSHR_UPDATER_PUBKEY`: the content of the `.pub` file (the public key).

Without them the workflow still builds the installer, but with no updater artifacts and no in-app updates.

## Cutting a release

1. Set the version in `Cargo.toml` (`[workspace.package] version`), run `pwsh scripts/ci.ps1`, merge to `main`.
2. Optional dry run: run the *Release* workflow by hand (*Run workflow*). It builds and keeps the files as a workflow artifact; nothing is created.
3. Tag and push: `git tag v0.1.0 && git push origin v0.1.0`. The tag must equal `v` plus the crate version or the workflow stops.
4. The workflow creates a **draft** release with the installer, its `.sig`, `latest.json`, `SHA256SUMS.txt` and the SBOM. Check the notes and the files, then publish it by hand.

A tag with a suffix (`v0.2.0-beta.1`) becomes a pre-release and also updates the rolling `beta` release that the app reads when *Include beta releases* is on.

## Signing the installer

0.1.0 is not Authenticode-signed (SmartScreen warns on first run). To change that, buy a certificate or open an Azure Trusted Signing account, add a signing step to the workflow before the checksums, and supersede ADR 0009.
