## 1. Decision

- [x] 1.1 ADR 0011: other tools through their APIs, never their programs; index it; CLAUDE.md product decision

## 2. Engine

- [x] 2.1 `NativeCommand` variants for build cache, dangling images, unused images and anonymous volumes
- [x] 2.2 `crates/flushr-clean/src/os/docker.rs`: named-pipe HTTP client with timeouts, chunked decoding, `/system/df` measurement, prune requests, stopped-engine handling, unit tests
- [x] 2.3 Wire the commands into `SystemNative`; update the test fakes; flush test through the shipped cleaner

## 3. Rules and catalog

- [x] 3.1 `rules/docker_engine.xml`; embedded count, cleaner bound and snapshot
- [x] 3.2 Catalog row `[docker_engine]` with tags and the build-cache default

## 4. App and docs

- [x] 4.1 *SKIPPED* notice for a source whose native commands all failed; view test
- [x] 4.2 DESIGN.md §7, `system-native` purpose
- [x] 4.3 Live check with Docker Desktop stopped: `flushr scan --cleaner docker_engine` reports "Docker Desktop is not running"
- [x] 4.4 `pwsh scripts/ci.ps1` green
