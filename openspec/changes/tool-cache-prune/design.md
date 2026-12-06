## Context

Release builds are elevated (ADR 0010). ADR 0012 allows programs only from admin-only folders while elevated, and defers per-user tools to a change that records how the unelevated token is obtained. This is that change.

## Decisions

- **Token: the desktop shell's.** `GetShellWindow` → owning process → `OpenProcessToken` → `DuplicateTokenEx` (primary) → `CreateProcessWithTokenW`. The shell runs as the signed-in user, unelevated, which is also right when flushr was elevated with another administrator's account (#56). Alternatives rejected: the linked token of flushr's own elevated token is an identification-level token that cannot start a process without `SeTcbPrivilege`; `CreateProcessAsUserW` needs `SeAssignPrimaryTokenPrivilege`, which administrators lack; the Task Scheduler leaves a persistent object behind. `CreateProcessWithTokenW` needs `SeImpersonatePrivilege`, which elevated administrators hold, and the Secondary Logon service, which starts on demand.
- **Environment: the user's own block** (`CreateEnvironmentBlock` for that token), so the tool finds its own configuration. This refines ADR 0012's "only the variables the program documents": a tool's documented variables are set by the user, and only the user's environment carries them.
- **No window.** `CreateProcessWithTokenW` does not take `CREATE_NO_WINDOW`; the program gets its own console, hidden (`STARTF_USESHOWWINDOW`, `SW_HIDE`). Unelevated: `CREATE_NO_WINDOW`.
- **Exit code only.** Standard handles are not redirected through the secondary logon service, so the item fails with `<tool> exited with code <n>` instead of ADR 0012's "last stderr line". uv's prune does not need its output: the gain is measured on disk.
- **Measuring.** Bytes of files with exactly one hard link, before and after. A cache file also linked into an environment frees nothing when the cache loses it, so it is not counted. Each file is opened with no data access to read its link count.
- **Probe 0 B, like virtual disks.** Predicting what uv will prune would mean reimplementing its reachability rules.
- **Off by default, no risk tag.** The prune removes nothing environments use, but it runs another tool's program; the owner turns it on.
- **pnpm and conda left out** (see the proposal). #61 stays open for them.

## Risks / Trade-offs

- `GetShellWindow` is null without Explorer (a replacement shell, a service session): the item fails with a clear message.
- The elevated path cannot be tested unattended; it has an `--ignored` test for an elevated prompt.
