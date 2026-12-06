# 0011. Reach other tools through their APIs, not by running their programs

- Status: Superseded by [0012](0012-other-tools-programs-under-guardrails.md)
- Date: 2026-12-06

## Context

Some of the largest reclaimable space on a developer machine belongs to other tools: Docker images and build cache live inside Docker Desktop's engine, and the engine's virtual disk only shrinks when it is compacted (spike `docs/spikes/developer-cleaners.md` §4, tier 3). CleanerML can only delete files, so flushr needs a way to ask those tools to clean up. The obvious way, running `docker.exe` or `diskpart.exe`, is a new trust boundary for an elevated process (ADR 0010):

- which executable runs: `PATH` lookup can be hijacked, and installs move;
- what it is told: a shell or a script file turns arguments into code;
- what it prints: human-readable output changes between versions and locales;
- how it behaves: a console window flashes, it can hang, prompt or wait for input.

Both tools have a documented API that answers the same questions without a child process: the Docker Engine API, HTTP on the engine's named pipe `\\.\pipe\docker_engine`, and the Windows Virtual Disk API (`OpenVirtualDisk`, `AttachVirtualDisk`, `CompactVirtualDisk` in `virtdisk.dll`).

## Decision

flushr talks to other tools **through their documented APIs and never starts their programs**:

- **No child processes** for cleaning or measuring: no `Command::new`, no shell, no script files, no `PATH` lookup.
- **Fixed endpoints only.** The Docker Engine API is reached on Docker Desktop's default pipe, and every request names API version 1.44, the oldest version current engines accept, so response shapes stay fixed. The Virtual Disk API is called from the Windows OS layer of `flushr-clean`, the only place allowed `unsafe` (ADR 0003).
- **Fixed requests.** Each operation is a `NativeCommand` variant in `flushr-core` with one hard-coded request (for example `POST /v1.44/build/prune?all=true`). Rules can only name these commands, and only flushr-authored rules do: winapp2.ini and custom locations cannot reach them.
- **Structured answers.** Responses are parsed as JSON into typed structs. The engine's error message is shown as is.
- **Timeouts.** Every request has one (one minute to measure, 30 minutes to prune). A request that times out is reported as an error; the scan or flush goes on.
- **Never start or stop another tool.** If Docker Desktop is not running, its source is skipped with a notice. flushr never starts Docker, stops it, or shuts down WSL, as it never kills processes.

## Consequences

- No console windows, no locale-dependent parsing, and no executable that a writable `PATH` entry could replace.
- flushr carries a small HTTP/1.1 client for one named pipe (`crates/flushr-clean/src/os/docker.rs`), about 150 lines with chunked decoding. A pipe read cannot time out in the standard library, so each request runs on its own thread and is abandoned on timeout.
- A Docker engine whose minimum API version passes 1.44 answers with an error, which the scan shows; moving to a newer version means reading its new `/system/df` shape.
- A Docker host on another pipe or a TCP socket (`DOCKER_HOST`, contexts) is not reached. Docker Desktop's default is the common case.
- VHDX compaction (OpenSpec change `vhdx-compact`) uses the Virtual Disk API instead of scripting `diskpart`, which also works on Windows Home.
- If a future source has no API and only a program, it needs its own ADR that supersedes or amends this one.
