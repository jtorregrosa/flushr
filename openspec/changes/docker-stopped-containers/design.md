## Context

`docker container prune` removes every container that is not running. The df answer (API 1.44) lists containers with `State` and `SizeRw`. Options of a flush ran in parallel, so two Docker options could hit the engine at once, and nothing ordered containers before images.

## Decisions

- **States.** `created`, `exited` and `dead` are the states a container prune removes; `running`, `paused` and `restarting` are kept and not counted. A missing `SizeRw` counts as 0.
- **Estimate.** The option counts only the containers' own writable layers. The images they free are counted by *Unused images* only after the flush, through the engine's `SpaceReclaimed`. The scan does not know the selection, so counting them in either option would mislead when the other is off.
- **Ordering in the executor, not in Docker code.** Native-only options of one source share one lane and run in plan order; everything else stays parallel. The rule file lists `stopped_containers` first. This also serialises Docker prunes, which the engine would refuse when concurrent, and the virtual-disk compactions, which compete for the same disk.
- **Risk.** `IRREVERSIBLE` danger and off by default, like anonymous volumes: a stopped container can hold files someone wrote inside it.

## Risks / Trade-offs

- A source with several slow native options now takes the sum of their times instead of the longest. Only Docker and the virtual disks have more than one, and their requests are serialised by the tools anyway.
