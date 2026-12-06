## MODIFIED Requirements

### Requirement: Native operations run only when supplied
The flush engine SHALL run a planned native item through native operations supplied by the caller. Without them the item SHALL be skipped as not available. A native operation SHALL NOT show any user interface or play a sound. Dry run SHALL NOT call native operations and SHALL count the planned bytes. A native operation MAY report the bytes it freed; the flush report SHALL then count that figure instead of the planned bytes.

#### Scenario: Library default
- **WHEN** a plan contains `system/recycle_bin` and the flusher has no native operations
- **THEN** the item is skipped as not available

#### Scenario: Emptying the Recycle Bin
- **WHEN** native operations are supplied and the plan contains a 5,000-byte Recycle Bin item
- **THEN** the Recycle Bin is emptied and the option reports 5,000 bytes freed and 1 deleted

#### Scenario: Native failure
- **WHEN** the native operation reports an error
- **THEN** the item fails with the error message and the other items still run

#### Scenario: Measured gain
- **WHEN** a planned WSL disk item of 0 bytes is run and the operation reports 123,456 bytes freed
- **THEN** the option reports 123,456 bytes freed

## ADDED Requirements

### Requirement: Virtual disks are compacted through the Virtual Disk API
The native commands `flushr.vhdx.docker` and `flushr.vhdx.wsl` SHALL compact, respectively, Docker Desktop's data disk (`%LocalAppData%\Docker\wsl\disk\docker_data.vhdx`, or the older `wsl\data\ext4.vhdx`) and the disk of every WSL 2 distribution of the signed-in user (`Lxss` entries with `Version` 2: `BasePath` plus `VhdFileName`, default `ext4.vhdx`). Each disk SHALL be opened detached with metadata-operation access and compacted without attaching or mounting it, and without starting any program. The probe SHALL list one 0-byte item when the command has at least one existing `.vhdx` file and nothing otherwise. Running the command SHALL try every disk, report the drop in file size as freed, and fail with the first error and its path when a disk cannot be compacted.

#### Scenario: Disk still attached
- **WHEN** a WSL disk is held by the running virtual machine and the command runs
- **THEN** opening it fails, the disk is not modified, and the item fails naming the disk

#### Scenario: Throwaway disk
- **WHEN** a new dynamic VHDX in a temporary folder is compacted
- **THEN** the call succeeds and the file still exists

#### Scenario: Not a disk
- **WHEN** a file named `fake.vhdx` that is not a virtual disk is compacted
- **THEN** the call fails and the file's content is unchanged
