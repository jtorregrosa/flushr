# Spike: developer cleaners

**Status:** research only, 2026-12-06. Nothing here is built or decided. Each part below would go through its own OpenSpec change.

**Question:** what would it cost to add cleaners aimed at developers: Docker (images, volumes, build cache), shrinking the WSL2 and Docker disks, and the caches and build output of the most used languages (JavaScript/TypeScript, Python, Java/Kotlin, C#/.NET, Rust, Go, C/C++, PHP, Ruby, Dart)?

**Short answer:** it splits into three tiers with very different costs.

| Tier | What | Engine work | Cost | Space on the owner's machine |
|---|---|---|---|---|
| 1. Tool caches | npm, Yarn, Cargo, NuGet, pip, uv, Gradle, Maven, Go, Playwright, Composer, pub, … | New CleanerML file plus catalog rows; hard-link-aware sizes | **M** (one change) | ~31 GiB |
| 2. Project artifacts | `node_modules`, `target`, `bin`/`obj`, `.next`, `.angular`, `.venv`, `__pycache__`, `build`, … | New marker-based search, a "find folders by name" query on the MFT index, whole-folder deletion, recency | **L** (one or two changes) | ~106 GiB |
| 3. Docker and virtual disks | `docker … prune`, compacting `docker_data.vhdx` and WSL `ext4.vhdx` | Running external programs (no precedent), parameterised actions, an ADR | **L–XL** (two changes) | up to 113 GiB file; reclaimable share unknown |

Almost none of this exists upstream. Per the project rule, **every item below is a feature BleachBit does not have** unless the table in §2 says otherwise.

## 1. Measured on the owner's machine

Measured with read-only scripts. Nothing was deleted. Sizes are logical bytes, and hard links were not de-duplicated.

| Item | Size | Notes |
|---|---|---|
| Docker `docker_data.vhdx` | **113.4 GiB** | Engine was stopped, so `docker system df` could not say how much is in use |
| Rust `target/` (3 dirs) | **84.0 GiB** | 81.1 GiB is flushr's own `target/` |
| Android SDK / AVDs | 19.5 / 13.4 GiB | Installed SDKs and emulator images, not caches (out of scope, see §6) |
| `node_modules` (10 dirs, next to `package.json`) | 11.8 GiB | 6.9 GiB of it is Gradle `build/` of React Native modules (`node_modules/*/android/build`) |
| Maven `target/` (~60 dirs, next to `pom.xml`) | 6.9 GiB | Includes copies in `.claude/worktrees/*` and a `-bak1` checkout |
| Gradle `build/` outside `node_modules` (next to `build.gradle[.kts]`) | 3.0 GiB | 2.2 GiB in one Android app |
| Gradle `caches` | 10.7 GiB | 5.4 GiB is `build-cache-1` |
| npm cache | 6.8 GiB | npm never prunes it |
| WSL Ubuntu `ext4.vhdx` | 6.3 GiB | |
| uv cache | 3.5 GiB | Hard-linked into venvs: frees less than this |
| Playwright browsers | 2.4 GiB | Playwright removes stale versions itself |
| NuGet `packages` + `v3-cache` | 2.2 + 0.6 GiB | |
| rustup toolchains | 2.0 GiB | Installed compilers, not cache |
| VS Code `CachedExtensionVSIXs` | 1.4 GiB | Already in the upstream `vscode` cleaner |
| pnpm store + cache | 1.3 + 0.9 GiB | Store is hard-linked into every `node_modules` |
| Maven repository | 1.3 GiB | |
| Cargo registry | 1.1 GiB | Cargo has auto-GC since Rust 1.88 |
| pip cache | 0.8 GiB | |
| Gradle wrappers, JDKs, daemons; IntelliJ JDKs | 0.4, 0.5, 0.1; 0.4 GiB | |
| Python `.venv` (2), `__pycache__`, tool caches | 0.4 GiB | |
| JVM crash and diagnostic files (`hs_err_pid*`, `*.hprof`, `*.jfr`) | none | Searched the profile and `C:\Repositories`, depth 6 |

## 2. What exists upstream

| Item | BleachBit (vendored CleanerML) | winapp2.ini |
|---|---|---|
| Docker images, volumes, build cache; VHDX | No. `docker.xml` only covers Docker Desktop's Electron cache and logs | No |
| npm, pnpm, Yarn, Cargo, Go, Maven, `~/.nuget/packages` | No | No |
| NuGet `v3-cache` / `plugins-cache` | No | Yes |
| pip cache | No (`python.xml` only removes history) | Yes |
| Gradle caches | Yes, `android_studio.gradle_cache` (caches + daemon, "Dependencies will need to be downloaded on the next build.") | Logs only |
| `node_modules`, `.angular`, `venv`, `__pycache__` | Yes, as `deepscan` options: home folder only, regex on the path, slow, file by file | No |
| `target/`, `bin`/`obj`, `.next`, Vite/CRA caches | No | No |
| VS Code caches | Yes (`vscode.xml`, covers forks) | Minimal |
| Visual Studio, Composer | No | Yes |
| Modern JetBrains caches | No (Android Studio only) | Pre-2020 paths only |

The BleachBit `deepscan` options match by name only. They don't check for a `package.json` next to `node_modules`, and they leave empty folder trees behind (see §3).

## 3. How it fits flushr today

From the code (paths relative to the repo):

- **Own CleanerML.** `crates/flushr-cleanerml/build.rs` embeds `cleaners/` (upstream) and `rules/` (flushr's own; today only `rules/system.xml`). A `rules/devtools.xml` would be embedded with no new mechanism. Update the file count in `flushr-cleanerml/src/lib.rs` and the cleaner-rules snapshot.
- **Catalog.** Category `Dev` ("Developer tools") already exists in `crates/flushr-core/src/catalog/catalog.toml`. It holds `android_studio`, `docker`, `vscode`, `deepscan` (Expert) and others. Risk tags include `LOSES DOWNLOADS`, which was defined with Gradle, `node_modules` and virtualenvs as its examples.
- **Search kinds.** `file`, `glob`, `walk.*`, `deep`, with regex filters. Paths expand environment variables.
- **No marker search and no folder query.** No search kind can say "this folder only if `Cargo.toml` sits next to it".
  - The MFT index (`flushr-scan/src/index.rs`) only answers path queries (`list_below`, `resolve`). Its data is grouped by parent, so a "folders named X on this volume" query is cheap to add, but it does not exist yet.
  - Deep scan only lists **files** under `%USERPROFILE%`, Expert only, so it leaves empty trees.
  - Folders are removed only when empty (`execute.rs`).
- **Native commands take no parameters.** Today they are `flushr.recycle_bin`, `flushr.dns_cache`, `flushr.clipboard` and `win.shell.change.notify`. The plan identifies a native item by its command alone (`plan.rs`), and `Target` is `Path | Registry | Native{command}`.
  - **flushr never runs an external program** (`Command::new` appears only in tests). So `docker`, `wsl` and `diskpart` all need a new action shape and an ADR.
- **Running apps.** Declared per cleaner (`<running type="exe">`), detected with a process snapshot. The source is skipped with a notice and processes are never killed. This fits IDEs, Gradle daemons and Docker Desktop.
- **Read-only files.** Already cleared before deletion (`execute.rs`), which the Go module cache needs.
- **Gaps that touch every tier:**
  - **Hard links.** Sizes don't account for hard links: no file-ID de-duplication and no link-count check anywhere in the scan. pnpm, uv, conda and bun hard-link their caches into projects, so flushr would overstate what they free. *Update (`hard-link-sizes`, #61): the NTFS index now counts links; a linked file counts once, and only when all its links are in the option. uv prunes itself (`tool-cache-prune`); conda's package cache followed in `conda-cache`. Since `cross-option-links`, a file whose links are spread over several selected options (the pnpm store and the projects' `node_modules`) counts once on the receipt.*
  - **Elevation and the user profile.** flushr resolves paths from the elevated process's own environment. With an over-the-shoulder admin, `%USERPROFILE%` is the admin's profile. ADR 0010 mentions a notice for that case, but it is not implemented.

## 4. The tiers in detail

### Tier 1: tool caches (CleanerML), cost M

One `rules/devtools.xml` with fixed-path options, plus catalog rows. Each option needs its paths, `<running>` detectors, a risk tag and tests. Almost all carry **`LOSES DOWNLOADS`** (re-download or rebuild cost, no data loss), so they are off by default.

| Cleaner · option | Paths (defaults; env var that moves them) | Notes |
|---|---|---|
| npm · cache | `%LocalAppData%\npm-cache\_cacache` (npm `cache` config) | Self-healing; npm never prunes. Can't read `npm config`; covers the default and `npm_config_cache` |
| Yarn · cache | v1 `%LocalAppData%\Yarn\Cache`; Berry `~/.yarn/berry/cache` | **Never** a project's `.yarn/cache` (may be committed for zero-installs) |
| pnpm · store | `%LocalAppData%\pnpm\store` | Needs hard-link-aware sizing, and is only worth it after projects are cleaned. Prefer leaving it to `pnpm store prune` (tier 3 style). **Not in tier 1** *(shipped in `hard-link-sizes` as a delete rule with link-aware sizes)* |
| Cargo · registry, git | `~/.cargo/registry/{cache,src}`, `~/.cargo/git/{db,checkouts}` (`CARGO_HOME`) | **Never `bin/`** or `.crates*.json`. Low value: Cargo auto-GCs unused entries since 1.88 |
| NuGet · global packages, http cache | `~/.nuget/packages` (`NUGET_PACKAGES`), `%LocalAppData%\NuGet\v3-cache`, `plugins-cache` | VS must be closed; projects restore afterwards. The http cache is safe |
| pip · cache | `%LocalAppData%\pip\Cache` (`PIP_CACHE_DIR`) | winapp2 already has it |
| uv · cache | `%LocalAppData%\uv\cache` (`UV_CACHE_DIR`) | Venvs survive (hard links), but they share bytes with the cache, so sizes overstate the gain |
| Poetry · cache | `%LocalAppData%\pypoetry\Cache` excluding `virtualenvs\` | Poetry's venvs live inside the cache folder by default |
| conda · package cache | `<prefix>\pkgs` | Hard-linked into envs. `conda clean --all` is the safe route, so this is probably tier 3 |
| Gradle · build cache, wrappers, daemon logs | `~/.gradle/caches/build-cache-1`, `wrapper/dists`, `daemon/*/*.log` (`GRADLE_USER_HOME`) | Upstream already deletes all of `caches` + `daemon`. Gradle auto-cleans after 30 days, so the build cache is the real win. Detect `java.exe` running a Gradle daemon? (per-cleaner detectors can't see command lines) |
| Maven · repository | `~/.m2/repository` | Plain re-download |
| Go · build cache, module cache | `%LocalAppData%\go-build` (`GOCACHE`), `~/go/pkg/mod` (`GOMODCACHE`) | Module cache files are read-only, which is handled |
| Playwright / Puppeteer · browsers | `%LocalAppData%\ms-playwright`, `~/.cache/puppeteer` | Tests re-download browsers |
| JetBrains · caches, logs | `%LocalAppData%\JetBrains\<Product><Ver>\{caches,log}` | **Never** `%AppData%\JetBrains` (settings, plugins). IDE closed |
| Visual Studio · MEF cache | `%LocalAppData%\Microsoft\VisualStudio\*\ComponentModelCache` | VS closed. The installer package cache is admin-only and needs a re-download on repair, so leave it out |
| Composer, pub, Deno, Bun, vcpkg, Conan, Coursier | `%LocalAppData%\Composer`, `%LocalAppData%\Pub\Cache`, `%LocalAppData%\deno`, `~/.bun/install/cache`, `%LocalAppData%\vcpkg\archives`, `~/.conan2` non-critical folders, `%LocalAppData%\Coursier\Cache` | Cheap to add once the file exists; low value on this machine |
| Hugging Face / PyTorch hub | `~/.cache/huggingface/hub`, `~/.cache/torch/hub` | Models can be many GB to re-download. Tag `SLOW` or leave out |
| JVM diagnostics | `hs_err_pid*.log`, `replay_pid*.log`, `*.jfr`, `java_pid*.hprof` | Scattered in working directories. Needs a project-area search like tier 2; `.hprof` opt-in |

**Engine work in this tier:**
- **Hard-link-aware sizes.** When a scanned file has more than one link, count it once by file ID, and count it as reclaimable only if all its links are in the plan. The OS layer of `flushr-clean` must read the link count and file ID: `GetFileInformationByHandle` (`nNumberOfLinks`, `nFileIndex*`), and the MFT records already carry them. This is small, but it changes how `scan-engine` reports sizes, so it gets its own spec scenario.

**Cost:** one change. The file, about 15 cleaners, catalog rows, a running-app list and tests: S–M. Hard-link accounting: M.

### Tier 2: project artifacts, cost L

The big win, and the riskiest. A folder named `target`, `build`, `bin` or `vendor` is only junk next to the right marker.

| Artifact | Marker next to it (or inside) | Default |
|---|---|---|
| `node_modules` | `package.json` | off, `LOSES DOWNLOADS` |
| `.next/cache`, `.nuxt`, `.svelte-kit`, `.parcel-cache`, `.turbo` | `package.json` (`turbo.json` for `.turbo`) | on? (pure build caches) |
| `node_modules/.vite`, `node_modules/.cache` | inside a `node_modules` that qualifies | on? |
| `.angular/cache` | `angular.json` | on? (BleachBit removes all of `.angular`; `cache` is enough) |
| `target` (Rust) | `Cargo.toml`; usually also `target/CACHEDIR.TAG` | off, `LOSES DOWNLOADS` |
| `target` (Maven) | `pom.xml` | off |
| `bin`, `obj` (.NET) | `*.csproj` / `*.fsproj` / `*.vbproj`; `obj/project.assets.json` | off |
| `build`, `.gradle` (Gradle) | `build.gradle[.kts]` / `settings.gradle[.kts]` | off |
| `build`, `.dart_tool` (Flutter) | `pubspec.yaml` | off |
| CMake build dir (any name) | `CMakeCache.txt` inside | off |
| `.vs` (Visual Studio) | `*.sln` | off; VS closed |
| `__pycache__` | name is unique | on |
| `.pytest_cache`, `.mypy_cache`, `.ruff_cache`, `.tox`, `.nox` | name, or `CACHEDIR.TAG` inside | on? |
| `.venv`, `venv`, any name | `pyvenv.cfg` inside | off, opt-in (user must reinstall) |
| `vendor` (Composer, Bundler) | `composer.json`; `Gemfile` + `.bundle/config` | off; never Go's `vendor` (often committed) |
| `deps`, `_build` (Elixir) | `mix.exs` | off |
| Any folder with `CACHEDIR.TAG` | the tag's signature line | generic "caches marked by their tool" option |

**Never:** `dist/`, `out/`, a plain `bin/` (release outputs or user data), or a project's `.yarn/cache`.

**Nested artifacts.** Artifacts nest: React Native modules keep a Gradle `build/` inside `node_modules/<pkg>/android/` (6.9 GiB here). The plan must pick the outermost qualifying folder and count each byte once. An option the user leaves off (say `node_modules`) must still allow the inner one (`build/`) to be offered on its own.

**Engine work:**
1. **Marker-based search.** A new `Search` kind, or a CleanerML extension of flushr's own such as `search="project" marker="Cargo.toml"`, meaning "folders named X whose parent holds marker Y". It has to stay inside `rules/` (upstream never uses it) and needs spec and parser work.
2. **Fast discovery.** An MFT-index query, "all folders named X on this volume", built on the existing `names`/`children()` data. Without it, finding `node_modules` on C: means listing every file. With it, discovery takes the same ~2 s as indexing C:. Unelevated dev builds fall back to walking the roots.
3. **Roots.** Default to the fixed NTFS drives, or `%USERPROFILE%` plus repo folders the user adds in Settings? Skip `AppData`, `Program Files`, `ProgramData` and Windows: installed Electron apps ship their own `node_modules`. Never follow junctions; the engine already refuses linked paths.
4. **Whole-folder deletion.** Plan the folder's contents and the folder, as `walk.all` does, not file by file as `deep` does.
5. **Recency (optional, recommended).** Mark projects whose newest source file (excluding artifacts, `.git`, `dist`) is younger than N days. Show them, but leave them unticked by default, as npkill does. Don't use last-access time: NTFS often has it disabled.
6. **UI.**
   - Each option lists projects with their size, recency, and whether the project's own tool is running. This is the option side panel that DESIGN.md says is still to be designed in Figma.
   - Product decision: deep scan is Expert-only today. Is a marker-based search a deep scan? It is fast with the index and much safer than name matching, so it could live outside Expert. That needs the owner's call.

**Cost:** search kind and parser (M), MFT name query (M), discovery roots and settings (S–M), recency (S), side panel design and UI (M). That is one large change, or two: engine first, then UI.

### Tier 3: Docker and virtual disks, cost L–XL

**Docker objects (engine must be running):**
- Measure with `docker system df --format json`.
- Clean with `docker builder prune -f`, `docker container prune -f` and `docker image prune -f` (dangling). `docker image prune -a -f` as `LOSES DOWNLOADS`.
- **Never** `docker volume prune -a`: named volumes hold databases. Anonymous volumes (`docker volume prune -f`) could carry `IRREVERSIBLE`.
- If the engine is stopped, show a notice ("Start Docker Desktop to measure its images").
- Pruning frees space **inside** the VM only. The `.vhdx` on the host does not shrink.

**Compacting VHDX files (Docker Desktop and WSL must be fully stopped):**
- Disks:
  - Docker: `%LocalAppData%\Docker\wsl\disk\docker_data.vhdx` (movable in Docker settings).
  - WSL distros: `HKCU\Software\Microsoft\Windows\CurrentVersion\Lxss\{GUID}`, `BasePath` + `VhdFileName` (default `ext4.vhdx`).
- **Method:** `diskpart` with `select vdisk file=…`, `attach vdisk readonly`, `compact vdisk`, `detach vdisk`. It works on Home; `Optimize-VHD` needs the Hyper-V module, which is Pro only. Admin is required, and flushr releases are always elevated.
- **Running WSL or Docker:** flushr never kills processes. If `wsl --list --running` is not empty or Docker Desktop is running, skip with a notice ("Quit Docker Desktop and shut down WSL to compact"). **Never call `wsl --shutdown` ourselves:** it kills every distro.
- **fstrim:** running `fstrim -av` inside the distro first makes compaction effective. That means running a command inside the user's Linux, which is invasive. Without it the gain is smaller, but freed ext4 blocks that were already discarded still compact.
- **Measuring the gain:**
  - Without starting the distro, we only know the file size. The used size needs the distro running (`df`).
  - Option: show "up to the file size, measured on flush" and report the real gain in the receipt. That breaks the "scan shows what will be freed" model, so it needs a design decision.
- **Risks:**
  - Compacting a disk that is attached corrupts it. This is guarded by the running check plus `attach readonly`, but we would test on throwaway VHDX files created by the tests. Windows Sandbox has no nested virtualization for WSL, but `diskpart create vdisk` works there.
  - Sparse VHDs (`wsl --manage --set-sparse`) refuse `Optimize-VHD` and have open corruption reports. Don't turn sparse mode on for users.

**Engine work:**
- **An ADR for running external programs:** absolute paths resolved from known locations (never `PATH` lookup), argument arrays with no shell, timeouts, output parsed as JSON where possible, never from winapp2 or user rules.
- **A parameterised action and target shape:** a native command plus an argument (the VHDX path, the prune kind). That means changes to `ActionKind`, `Target`, the plan identity, dry run, and the receipt.
- **Running detection:** detect WSL via `wsl --list --running` (another external call) or the `vmmem`/`vmmemWSL` process.

**Cost:** Docker prune is M after the ADR. VHDX compaction is L: diskpart scripting, the running gate, measurement UX, and sandbox tests. Two changes.

## 5. Cross-cutting decisions for the owner

1. **Scope.** All of this is outside BleachBit (except the Gradle, `node_modules`, `.angular`, `venv` and `__pycache__` deep-scan options, VS Code, and winapp2's pip, NuGet http cache, Composer and Visual Studio entries). It is still disk reclaiming, so it fits flushr's purpose. CLAUDE.md only asks that it be said explicitly, which this spike does.
2. **Expert or not.** *Decided (2026-12-06): no Expert mode at all* (item 6). Project artifacts are a normal source; marker checks make them much safer than deep scan.
3. **Running external programs (tier 3)** is a new trust boundary and needs an ADR.
4. **Docker Desktop and WSL** must be fully stopped for compaction. We show a notice; we never stop them ourselves.
5. **Respect tools that clean themselves.** Cargo (auto-GC since 1.88), Gradle (30-day cleanup), Playwright, JetBrains (180-day cleanup) already prune. Their options are low value except for the parts they don't cover: Gradle `build-cache`, `target/`, npm, NuGet `packages`.
6. **Deep scan and Expert mode** (§5b): retire the deep scan, split it into Projects and a Leftover files source, and remove Expert mode, which gates nothing else. *Decided (2026-12-06), recorded in CLAUDE.md.*
7. **A Projects view** (§5c): a drill-down from one row, not a separate developer mode or tab. It is still a second screen next to Clean and Settings, against DESIGN.md §6 as written today. *Decided (2026-12-06), recorded in CLAUDE.md;* DESIGN.md §6 changes with `project-artifacts`.
8. **Elevated with another admin account.** Every per-user path here inherits the existing gap: `%USERPROFILE%` is the elevating admin's profile, not the logged-in user's. Worth fixing (resolve the interactive user's profile, or show the notice ADR 0010 describes) before adding a dozen more per-user sources.

## 5b. Deep scan today: an audit

**Where it comes from.** `crates/flushr-cleanerml/cleaners/deepscan.xml` is BleachBit's file, vendored unchanged in the first rules commit (`9aea3fb`, copyright Andrew Ziem). flushr added three things:
- catalog rows: category `dev`, `expert = true`, a risk tag per option;
- the product decision "off by default, Expert only";
- performance work: one shared walk (`deep-scan-single-walk`) and the MFT index.

No change has asked what the source is for, who it serves, or whether each option belongs in it. DESIGN.md §7 lists it under *Inherit*, without discussion.

**What it holds.** Nine options with three unrelated audiences:

| Option | Matches (by name or path only) | Audience | Problem |
|---|---|---|---|
| `node_modules`, `venv`, `.angular`, `__pycache__` | any path containing the folder name | developers | No project marker. `venv` deletes the files of a virtualenv and leaves a broken skeleton. `.angular` removes all of it, not just `cache`. Every option leaves empty folder trees behind (§3) |
| `thumbs_db`, `ds_store` | `Thumbs.db`, `.DS_Store` | everyone | Kilobytes; Windows recreates `Thumbs.db` |
| `tmp` | Word `~wr?####.tmp`, PowerPoint `ppt####.tmp` | Office users | Crash leftovers, tiny. Labelled "Temporary files", which clashes with the System source of the same name |
| `backup` | `*.bak`, and any name ending in 1–4 letters plus `~` | editors | Can be the user's own backups (`IRREVERSIBLE`, danger). `[a-zA-Z]{1,4}~$` is broad |
| `vim_swap_user` | `*.swn/.swo/.swp` | Vim users | Upstream marks it `skip_open="true"`. **flushr ignores that attribute** (no parser support), so the swap file of an open Vim session is offered |

**How it behaves:**
- **Roots.** Only `%USERPROFILE%`. On the owner's machine, every repository lives in `C:\Repositories`, so the deep scan finds **none** of its `node_modules`.
- **Per-file deletion.** The plan deletes files and leaves the folders.
- **One source row** in the Developer tools category ("Deep scan · 0 of 9 on"), although six of its nine options are not about development.
- **Labels and descriptions** are upstream's: "Delete the files", lower-case folder names.

**Verdict.** Yes: it is a catch-all copied as is, useful mainly as BleachBit's answer to "files scattered across the disk", in an engine that can only match names. With markers and the MFT index, flushr can do each part properly. Proposal (approved 2026-12-06), as change #3 once Projects replace its developer options:

1. **Retire `deepscan` as a source.** Keep the upstream file vendored (sync stays clean), but hide the cleaner in the catalog, like other unsupported cleaners.
2. **Developer options become Projects:**
   - `node_modules` → `node_modules` next to `package.json`;
   - `venv` → a whole venv with `pyvenv.cfg`;
   - `.angular` → `.angular/cache` next to `angular.json`;
   - `__pycache__` stays as it is (the name is unique).
3. **Scattered leftovers become one ordinary source,** for example "Leftover files" in the System category, matched by name on the MFT index across the profile:
   - `Thumbs.db`, `.DS_Store`;
   - Office crash temps (plus `~$*` owner files whose document is gone? only with care);
   - Vim swap files, only once `skip_open` is honoured.
4. **`backup` stays out.** Name-matched backups are user data.
5. **Expert mode loses its only tenant.** See below.

**Expert mode: remove it.**
- **What it gates today.** In code, `cleaning.expert` does exactly one thing: it shows the `deepscan` source and gives it `%USERPROFILE%` as a root.
  - The catalog's `expert = true` appears only on `deepscan`.
  - The CLI refuses expert-only sources without it.
  - DESIGN.md §6 also says it "allows protected system paths in Custom locations", but **that is not implemented**.
- **Not BleachBit's expert mode.** BleachBit's expert mode is a different idea: it relaxes guardrails (skips warning prompts and delete confirmations). flushr already replaces those with risk tags, safe defaults and hold-to-confirm, so that idea has no place here either.
- **What removing it takes.** Once the deep scan is retired:
  - remove the setting and the Settings row;
  - drop `expert` from the catalog model and the CLI checks;
  - ignore `cleaning.expert` in old settings files;
  - update the CLAUDE.md product decision and DESIGN.md.

  Each risky option keeps its own tag and stays off by default. The tags were always the real guardrail.
- **Keep the gate for one case.** If a future option is too dangerous even with a tag, put it behind a per-option "show" in its own panel (as the cookie keep list does), not behind a global mode.

## 5c. Projects: one row or their own view?

**Why the receipt line does not fit.** DESIGN.md §5 builds the Clean view on "one row per app or system source", with options expanded inline. That works because a source has 1–15 options and the decision is "which kinds of data". Projects break both assumptions:

- **Number.** The owner's machine has ~80 qualifying `target/` folders in one multi-module repository alone, plus Gradle modules, `node_modules` and worktrees. That means tens to hundreds of entries, not 15.
- **The decision is "which project", not "which kind".**
  - Questions: "Is it a repository I still work on? Is it a backup copy (`-bak1`) or an old worktree?"
  - The facts that answer them: path, last activity, size, ecosystem, and whether its tool is running.
  - A row reading "Projects · 47 of 120 on" hides exactly that.
- **Structure.** A project has several artifacts (`node_modules` and `android/build`, or `bin` and `obj`), and they nest (§4 tier 2). That is a tree, the thing §1.2 rules out for sources, but here it is the data.
- **Selection by rule.** The useful defaults are rules: "projects idle for more than 30 days", "everything except this repository". These are not per-option toggles.
- **The side panel is too small.** It is meant for "sample files or the cookie site picker", not for sorting and filtering a hundred items.

**Proposal: a Projects view, entered from one row.**
- **Clean view.** It keeps one summary row in Developer tools, `Projects · 12 of 31 idle · 41.2 GiB ›`, so the hero, the spill bar and the receipt stay honest. Its chevron opens the Projects view instead of expanding inline.
- **Projects view.** A screen like Settings, not a tab: the top-bar ghost action reads *Back*, and `Esc` returns. The receipt column and Flush stay, so the user never loses the number.
- **Header:**
  - the selected total;
  - the roots it searches (`C:\Repositories · D:\src · + Add folder`, saved in settings);
  - a rule control (`Idle for more than [30 days]`);
  - filter chips by kind (`node_modules`, `target`, `build`, `bin/obj`, `.venv`, caches).
- **List.**
  - **Rows.** One row per project (folder with a marker), grouped by root, sortable by size or last activity. Each row has a toggle, name, relative path, ecosystem tags, a last-activity date, `IN USE` when its tool is running, and a size.
  - **Expanded project.** The chevron shows its artifacts as option lines, with their own toggles and sizes.
- **Defaults.**
  - **Idle projects:** regenerable artifacts on (caches, build output).
  - **Downloads:** `LOSES DOWNLOADS` artifacts (`node_modules`, `target`) are on only for idle projects.
  - **Active projects and venvs:** off.
  - This matches "safe by default" without a modal.
- **Keyboard.** `Space` toggles, typing filters, `Ctrl+Enter` flushes as everywhere.

```
┌ Topbar: brand · · · · · · · · · · · · · Ctrl+K · Back ┐
├ Projects   41.2 GiB selected of 106 GiB                ┤
│ Look in C:\Repositories · + Add folder   Idle > 30 d ▾ │
│ [node_modules] [target] [build] [bin/obj] [.venv] …    │
├ C:\Repositories                        │ Receipt       ┤
│ ● dbeaver-unleashed-edition-bak1  Maven  │  Projects 41G │
│     idle 94 d ............ 0.54 GiB  › │  …            │
│ ○ flushr  Rust · pnpm  IN USE          │               │
│     today ............... 81.1 GiB  ›  │ [ Flush ]     │
└ Status bar                                             ┘
```

**What this changes in the design system:**
- §6 says "flushr has one main view, Clean, plus Settings". A Projects view is a deliberate second working view and needs the owner's approval plus a DESIGN.md update.
- New pieces:
  - project row (a `SourceLine` variant with a path line and an activity date);
  - filter chips;
  - the rule control;
  - a root list (it could reuse Settings' custom-locations row).
- All of these are designed in Figma with the system before change #2's UI part.

**A separate developer mode (tabs) instead?** For example, a `Clean | Developer` switch, with Docker, virtual disks, tool caches and projects on their own page.

- **For:**
  - a space built around the developer;
  - room for Docker, WSL disks and projects side by side;
  - non-developers never see it.
- **Against:**
  - **Two numbers.** Either each tab has its own total, receipt and Flush, or one receipt spans two pages. Both break "the number leads" and "one primary button": the user can't see what one Flush will free.
  - **Most developer items are ordinary sources.** npm, NuGet, Gradle, Cargo, JetBrains, Docker and the virtual disks are "app → options" like Chrome, and the Developer tools category already groups them. Only projects have a different shape.
  - **A mode is a place to forget.** Tabs invite "which tab did I select that in?"; a drill-down returns to the one receipt.
  - **More to design and keep in sync.** Status bar, palette, states (Scanning, Flushing, Done) and keyboard map, all twice.
- **Recommendation: the drill-down.**
  - Developer sources stay as rows in Developer tools: Docker and the virtual disks as rows whose notices explain "Start Docker Desktop to measure" and "Quit Docker Desktop and WSL to compact".
  - Projects open their own view from one row, with the receipt and Flush still visible.
  - The Projects view is built as a self-contained screen, so if developer use ever dominates, it can become a tab later without being redone.

**Alternatives considered:**
- **One row per kind** in the Clean view (`node_modules · 10 projects`, `target · 64 projects`). It is simple, but it puts a project's artifacts in different rows and still hides which project.
- **A wide side panel.** It is cheaper, but it fights the receipt column for space and has no room for roots and rules.
- **Inline expansion.** It doesn't scale past a handful of projects.

## 6. Out of scope (proposed)

- Installed toolchains and SDKs: rustup toolchains, JDKs in `~/.jdks` and `~/.gradle/jdks`, pyenv versions, uv-managed Pythons, Android SDK platforms and system images, emulator AVDs, `vs_installer` packages. Removing them is uninstalling software, not cleaning; they belong in the tool's own manager.
- Global or committed project content: `dist/`, Go `vendor/`, Bundler `vendor/cache`, a project's `.yarn/cache`, `.ipynb_checkpoints`.
- Turning on WSL sparse VHDs or changing `.wslconfig` (persistent configuration, experimental).

## 7. Proposed order of changes

| # | Change | Contents | Cost | Gain here |
|---|---|---|---|---|
| 1 | `dev-tool-caches` (#51) | `rules/devtools.xml`, catalog rows, running detectors, hard-link-aware sizes | M | ~31 GiB |
| 2 | `project-artifacts` (#52) | Marker search kind, MFT folder-name query, roots, recency, whole-folder plans; Projects view designed in Figma first (§5c), DESIGN.md §6 updated | L | ~106 GiB |
| 3 | `retire-deep-scan` (#53) | Hide `deepscan` in the catalog; *Leftover files* source (`Thumbs.db`, `.DS_Store`, Office crash temps; Vim swap only with `skip_open`); remove Expert mode (setting, catalog field, CLI check, DESIGN.md) (§5b) | S–M | small; mostly clarity |
| 4 | `external-commands` + `docker-prune` (#54) | ADR, parameterised native actions, Docker measurement and prune | M–L | inside the VM; host file unchanged until #5 |
| 5 | `vhdx-compact` (#55) | diskpart compaction of Docker and WSL disks, gated on both being stopped, gain reported on flush | L | up to ~113 GiB file; real gain unknown until Docker runs `system df` |

Each change ships alone and is useful alone. `retire-deep-scan` waits for `project-artifacts`, so the deep scan's developer options are replaced before they disappear. `docker-prune` and `vhdx-compact` depend on the ADR; `project-artifacts` benefits from the hard-link work in `dev-tool-caches` for pnpm. The elevation gap (§5, item 8; issue #56) is worth closing before `dev-tool-caches` adds a dozen per-user sources.

## Sources

Code references come from this repository as of `c4c8830`. External facts come from the vendors' documentation, gathered during the spike:
- Docker: CLI reference for `system prune`, `volume prune`, `buildx prune`; Desktop WSL docs.
- Microsoft: WSL disk space and `wsl-config` docs; WSL issues #13075 and #10609; NuGet cache docs; Visual Studio package cache docs.
- Language tools: npm, pnpm and Yarn docs; Cargo book and the Rust 1.88 release notes; Gradle directory layout; pip, uv, Poetry, conda, Hugging Face, Composer, pub, vcpkg, Conan, Deno, Bun and Oracle Java troubleshooting docs.
- Tools that find project artifacts: npkill, kondo and cargo-sweep source code.
- The CACHEDIR.TAG spec (bford.info/cachedir).
