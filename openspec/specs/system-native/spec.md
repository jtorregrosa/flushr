# system-native Specification

## Purpose
Native System operations that CleanerML cannot express (Recycle Bin, DNS cache, clipboard), the Windows Update download cache, the *Custom* locations source, the user-profile root of deep searches, and Docker objects reached through the Docker Engine API.

## Requirements

### Requirement: Native commands are flushr-only actions
The rule loader SHALL accept the flushr-only commands `flushr.recycle_bin`, `flushr.dns_cache` and `flushr.clipboard` as native actions that take no `search` and no `path`. Native commands SHALL NOT be accepted with a `search` or `path` attribute.

#### Scenario: Native action in the System cleaner
- **WHEN** the embedded rules are loaded
- **THEN** option `system/recycle_bin` contains one native action for the Recycle Bin

#### Scenario: Native command with a path
- **WHEN** an action has `command="flushr.clipboard"` and a `path` attribute
- **THEN** its option is dropped and reported as an invalid attribute

### Requirement: Native items come from a probe
The scanner SHALL report native actions through a native probe supplied by the caller. The Recycle Bin item SHALL carry the bytes the Recycle Bin holds and SHALL be absent when it is empty; the DNS cache and clipboard items SHALL carry 0 bytes. Without a probe the scanner SHALL report no native items. A probe failure SHALL be reported as a scan issue.

#### Scenario: Recycle Bin with content
- **WHEN** the probe reports 3 items totalling 5,000 bytes in the Recycle Bin
- **THEN** option `system/recycle_bin` has one native item of 5,000 bytes that counts towards reclaimable bytes

#### Scenario: Empty Recycle Bin
- **WHEN** the probe reports an empty Recycle Bin
- **THEN** option `system/recycle_bin` has no items

#### Scenario: No probe
- **WHEN** a scan runs without a native probe
- **THEN** native options have no items and no issues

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

### Requirement: System lists Windows Update leftovers
The System cleaner SHALL offer option `updates` that deletes the contents of `%WinDir%\SoftwareDistribution\Download`, carries the warning that it may prevent uninstalling some updates, and is marked as needing administrator rights.

#### Scenario: Update cache contents
- **WHEN** the update download folder contains files
- **THEN** option `system/updates` lists them and never the folder itself

### Requirement: New System options are off by default
The catalog SHALL tag `recycle_bin` IRREVERSIBLE danger, `clipboard` IRREVERSIBLE caution and `updates` IRREVERSIBLE caution with administrator rights; `dns_cache` SHALL have no risk tag. Default selection rules are unchanged.

#### Scenario: Defaults of the native options
- **WHEN** the catalog is built
- **THEN** `system/dns_cache` is on by default and `recycle_bin`, `clipboard` and `updates` are off

### Requirement: Custom locations become a source
When `cleaning.custom_locations` is not empty, a `custom` source labelled `Custom` in the System group SHALL be added with option `locations` tagged IRREVERSIBLE caution, off by default. It SHALL list each listed file and the contents of each listed folder, never the folder itself, and SHALL follow every flush safety rule. Locations containing `%` or `$$` SHALL be ignored.

#### Scenario: Folder location
- **WHEN** custom locations contain `C:\Logs` and it holds `a.log` and `old\b.log`
- **THEN** option `custom/locations` lists both files and folder `old`, and not `C:\Logs`

#### Scenario: No custom locations
- **WHEN** custom locations are empty
- **THEN** no `custom` source exists and the catalog reports no issue

#### Scenario: Protected location
- **WHEN** a custom location is the user's Documents folder
- **THEN** the flush refuses its items as protected

### Requirement: Deep searches cover the user profile
The app and the command line SHALL pass the user profile folder as the deep-search root of every scan. No setting SHALL turn deep searches off; leaving a deep option off leaves it out of the scan.

#### Scenario: Default dry run
- **WHEN** `flushr flush --dry-run --cleaner leftovers` runs
- **THEN** the leftover patterns are searched under the user profile and the report is printed

#### Scenario: Retired deep scan
- **WHEN** `flushr flush --dry-run --cleaner deepscan` runs
- **THEN** it exits with code 2 and names `deepscan` as an unknown cleaner

### Requirement: Docker objects are measured through the Docker Engine API
The native commands `flushr.docker.build_cache`, `flushr.docker.dangling_images`, `flushr.docker.unused_images`, `flushr.docker.anonymous_volumes` and `flushr.docker.stopped_containers` SHALL be measured with one `GET /v1.44/system/df` request to Docker Desktop's engine pipe per scan, without starting any program. Build cache SHALL count records neither in use nor shared; dangling images SHALL count untagged images no container uses; unused images SHALL count tagged images no container uses; both image counts SHALL use each image's size minus its shared size. Anonymous volumes SHALL count volumes labelled `com.docker.volume.anonymous` that no container references. Stopped containers SHALL count the writable-layer size of containers in state `created`, `exited` or `dead`, never `running`, `paused` or `restarting`. A command with nothing to free SHALL find nothing. When the engine pipe is missing and Docker Desktop is installed, the probe SHALL fail with `Docker Desktop is not running`; when Docker Desktop is not installed it SHALL find nothing. When Docker Desktop runs with its engine stopped (its pipe answers HTTP 500 with an empty body), the probe and the prune SHALL fail with `Docker Desktop's engine is stopped`; a 500 that carries the engine's message SHALL keep that message.

#### Scenario: Measured engine
- **GIVEN** the engine reports an unused tagged image of 1000 bytes sharing 400, a named volume of 4096 bytes with no reference, and an unshared build cache record of 700 bytes not in use
- **WHEN** the Docker commands are probed
- **THEN** unused images measure 600 bytes, build cache 700 bytes, and anonymous volumes nothing

#### Scenario: Engine stopped
- **WHEN** Docker Desktop is installed, its engine is not running, and `flushr scan --cleaner docker_engine` runs
- **THEN** the report has no items and four issues reading `Docker Desktop is not running`

#### Scenario: Docker not installed
- **WHEN** Docker Desktop is not installed and the shipped rules are scanned
- **THEN** the Docker commands find nothing and raise no issue

#### Scenario: Stopped containers
- **GIVEN** the engine reports an exited container of 120 bytes, a running one of 9000 and a paused one of 500
- **WHEN** the stopped-containers command is probed
- **THEN** it measures 120 bytes

#### Scenario: Engine stopped, app running
- **WHEN** Docker Desktop runs, its engine is stopped, and `flushr scan --cleaner docker_engine` runs
- **THEN** the report has no items and its issues read `Docker Desktop's engine is stopped`

### Requirement: Docker objects are pruned through the Docker Engine API
Running a Docker native command SHALL send one fixed request: `POST /v1.44/build/prune?all=true`, `POST /v1.44/images/prune` with filter `dangling=true` or `dangling=false`, `POST /v1.44/volumes/prune` with no filter, so named volumes are never pruned, or `POST /v1.44/containers/prune` with no filter. Each request SHALL time out. An engine error SHALL fail the item with the engine's message. A successful prune SHALL report the engine's `SpaceReclaimed` as the bytes freed; an answer without it SHALL leave the planned bytes. flushr SHALL NOT start, stop or restart Docker.

#### Scenario: Prune refused
- **WHEN** the engine answers a build cache prune with status 409 and message `a prune operation is already running`
- **THEN** the item fails with `Docker: a prune operation is already running`

#### Scenario: Volumes stay named
- **WHEN** anonymous volumes are pruned
- **THEN** the request is `POST /v1.44/volumes/prune` without the `all` filter

#### Scenario: Measured prune
- **WHEN** a planned unused-images item of 600 bytes is pruned and the engine answers with `SpaceReclaimed` 123456
- **THEN** the option reports 123,456 bytes freed

#### Scenario: Answer without a figure
- **WHEN** the engine answers a prune with a body that has no `SpaceReclaimed`
- **THEN** the option reports the planned bytes as freed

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

### Requirement: Other tools' programs run as the signed-in user
A native command that runs another tool's program SHALL start it from an absolute path found at a fixed location, with fixed arguments passed as an array, without a shell, a window or input, and with a timeout after which flushr ends the process and fails the item. When flushr runs elevated, the program SHALL run with the desktop shell's token and that user's environment, never with flushr's elevated token; when flushr is not elevated, it SHALL start the program directly. An exit code other than 0 SHALL fail the item with `<tool> exited with code <n>`.

#### Scenario: Program fails
- **WHEN** the program exits with code 2
- **THEN** the item fails with `uv exited with code 2`

#### Scenario: Program hangs
- **WHEN** the program does not finish within its timeout
- **THEN** flushr ends it and the item fails with `uv did not finish in time and was stopped`

#### Scenario: Elevated flushr
- **WHEN** flushr runs elevated and runs a program
- **THEN** the program runs unelevated as the user who owns the desktop shell

### Requirement: uv prunes its own cache
The native command `flushr.uv.cache_prune` SHALL run `uv.exe cache prune`, with `uv.exe` found in `%UserProfile%\.local\bin` or `%UserProfile%\.cargo\bin` and never through `PATH`. The probe SHALL list one 0-byte item when uv and `%LocalAppData%\uv\cache` both exist and nothing otherwise. Running the command SHALL report as freed the drop, across the prune, in the bytes of cache files that have no other hard link. A dry run SHALL NOT run uv.

#### Scenario: Linked file
- **GIVEN** the cache holds an unused 1,000-byte file and a 300-byte file an environment also links
- **WHEN** a prune removes the unused file
- **THEN** the option reports 1,000 bytes freed

#### Scenario: uv not installed
- **WHEN** no `uv.exe` exists in those folders
- **THEN** the probe finds nothing and no item is listed
