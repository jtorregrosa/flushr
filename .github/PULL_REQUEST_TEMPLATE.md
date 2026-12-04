## What and why

<!-- One or two sentences. Link the issue: Closes #123 -->

## OpenSpec

- Change: <!-- openspec/changes/<name>, or "not needed" (fix, refactor, deps) -->
- [ ] `openspec validate <name> --strict` passes
- [ ] Tasks in `tasks.md` ticked

## Checklist

- [ ] Tests cover the new behavior (and the bug, for fixes)
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` and `cargo nextest run --workspace` pass
- [ ] `pnpm lint`, `pnpm check`, `pnpm test` pass (if the UI changed)
- [ ] Bindings regenerated (if commands or IPC types changed)
- [ ] No new `unsafe`, `unwrap` or `expect` outside tests
- [ ] Deletion paths go through a `DeletionPlan` (if anything deletes)
- [ ] UI follows DESIGN.md: tokens only, keyboard reachable, both themes checked (if the UI changed)

## Screenshots

<!-- Paper and Ink, if the UI changed -->
