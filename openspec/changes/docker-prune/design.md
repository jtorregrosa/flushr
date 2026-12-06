## Context

`SystemNative` (flushr-clean OS layer) already measures and runs path-less operations for the scanner (`NativeProbe`) and the flusher (`NativeOps`): Recycle Bin, DNS cache, clipboard. A native item carries the probed bytes; the flusher reports them as freed. Docker Desktop is installed on the owner's machine but its engine was stopped during the spike, so `docker system df` was never measured there.

## Goals / Non-Goals

**Goals:**
- Measure and prune Docker build cache, dangling and unused images, and anonymous volumes, with the engine's own semantics.
- Decide once how flushr talks to other tools (ADR 0011), also for `vhdx-compact`.
- Say why a Docker row is missing when the engine is stopped.

**Non-Goals:**
- Stopped containers (their writable layer is user data), named volumes (databases), networks.
- Docker hosts other than Docker Desktop's default pipe (`DOCKER_HOST`, contexts, TCP).
- Shrinking the engine's virtual disk (#55).

## Decisions

1. **Engine API, not `docker.exe`** (ADR 0011). The CLI would need path resolution, a hidden console, locale-independent parsing of human sizes ("1.2GB"), and a child process in an elevated app. The API gives exact bytes as JSON. Cost: a small HTTP/1.1 client over the named pipe (`std::fs::OpenOptions` opens it; no `unsafe`).
2. **API version pinned to 1.44.** Engine 29 raised its minimum to 1.44, and newer API versions changed the `/system/df` shape (`ImageUsage`, …). Pinning keeps one shape; a future engine that drops 1.44 answers with an error the scan shows.
3. **Measurement mirrors each prune:**
   - build cache: records neither in use nor shared (as `docker system df` counts reclaimable), pruned with `all=true`;
   - dangling images: untagged, no container, `Size − SharedSize`;
   - unused images: tagged, no container, same formula; the prune (`dangling=false`) also removes dangling ones, so with dangling off the estimate is low by their size;
   - anonymous volumes: label `com.docker.volume.anonymous`, `RefCount` 0; the default volume prune (API ≥ 1.42) removes only anonymous volumes.
4. **One measurement per scan.** Four probes would ask `/system/df` four times; the answer is kept for 30 s in a process-wide cache that every prune clears.
5. **Timeouts on a thread.** A pipe read cannot time out with std, so each request runs on its own thread; `recv_timeout` gives up after 60 s (measure) or 30 min (prune) and the thread is abandoned.
6. **Stopped engine:** the pipe is missing. If Docker Desktop is installed (`%ProgramFiles%\Docker\Docker\Docker Desktop.exe`), the probe fails with "Docker Desktop is not running"; otherwise it finds nothing, so non-Docker users see no row and no notice.
7. **Notice from scan issues, generic.** The Clean view adds the existing *SKIPPED* notice for any source whose options all failed with native-command issues. One failed option of several stays an ordinary scan problem. No new notice kind, so no Figma change.
8. **Defaults.** Build cache uses the catalog `default = true` override (its cost is only rebuilding); dangling images are untagged waste; unused images and anonymous volumes stay off.

## Risks / Trade-offs

- [Pruning while a build runs] → the engine refuses or skips objects in use; its error is shown.
- [Engine stalls] → timeouts; an abandoned thread holds one pipe instance until the engine answers.
- [Elevated flushr and the pipe ACL] → Administrators can open `docker_engine`; nothing else changes.
- [Not testable live here] → the engine was stopped on the owner's machine; parsing, measurement and request paths are covered by unit tests with the documented v1.44 response, and the stopped path was checked live (`flushr scan --cleaner docker_engine`).
