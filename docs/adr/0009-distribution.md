# 0009. Distribution: draft releases, signed updates, unsigned installer for 0.1.0

- Status: Accepted
- Date: 2026-12-05

## Context

flushr needs an installer people can download, a way to check what they downloaded, and a way to learn about newer versions. Two different signatures are involved and are easy to confuse:

- **Authenticode** signs the `.exe`; Windows SmartScreen and antivirus read it. It needs a code-signing certificate (annual cost) or an Azure Trusted Signing account (monthly cost, identity validation).
- **Tauri updater signatures** (minisign) prove that an update comes from whoever holds the private key. They are free.

## Decision

- Releases are built by a workflow from a `v*` tag and are created as **drafts**. A person reviews and publishes them.
- The updater is signed with a minisign key pair. The public key is compiled into release builds through `FLUSHR_UPDATER_PUBKEY` (a repository variable); the private key exists only as the `TAURI_SIGNING_PRIVATE_KEY` secret and in the owner's backup. A build without the public key has no updater, which is what development builds are.
- The updater checks once at start and only when *Check for updates* is on; it never downloads before the owner presses *Install and restart*.
- Installers are **not Authenticode-signed for 0.1.0**. SmartScreen will warn on first run, and the README says why. When the owner decides to pay for signing, Azure Trusted Signing is the preferred route (no hardware token, works from CI); the workflow gets a signing step before the checksums are computed and this record is superseded.
- Every release carries `SHA256SUMS.txt` and a CycloneDX SBOM.

## Consequences

- Nobody pays for anything to cut a release; the cost decision stays with the owner.
- Updates are tamper-evident from the first release even though the installer is unsigned.
- Losing the private key means existing installs can never update again: a new key and a manual reinstall. The key is backed up outside the repository.
- The updater endpoint lives on GitHub Releases, which is only reachable without credentials once the repository is public.
