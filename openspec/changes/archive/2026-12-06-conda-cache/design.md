## Context

conda's package cache lives in `<install>\pkgs` and, when that is not writable, in `%UserProfile%\.conda\pkgs` or `%LocalAppData%\conda\conda\pkgs`. Environments link extracted files from it (hard links on Windows by default) and keep their own `conda-meta` records, so they do not need the cache to run or to be managed.

## Goals / Non-Goals

**Goals:**
- Reclaim conda's package cache with honest sizes.

**Non-Goals:**
- Reading `pkgs_dirs`, `.condarc` or `CONDA_PKGS_DIRS` (no developer rule reads tool configuration).
- All-users installs under `ProgramData`: their cache serves every user.
- Environments (`envs`) and the base install: never touched.

## Decisions

- **A delete rule, not `conda clean`.** `conda clean --all` is safe but keeps every package an environment uses, and running it would start a Python process at each scan to estimate the gain (about 1.2 s here). A delete rule needs no process, and `hard-link-sizes` already makes the shown size match what is freed. Checked against a throwaway environment: after its cache is deleted, it still runs (`sqlite3` and `ssl` load), `conda list` works, and `conda install six` downloads and links normally.
- **One option.** Archives, extracted packages and the index cache go together, like the pnpm store and the Bun cache.
- **Running detectors** `conda.exe` and `mamba.exe`: a flush must not empty the cache while a transaction is linking from it.

## Risks / Trade-offs

- [Environments made with `always_softlink`] would point into the cache and break. That setting is off by default and rarely works on Windows (symlinks need Developer Mode); the warning says environments keep working, which holds for the default.
- [Without the index sizes overstate] → as for pnpm and Bun; release builds use the index.
