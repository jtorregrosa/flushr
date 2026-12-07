# flush-view Specification

## Purpose
The flush flow of the desktop app: confirming a flush, watching the receipt print while files go, cancelling, and reading the sealed receipt with what was freed and what was skipped.

## Requirements

### Requirement: A flush runs only what the scan found and the receipt selects
The app SHALL flush the selected, supported options of the latest scan through the deletion plan of the flush engine, with protected paths refused, running applications re-checked right before acting, and the cookies-to-keep list honoured. It SHALL run one flush or scan at a time.

#### Scenario: Running application skipped
- **WHEN** Chrome was closed at scan time and is running when the flush starts
- **THEN** its options are not touched, the receipt marks them `skipped` and the reason names the process

#### Scenario: Busy
- **WHEN** a scan or a flush is running and another flush is requested
- **THEN** the request is refused and nothing changes

### Requirement: Risky receipts need confirmation
The app SHALL refuse to start a real flush whose selection includes an `IRREVERSIBLE` option unless the request is confirmed; a dry run deletes nothing and needs no confirmation. The UI SHALL confirm by a completed 1.5 s hold of the Flush button (or of Ctrl+Enter), or, when Settings choose *Type to confirm*, by typing `flush`. Receipts without such options SHALL flush at once.

#### Scenario: Early release
- **WHEN** the owner releases the hold before 1.5 s
- **THEN** nothing is flushed and the button returns to *Hold to flush*

#### Scenario: Unconfirmed request
- **WHEN** the backend receives a flush request for a risky receipt without confirmation
- **THEN** it refuses with a message and deletes nothing

#### Scenario: Safe receipt
- **WHEN** the receipt has no `IRREVERSIBLE` option and the owner presses Ctrl+Enter
- **THEN** the flush starts immediately

### Requirement: Flushing shows live progress and can be cancelled
While a flush runs the view SHALL be in the `flushing` state: the list is locked, the hero shows the freed amount against the planned amount with a percentage and elapsed time, the receipt prints one line per finished option, and the button reads *Cancel*. Esc or the button SHALL cancel at the next item; what is already gone stays on the receipt. Under reduced motion the counter SHALL change in steps without animation.

#### Scenario: Progress
- **WHEN** an option finishes
- **THEN** the receipt gains its line with the freed size and the hero figure increases

#### Scenario: Cancel
- **WHEN** the owner presses Esc during a flush
- **THEN** the flush stops, the view goes to `done` with the work done so far and the eyebrow says it was cancelled

### Requirement: Done and Error seal the receipt
When a flush ends the view SHALL show the sealed receipt: the freed figure on the highlighter, files removed and time, what is left, one line per option, and *Scan again*. If any source was skipped or any item failed the state SHALL be `error`, the eyebrow SHALL say so, each skipped source SHALL be listed with its reason, and a retry action SHALL name what it retries. A dry run SHALL say that nothing was deleted.

#### Scenario: Clean finish
- **WHEN** every selected option finished without failures
- **THEN** the state is `done`, the eyebrow reads `Flushed` and the button reads *Scan again*

#### Scenario: Partial finish
- **WHEN** Chrome was running and the rest finished
- **THEN** the state is `error`, the eyebrow reads `Flushed with 1 error`, the Chrome line reads `skipped`, and the retry action reads `Retry Chrome · cache`

#### Scenario: Dry run
- **WHEN** a dry run finishes
- **THEN** the sentence says that nothing was deleted and the numbers are what would have been freed

### Requirement: A finished flush refreshes the numbers
After a flush that deleted something the app SHALL rescan so the Clean view shows what is left, and *Scan again* SHALL return to the Clean view. While the receipt is sealed the source list SHALL stay usable: rows expand, and changing a selection SHALL close the sealed receipt and return to the Clean view with the sizes of the rescan. Only a running flush locks the list.

#### Scenario: Scan again
- **WHEN** the owner presses *Scan again* on the Done screen
- **THEN** the Clean view appears in its scanning or ready state with fresh sizes

#### Scenario: Switching a source after a flush
- **WHEN** the receipt is sealed and the owner switches off Microsoft Edge
- **THEN** the Clean view returns in its ready state, Edge is off and the receipt lists the selection again

#### Scenario: Expanding a row after a flush
- **WHEN** the receipt is sealed and the owner opens the Google Chrome row
- **THEN** its options are listed and the receipt stays sealed
