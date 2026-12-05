## Context

`Searcher::deep` called `list_below(root)` for every deep action. `Scanner::scan` runs options with rayon, so the 9 deep options (12 actions) walked the profile concurrently, each collecting the full listing (hundreds of thousands of entries) before filtering.

## Decisions

1. **Fork-join, not a shared lazy cell.** A `OnceLock` filled by the first deep option would block other rayon workers, and the walker's own `par_iter` may steal an outer task that waits on the same cell on the same thread (reentrant init, or every worker blocked). Instead `scan` partitions the selected options: `rayon::join(plain options, || { walk once; deep options })`. No thread ever waits on a lock.
2. **Rule order.** Results carry their index and are sorted after the join, so reports look as before.
3. **Problems once.** `DeepListing` keeps the walk's problems and an `AtomicBool`; the first deep action that reads it reports them.
4. **Presence.** `has_items` returns true at the first deep action. Walking roots there would cost a whole scan, and the Deep scan source is an Expert-only catalog entry, so it shows only where roots exist.

## Trade-off

Deep options start (and report progress) only after the walk; until then the hero names the other options or reads *Measuring what can go…*.
