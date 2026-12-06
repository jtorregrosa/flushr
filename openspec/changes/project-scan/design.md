## Context

The spike (`docs/spikes/developer-cleaners.md` §5b) split BleachBit's catch-all deep scan into marker-checked Projects and a Leftover files source. Projects have two halves: the engine that finds and measures artifacts, and a view that lets the user choose per project. This change is the engine; `projects-view` builds the view on top of `OptionScan.artifacts`.

## Goals / Non-Goals

**Goals:**
- Find artifact folders whose kind is proven by a marker next to them or an entry inside them, never by name alone.
- One pass over the disk for all project options, fast enough to run on every scan (the owner's machine: all fixed drives in about 12 s without the NTFS index).
- Report each artifact separately so the view can group by project and filter by activity.
- Deletions still flow through the ordinary `DeletionPlan` from scan items.

**Non-Goals:**
- The Projects view, per-project selection and the idle-days rule (`projects-view`).
- Artifacts hard-linked from shared stores (pnpm, uv) and size accounting for hard links (#61).
- Running detectors for projects (a running dev server holds files open; locked files are skipped as usual).

## Decisions

- **Rule syntax in CleanerML, not code.** A `flushr.project` action keeps the artifact list reviewable as data (`rules/projects.xml`) and reuses the loader's isolation of malformed actions. `marker` allows wildcards (`*.csproj`, `build.gradle*`); `inside` and `path` do not, so a rule cannot widen to arbitrary names. Alternative: a hard-coded table in Rust — rejected, it would bypass the rule review path.
- **Outermost artifact wins, across the selected options.** A qualifying folder is not descended into; nested `node_modules` and a `build` inside `node_modules` belong to the outer artifact. Measuring nested artifacts on their own would count bytes twice.
- **Dot-folders are not searched unless they are an artifact.** The first read-only scan of the owner's machine found `node_modules` and `__pycache__` of installed tools under `.vscode\extensions`, `.claude\plugins`, `.platformio`, `.bun` and `.cache`, each with a valid marker. Deleting them breaks the tools. Hidden folders hold tools and settings, not projects, so discovery does not enter them. Cost: Git worktrees kept in hidden folders (`.claude\worktrees`) are not found; that is the conservative side.
- **Automatic roots are every fixed drive plus the profile,** with system folders, `Users`, `AppData`, `scoop` and the protected profile folders skipped. The profile is its own root because `Users` is skipped on its drive (other profiles are not ours). Desktop, Music, Pictures and Videos are protected with all their contents, so searching them would only list items the plan refuses. Fixed drives come from `GetLogicalDrives` and `GetDriveTypeW` in the OS layer; removable and network drives are left out.
- **Project = nearest repository, else the marker folder.** Monorepo packages group under their repository, which is what a user recognises. Last activity is the newest change of the project's own files (not folders, so build output does not count) and of `.git\index`.
- **Artifacts are emitted like a walk.top** (contents, then the folder), so the plan deletes the folder once it is empty and the existing safety checks (links never followed, protected paths refused) apply unchanged.
- **A project action counts as present,** like a deep action, so the source is visible without first proving an installation.

## Risks / Trade-offs

- [A marker-checked folder that is still not build output, e.g. a checked-in `bin`] → options are tagged `SLOW` or `LOSES DOWNLOADS` and off by default; the view (next change) reviews per project before a flush.
- [Projects in hidden folders are missed] → accepted; users can add such folders as explicit roots in `cleaning.project_roots` (an explicit root is searched even when hidden).
- [Discovery over all fixed drives on every scan] → one parallel pass shared by all options, NTFS index when elevated; measured at about 12 s unelevated on the owner's machine.

## Migration Plan

New setting with an empty default; old settings files load unchanged.
