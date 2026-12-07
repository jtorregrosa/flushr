## Why

After a flush the sealed receipt stays until *Scan again*, and the source list is locked (`inert`) the whole time, even after the automatic rescan has refreshed the sizes. On a real run the owner could not expand a row or switch a source and saw no reason why: the list looks normal but ignores clicks.

## What Changes

- In the `done` and `error` states the source list is usable: rows expand, toggles work. Only a running flush locks it.
- Changing a selection closes the sealed receipt and returns to the Clean view with the sizes of the rescan (the backend already does this: a selection change leaves a finished flush).

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `flush-view`: the sealed receipt no longer locks the source list; a selection change closes it.

## Impact

- `ui/src/App.svelte` (`locked` only while flushing) and a component test. No backend or API change.
