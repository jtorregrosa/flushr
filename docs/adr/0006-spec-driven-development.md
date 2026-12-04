# 0006. Spec-driven development with OpenSpec

- Status: Accepted
- Date: 2026-12-04

## Context

Much of flushr's behavior is subtle (derived row toggles, hold-to-confirm, cookies-to-keep fail-safe) and is built with AI assistants. Behavior needs to be written down before and after it is built.

## Decision

Use [OpenSpec](https://github.com/Fission-AI/OpenSpec) (`openspec/`, schema `spec-driven`). Each behavior change is a change folder with proposal, delta specs (SHALL + scenarios), design and tasks; archiving merges the deltas into `openspec/specs/`. Assistant integrations for Claude Code and OpenCode live in `.claude/` and `.opencode/`.

## Consequences

- `openspec/specs/` is the current behavior contract; scenarios become tests.
- Small fixes, refactors and dependency bumps skip OpenSpec.
- GitHub issues labelled `type:change` track changes that are not yet proposed.
