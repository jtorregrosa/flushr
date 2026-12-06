## 1. Native operations report skipped parts

- [x] 1.1 Add `NativeRun { acted, freed, skipped }` to `flushr-clean::native`; `NativeOps::run` returns it and gains `preview` (default: acted, nothing measured or skipped)
- [x] 1.2 Executor: count `acted` runs as deleted, add each skipped part as a skip note, call `preview` in dry run
- [x] 1.3 Update the other native operations (`SystemNative`, Docker prune) and the test fakes; tests for some, all and preview skips

## 2. Virtual disks checked one by one

- [x] 2.1 Docker disks include the `docker-desktop` and `docker-desktop-data` distributions' disks; WSL disks exclude them
- [x] 2.2 In-use check: read-only open sharing only reading; sharing or lock violation means in use
- [x] 2.3 Docker guard: every Docker disk in use while `Docker Desktop.exe` or `com.docker.backend.exe` runs
- [x] 2.4 `compact` and `preview` return `NativeRun`; a sharing violation from `OpenVirtualDisk` is a skip
- [x] 2.5 Tests with throwaway VHDX files in temp folders, one held open by the test

## 3. Rules and docs

- [x] 3.1 Remove the running detectors from `virtual_disks.xml` and update its header comment; update snapshots
- [x] 3.2 DESIGN.md §7: the source skips only the disks in use

## 4. Verify

- [x] 4.1 `pwsh scripts/ci.ps1` green
- [x] 4.2 On the owner's machine: scan and `flushr flush --dry-run --option virtual_disks/wsl_disks` only
