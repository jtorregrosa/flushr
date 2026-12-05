## Context

`first-run` (archived) replaced the source list with three questions until `general.first_run_done` was set. The owner prefers the toggles from the first launch.

## Decisions

### Remove, don't hide
The panel, its store actions, the setting and the IPC field go. Keeping a dormant flag would leave a second code path in the Clean view with nothing to exercise it.

### `general.main_browser` goes with it
Its only control was the first-run question. Moving it to Settings would add a row the design does not have; removing it keeps the catalog order (System, then each browser as the catalog lists it). If the owner wants a "browser used most" again, it comes back as a Settings row with a Figma design first.

### Old settings files
`flushr-settings` ignores unknown keys when loading, so files written by earlier builds with `first_run_done` or `main_browser` load unchanged and lose those keys on the next save.

### Design
DESIGN.md and FIGMA.md drop the First run screen and state. The Figma frames are deleted when the Figwright plugin is reachable; otherwise FIGMA.md marks them as removed and the frames are deleted the next time the file is open.
