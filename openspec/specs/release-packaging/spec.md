# release-packaging Specification

## Purpose
Releases are built from a tag by a workflow that attaches the installer, its integrity files and the update manifest to a draft release, and the app can tell its owner that a newer version exists without installing anything on its own.

## Requirements

### Requirement: A tag builds a draft release with integrity files
A tag matching `v*` SHALL build the per-user Windows installer and create a draft GitHub Release holding the installer, its updater signature, `SHA256SUMS.txt`, a CycloneDX SBOM and the updater manifest `latest.json`. The release SHALL stay a draft until the owner publishes it. A tag with a pre-release suffix SHALL create a pre-release and also update the rolling `beta` manifest.

#### Scenario: Stable tag
- **WHEN** the tag `v0.1.0` is pushed
- **THEN** a draft release `v0.1.0` exists with the installer, signature, checksums, SBOM and `latest.json`

#### Scenario: Beta tag
- **WHEN** the tag `v0.2.0-beta.1` is pushed
- **THEN** the release is a draft pre-release and the `beta` manifest points to it

### Requirement: Updates are signed and checked against the owner's key
The updater SHALL accept only artifacts signed with the private key whose public half is compiled into the release build. The private key SHALL exist only as a repository secret.

#### Scenario: Unsigned artifact
- **WHEN** an update artifact has no valid signature
- **THEN** the app refuses to install it

### Requirement: The app checks for updates only when allowed and installs only on request
When *Check for updates* is on, the app SHALL check once at start, on the beta channel when *Include beta releases* is on and on the stable channel otherwise. When it is off the app SHALL not contact the update server. A failed check SHALL show nothing. A newer version SHALL appear as an *Update* notice with *Install and restart*, and nothing SHALL be downloaded before that action.

#### Scenario: Newer version
- **WHEN** the check finds version 0.2.0 while 0.1.0 runs
- **THEN** the Clean view shows the notice *flushr 0.2.0 is available.* with the action *Install and restart*

#### Scenario: Checks off
- **WHEN** *Check for updates* is off
- **THEN** no request is made and no notice appears

#### Scenario: Offline
- **WHEN** the update server cannot be reached
- **THEN** the app shows no notice and no error
