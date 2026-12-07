## MODIFIED Requirements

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
