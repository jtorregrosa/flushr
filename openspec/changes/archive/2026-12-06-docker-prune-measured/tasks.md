## 1. Engine

- [x] 1.1 `docker::prune` returns the engine's `SpaceReclaimed`; `SystemNative::run` passes it on
- [x] 1.2 Unit tests: a prune answer with `SpaceReclaimed`, one with 0, and one without the field

## 2. Checks

- [x] 2.1 `pwsh scripts/ci.ps1` green
