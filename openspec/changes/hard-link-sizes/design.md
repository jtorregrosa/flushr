## Context

The NTFS index (`index.rs`) reads every `$FILE_NAME` attribute of the master file table and groups names by parent folder. A record with several long names under folders is a file with several hard links. Short (DOS) names are aliases of a long name, not links. The walk outside the index (`std::fs`) does not see link counts without opening each file.

## Goals / Non-Goals

**Goals:**
- An option's size counts what deleting its items frees: a hard-linked file counts when every link is deleted, and once.
- No extra I/O: the information comes from the index the scan already builds.

**Non-Goals:**
- Exact sizes without the index. Opening every file of a large store to read its link count would slow the scan of every walk. Unelevated dev builds keep logical sizes.
- Counting across options. If one option holds one link and another option holds the other, neither counts the file. The receipt adds option sizes, so this errs on the side of promising less.
- conda (not installed here).

## Decisions

- **Link count from the index.** `merge` counts, per record, the listed names that are not DOS names. `Node` gains `links: u16`. A `Found` for a file with more than one link carries `HardLinks { volume, record, count }`; everything else carries `None`.
- **Settled at the end of an option.** The collector pushes a linked file with 0 bytes and remembers its record, its size, how many of its links it saw and the index of the first item. After the option's actions run, `settle_links` gives the first item the size when all links were seen, and adds it to the option's bytes once. Items stay in order; their files count is unchanged (every link is a path the flush deletes).
- **Only deletions.** A linked file under another operation keeps its bytes as today (they already count 0 toward the option).
- **Plain delete rules, not a program.** pnpm and Bun document deleting their cache folders (`rm -rf ~/.bun/install/cache`; pnpm re-populates its store). Running `pnpm store prune` is not possible under ADR 0012 here: pnpm runs through corepack's JavaScript shim on the owner's machine. Both caches hold a `links` folder for the global virtual store; projects that use it need an install again, which each warning says.

## Risks / Trade-offs

- [A project's `node_modules` lies inside the store's folder] → it would count as all links present; pnpm and Bun never put projects there.
- [Link count overflows `u16`] → saturates; such a file never has all its links in one option and counts 0, which promises less.
- [Without the index sizes overstate] → documented in the spec; release builds always run elevated and use the index (ADR 0010).
