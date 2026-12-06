## Context

`Scanner::scan` builds the volume indexes, then runs plain options alongside the deep walk. Nothing is sent while the index builds, and the app only learns about it afterwards (`VolumeIndexed` maps to a quiet update).

## Decisions

- **Which options start early:** a plain option whose walk roots (already computed to choose the volumes to index) are empty. It cannot use the index, so it runs in a `rayon::join` with the index build. Everything else runs after, as before: the remaining plain options alongside the deep walk, then the deep options. When the scanner has no volumes, every plain option counts as early and the order is the same as before.
- **Event:** `ScanEvent::VolumeIndexing { volume }`, sent just before each volume is opened. `Indexes::build` takes a callback, so the index module stays free of channels.
- **App:** `ScanUpdate::Indexing { volume }` and `ScanUpdate::Indexed`. The live counts keep the volume being indexed. When no option is being read, the hero sentence reads *Indexing C: so folders read faster…*. While a volume is indexed, the status line starts with *Scanning · indexing C:*. An option being read still takes the sentence, because it is the more specific news.

## Risks / Trade-offs

- Early options compete with the index build for the thread pool. They are the light ones (no folder walks), so the build is barely slower, and the first progress arrives at once.
