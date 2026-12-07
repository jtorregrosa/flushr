## Why

With Docker Desktop open but its engine stopped, the engine pipe answers `HTTP 500` with an empty body, and the Clean view showed *Docker engine is left alone: Docker: HTTP 500.* The source is rightly skipped, but the reason tells the owner nothing.

## What Changes

- An empty 5xx answer from Docker Desktop's pipe becomes `Docker Desktop's engine is stopped` (scan and prune). A 5xx with the engine's JSON message keeps that message.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `system-native`: the Docker probe and prune name a stopped engine.

## Impact

- `crates/flushr-clean/src/os/docker.rs` and its tests. No UI or API change.
