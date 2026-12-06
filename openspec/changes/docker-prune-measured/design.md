## Context

`NativeOps::run` returns `io::Result<Option<u64>>` since the virtual-disk change: `Some(freed)` replaces the planned bytes in the flush report. Docker prunes returned `None`. All three prune endpoints used (`/build/prune`, `/images/prune`, `/volumes/prune`) answer with a JSON object that carries `SpaceReclaimed`.

## Goals / Non-Goals

**Goals:** report what the engine freed.

**Non-Goals:** changing the image estimate. Docker Desktop 29.1.3 reports a larger reclaimable figure for images, but it comes from an engine bug (it subtracts the unused images' own bytes from the layer total, instead of adding them); moby master computes the sum of each unused image's size minus its shared size, which flushr already uses. Copying the buggy figure would overstate the gain, and the measured figure now corrects the report after the prune anyway.

## Decisions

- Parse only `SpaceReclaimed` as an optional `u64`. A 2xx answer that is not JSON, or lacks the field, yields `None` so the planned bytes stand: the prune succeeded, only its measurement is missing.
- `SpaceReclaimed: 0` is reported as 0: the engine says nothing was freed, so the report must not claim the estimate.

## Risks / Trade-offs

- Prune with `all=true` can free layers shared only by unused images, so the measured figure can exceed the estimate. That is the point: the report tells the truth.
