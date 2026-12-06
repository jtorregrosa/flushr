## Context

Each option's collector holds hard-linked files at 0 bytes and settles them when every link is among the option's items (`hard-link-sizes`). Options scan in parallel, so the collector cannot see another option's links. The NTFS index gives each linked file its volume, file record and link count. The Clean view computes the receipt in Rust (`view.rs`) from the report, the selections and, for the Projects source, the chosen artifacts.

## Goals / Non-Goals

**Goals:**
- The receipt counts a hard-linked file when the selection reaches all its links, also across options and project artifacts.
- The dry run reports what the flush frees, whatever the selection.

**Non-Goals:**
- Counting a file when the selection reaches all its links only through items listed by several options at once (see Decisions). The estimate stays low there, never high.
- Showing shared bytes on option rows. An option's own size stays what it frees alone.

## Decisions

- **Holders, not options.** A holder is an option, plus the artifact for project options. Two projects' `node_modules` linking the same store file are two holders, because the owner chooses artifacts one by one.
- **Settle what one holder owns, hand on the rest.** The collector counts links per holder. A file whose links are all in one holder settles there, and its bytes go to the first item and, for a project option, to that artifact. Any other linked file leaves the option as a spread: its key, link count, bytes and the paths seen per holder.
- **Merge spreads after the join.** The report builder merges spreads by file key. A file counts when its distinct link paths reach its link count, and it joins the group of its holder set (sorted). Groups carry the holders, the number of files and the bytes, sorted by holders.
- **All holders must be on.** When the same link path is listed by two options, a group lists both holders, though either one alone would reach that link. Requiring every holder keeps the estimate low rather than high, and stays cheap to evaluate. Options rarely list the same path.
- **First holder's row.** In the view, a group whose holders are all on adds its bytes to the receipt, to the category of its first holder's source and to that source's row. The option rows keep their own sizes. Available sizes do not include groups. A group is only reachable when all its holders are on.
- **Retained artifacts drop their groups.** `ScanReport::retain_artifacts` removes groups that name an artifact it drops. A plan built from the narrowed report cannot reach those links.
- **Dry run with the tally.** All links still exist in a dry run, so the count read at each item is the real one. The dry run records each simulated deletion in the same tally and counts the size at the last link. The item's bytes no longer matter for linked files, so a dry run over options whose links meet reports their shared files.

## Risks / Trade-offs

- [Memory for spreads] → only files that stay unsettled keep their paths, and only until the report is built. A pnpm store of 100,000 files linked from projects keeps about that many short entries.
- [In a flush or dry run over several options, a shared file's bytes go to whichever option deletes its last link] → totals are right. The per-option split may vary from run to run.
