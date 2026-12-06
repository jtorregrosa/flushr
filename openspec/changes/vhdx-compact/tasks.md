## 1. Engine

- [x] 1.1 `NativeCommand::DockerDisk` and `NativeCommand::WslDisks`
- [x] 1.2 `crates/flushr-clean/src/os/vhdx.rs`: find the disks, compact through the Virtual Disk API, measure the file-size drop; unit tests and a throwaway-disk test in a temp folder
- [x] 1.3 `NativeOps::run` returns measured freed bytes; the executor uses them; fakes and a flush test updated

## 2. Rules and catalog

- [x] 2.1 `rules/virtual_disks.xml` with running detectors; embedded count, cleaner bound and snapshot
- [x] 2.2 Catalog row `[virtual_disks]`, both options `SLOW`

## 3. Docs and checks

- [x] 3.1 DESIGN.md §7
- [x] 3.2 Owner's machine: scan and dry run only (`flushr flush --dry-run --option virtual_disks/wsl_disks`)
- [x] 3.3 `pwsh scripts/ci.ps1` green
