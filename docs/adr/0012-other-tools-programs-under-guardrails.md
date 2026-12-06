# 0012. Prefer other tools' APIs; run their programs under fixed guardrails

- Status: Accepted
- Date: 2026-12-06
- Supersedes: [0011](0011-other-tools-through-their-apis.md)

## Context

ADR 0011 let flushr reach other tools only through their documented APIs and never run their programs. Docker (Engine API on its named pipe) and the virtual disks (Virtual Disk API) were built that way and work. Several useful cases have no API, or a much simpler program:

- `wsl.exe --list --running` says which distributions are running, so the *Virtual disks* source could compact the disks of the stopped ones instead of skipping all of them while one runs;
- `docker context inspect` resolves the active context and `DOCKER_HOST`, which ADR 0011 cannot reach;
- developer tools often expose their cache cleanup only as a command (for example `go clean -cache` or `pip cache purge`). Their files are not always safe to delete behind the tool's back.

BleachBit runs programs too: on Linux `apt.*`, `dnf.*`, `journald.clean`, and the CleanerML `process` action, which runs whatever command line a rule holds (`windows_explorer.xml` uses it to restart Explorer). The owner asked to allow external programs for flexibility and efficiency.

Where an API exists it stays the better route. For Docker the CLI is a client of the same Engine API: it adds a process start and prints rounded, human-readable sizes. The risks that ADR 0011 listed are still real for an elevated process (ADR 0010): which executable runs, what it is told, what it prints, and how it behaves.

## Decision

flushr **prefers a documented API** and **may run another tool's program** when no API answers the question, or when the program is the tool's documented way to do it. Every program run follows these rules:

- **Fixed commands only.** Each program run is a `NativeCommand` variant in `flushr-core` with its executable and arguments fixed in code. Rules can only name these commands, and only flushr-authored rules do. The CleanerML `process` action stays unsupported, and winapp2.ini and custom locations cannot reach any program.
- **Known executable, absolute path.** The executable is resolved from a fixed location: `%SystemRoot%\System32`, the tool's install folder read from its registry key, or `%ProgramFiles%`. There is never a `PATH` lookup, a working-directory lookup or a `.bat`/`.cmd` wrapper. A missing executable means the tool is not installed, so the source finds nothing.
- **Admin-only locations while elevated.** Release builds run as administrator (ADR 0010). They run only executables from folders that only administrators can write (`System32`, `Program Files`). A tool installed in a user-writable folder (`%LocalAppData%`, `%UserProfile%`) is not run from an elevated process. Running it with the signed-in user's unelevated token needs its own change, which records how the token is obtained.
- **No shell.** Arguments are passed as an array (`std::process::Command`), never through `cmd /c`, PowerShell or a script file. Arguments are fixed strings or values flushr read and validated, such as a distribution name matched against the registry.
- **Quiet and bounded.** `CREATE_NO_WINDOW`, stdin closed, stdout and stderr captured up to a size limit, and an explicit environment with only the variables the program documents. Every run has a timeout. On timeout flushr ends the process it started, which is its own child, so ending it is not killing another app. The item then fails.
- **Structured output first.** A machine-readable format (`--format json`, `--output json`) is used when the program has one. Text output is parsed only for stable tokens or the exit code, never for localized messages. A non-zero exit fails the item with the program's last stderr line.
- **Never start or stop another tool.** No command may start a tool's service, daemon or virtual machine, or stop one (`wsl --shutdown`, `docker desktop stop` and `wsl.exe` with no arguments stay forbidden). When a tool must be running and is not, its source is skipped with a notice, as before.
- **Recorded per command.** The OpenSpec change that adds a program run names its exact command line in the spec and, in design.md, why no API serves. Tests use a fake runner, as the Docker code uses a fake engine.

The Docker Engine API and the Virtual Disk API implementations stay as they are.

## Consequences

- New sources can use what a tool documents, for example compacting the disks of stopped WSL distributions while another runs, or a tool's own cache cleanup.
- flushr gains one small process runner in the Windows OS layer of `flushr-clean` (absolute path, argument array, no window, timeout, capped output), built by the first change that needs it, and shared by every program run.
- Each program run starts a process, which takes tens of milliseconds. Measurements that run on every scan keep using an API where one exists.
- Tools installed per user are not reached from release builds until the unelevated launcher exists. Dev builds run unelevated and can still test them.
- Program output can change between tool versions. JSON output and pinned flags limit that risk, and a parse failure is reported as an issue, never guessed.
