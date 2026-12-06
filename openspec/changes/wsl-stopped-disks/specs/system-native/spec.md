## MODIFIED Requirements

### Requirement: Native operations run only when supplied
The flush engine SHALL run a planned native item through native operations supplied by the caller. Without them the item SHALL be skipped as not available. A native operation SHALL NOT show any user interface or play a sound. A native operation MAY report the bytes it freed; the flush report SHALL then count that figure instead of the planned bytes. A native operation MAY report parts it left alone, each with its path and reason; each SHALL appear as a skipped item of the option, and an operation that left every part alone SHALL NOT count as a removed or modified item. Dry run SHALL NOT run native operations; it SHALL ask them for a read-only preview, which reports the parts that would be left alone and changes nothing, and SHALL count the planned bytes.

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

#### Scenario: Some parts left alone
- **WHEN** the operation compacts one disk, frees 1,000 bytes and reports another disk as in use
- **THEN** the option reports 1,000 bytes freed, 1 deleted and 1 skipped item naming that disk as in use

#### Scenario: Every part left alone
- **WHEN** the operation reports its only disk as in use and did nothing else
- **THEN** the option reports 0 deleted and 1 skipped item naming that disk

#### Scenario: Dry run preview
- **WHEN** a dry run plans a native item whose preview reports one disk in use
- **THEN** the native operation is not run, and the option counts the planned bytes and lists the disk as skipped

### Requirement: Virtual disks are compacted through the Virtual Disk API
The native commands `flushr.vhdx.docker` and `flushr.vhdx.wsl` SHALL compact, respectively, Docker Desktop's disks and the disks of the signed-in user's other WSL 2 distributions. Docker's disks SHALL be `%LocalAppData%\Docker\wsl\disk\docker_data.vhdx`, the older `wsl\data\ext4.vhdx`, and the disk of any `Lxss` entry named `docker-desktop` or `docker-desktop-data`. WSL disks SHALL be the disk of every other `Lxss` entry with `Version` 2 (`BasePath` plus `VhdFileName`, default `ext4.vhdx`). Only existing `.vhdx` files count, and none is counted twice.

Each disk SHALL be checked right before it is compacted: a disk that another process holds open (a read-only open that shares only reading fails with a sharing or lock violation) SHALL be left alone and reported as skipped, in use. While `Docker Desktop.exe` or `com.docker.backend.exe` runs, every Docker disk SHALL be left alone and reported as skipped, in use. A free disk SHALL be opened detached with metadata-operation access and compacted without attaching or mounting it; a sharing or lock violation from that open SHALL also be reported as in use. No program SHALL be started, and no virtual machine, distribution or Docker SHALL be started or stopped.

The probe SHALL list one 0-byte item when the command has at least one disk and nothing otherwise. Running the command SHALL try every disk, report the drop in file size of the compacted disks as freed, report the skipped disks, and fail with the first error and its path when a free disk cannot be compacted. The preview SHALL report the disks that would be skipped, without opening any disk through the Virtual Disk API.

#### Scenario: One distribution running, another stopped
- **WHEN** two WSL disks exist, another process holds the first open, and the command runs
- **THEN** the first is reported as skipped in use and not modified, and the second is compacted

#### Scenario: Disk still attached
- **WHEN** a WSL disk is held by the running virtual machine, or opening it through the Virtual Disk API fails with a sharing violation
- **THEN** the disk is not modified and is reported as skipped in use, naming the disk, not as a failure

#### Scenario: Docker Desktop running
- **WHEN** `Docker Desktop.exe` runs and `flushr.vhdx.docker` runs
- **THEN** every Docker disk is reported as skipped in use and none is opened

#### Scenario: Docker's own distribution
- **WHEN** the `Lxss` entry `docker-desktop` has its disk under `%LocalAppData%\Docker\wsl\main`
- **THEN** that disk is one of Docker's disks and not one of the WSL disks

#### Scenario: Dry run on a busy machine
- **WHEN** a dry run selects `virtual_disks/wsl_disks` while a distribution's disk is attached
- **THEN** that disk is listed as skipped in use and no disk is opened or changed

#### Scenario: Throwaway disk
- **WHEN** a new dynamic VHDX in a temporary folder is compacted
- **THEN** the call succeeds and the file still exists

#### Scenario: Not a disk
- **WHEN** a file named `fake.vhdx` that is not a virtual disk is compacted
- **THEN** the call fails and the file's content is unchanged
