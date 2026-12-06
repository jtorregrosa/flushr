## Why

conda keeps every package it downloads in its package cache (`pkgs`): the archive, the extracted folder and an index cache. It hard-links extracted files into environments, so the logical size overstates what deleting the cache frees. `hard-link-sizes` (#61) left conda out because it was not installed on the owner's machine. Miniforge is now installed there for this check: a fresh install with one test environment holds 107 MiB of archives and 500 MiB of extracted packages, of which only 63 MiB has no other link. Issue #82. Not in BleachBit: said here and in the rule file.

## What Changes

- New flushr-authored `conda` source (Developer tools) whose `pkgs` option empties the package cache of per-user Miniforge, Miniconda and Anaconda installs (`%UserProfile%\miniforge3`, `miniconda3`, `anaconda3`) and conda's user cache folders (`%UserProfile%\.conda\pkgs`, `%LocalAppData%\conda\conda\pkgs`). It is skipped while `conda.exe` or `mamba.exe` runs.
- Sizes use the hard-link-aware measurement from `hard-link-sizes`: with the NTFS index, linked files count only when all their links are in the cache.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `cleaner-rules`: the conda cleaner ships.

## Impact

- One rule file, a catalog row, rule counts and the shipped-rules snapshot. No code changes. Bindings unchanged.
- Tests: a scan of the rule against a temporary tree (cache yielded, environments and the base install kept). Checked by hand against a throwaway environment in a temporary folder: after its cache is deleted, Python and its native modules still load, `conda list` works, and a new install downloads again.
