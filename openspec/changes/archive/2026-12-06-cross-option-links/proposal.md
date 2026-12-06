## Why

`hard-link-sizes` (#81) counts a hard-linked file only when all its links are among one option's items. When the links are spread over several options, each option counts 0 bytes, so the receipt underestimates what a selection frees. The common case is the pnpm store and the Projects `node_modules` selected together: every `node_modules\.pnpm` file is a link to a store file, so deleting both frees the file, but neither option counts it. The flush already reports the right freed bytes (#84). Only the scan estimate and the dry run are short. Issue #86.

## What Changes

- **Shared links in the scan report.** A file whose links are all among the scan's items, but held by several options (or by several artifacts of the Projects source), is reported once. The report gives the set of holders and the file's bytes, grouped by holder set. A file seen in only some of its links still counts nowhere.
- **Totals add shared links when every holder is selected.** The Clean view adds a group's bytes to the receipt when each holder's option is selected and, for project artifacts, the artifact is chosen. The bytes go to the row of the group's first holder, so rows still add up to the receipt. `flushr scan` adds every group to its total and lists the groups in `--json`.
- **An artifact counts its own linked files.** A file whose links are all inside one project artifact now counts toward that artifact's size, as it already did toward its option's. Today the option counts it and the artifact does not, so the Projects receipt misses it.
- **The dry run counts linked files like the flush.** It keeps the same per-file tally and counts a file when the plan reaches its last link, instead of trusting the item's estimate. A dry run of the pnpm store and the projects together then reports what the flush frees.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `scan-engine`: measurement of hard-linked files spread over options and artifacts; scan totals.
- `clean-view`: the receipt adds shared links whose holders are all selected.
- `flush-engine`: the dry run counts hard-linked files with the flush's tally.

## Impact

- `flushr-scan` (`scanner.rs`, `model.rs`), `flushr-app` (`view.rs`, `projects.rs`), `flushr-cli` (`scan.rs`), `flushr-clean` (`execute.rs`). No change to the rules, the catalog or the bindings (the view model already carries sizes).
- Tests: links spread over two options; two artifacts of one option; an artifact's own links; the view with and without every holder selected; a dry run over two options.
