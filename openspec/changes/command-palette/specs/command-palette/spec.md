## Purpose
The command palette is the keyboard way into flushr: it finds any source or option by a few typed letters and runs the common actions without leaving the keys.

## ADDED Requirements

### Requirement: The palette opens and closes from the keyboard
The app SHALL open the command palette with `Ctrl K` (`Cmd K` on macOS builds) or a click on the top-bar search field, on the Clean view and on Settings. `Esc` SHALL close it. While it is open, focus SHALL stay inside it, other global shortcuts SHALL be ignored and `Esc` SHALL NOT cancel a scan or flush behind it. Closing SHALL return focus to the element that had it before.

#### Scenario: Open and close
- **WHEN** the owner presses `Ctrl K`
- **THEN** a dialog named *Command palette* opens with the input focused
- **AND** pressing `Esc` closes it and focus returns to where it was

#### Scenario: Esc does not cancel a flush
- **WHEN** a flush is running, the palette is open and the owner presses `Esc`
- **THEN** only the palette closes and the flush continues

### Requirement: Search is fuzzy over sources, options and actions
Typing SHALL filter results by matching the typed letters, in order, against the label and detail of every source, option and action, case-insensitively, best match first. Results SHALL be grouped as *Sources* (sources and options, at most six) and *Actions*. A source result SHALL show its category and detail and its size; an option result SHALL read `Source · Option`. An empty query SHALL list the actions first and then the first six sources. A query that matches nothing SHALL say so.

#### Scenario: Letters in order
- **WHEN** the owner types `rec`
- **THEN** *Recycle Bin* is listed under Sources with its category and size

#### Scenario: Option result
- **WHEN** the owner types `ffc`
- **THEN** *Firefox · Cache* is listed with its category and size

#### Scenario: No match
- **WHEN** the owner types letters that match nothing
- **THEN** the panel says *No results* and Enter does nothing

### Requirement: Keyboard navigation and activation
`Down` and `Up` SHALL move the highlight through the results and wrap around; typing SHALL reset it to the first result; `Enter` SHALL run the highlighted result and close the palette. Clicking a result SHALL do the same. The highlighted result SHALL be exposed to assistive technology as the active descendant of a combobox that controls a listbox.

#### Scenario: Wrap
- **WHEN** the highlight is on the last result and the owner presses `Down`
- **THEN** it moves to the first result

### Requirement: Source results reveal the source
Running a source or option result SHALL close the palette, show the Clean view, expand the source row and move focus to it. It SHALL NOT change any selection.

#### Scenario: Reveal from Settings
- **WHEN** the owner opens the palette on Settings and runs *Recycle Bin*
- **THEN** the Clean view shows with the Recycle Bin row expanded and focused

### Requirement: Actions
The palette SHALL offer *Scan again*, *Flush selection* (`Ctrl ⏎`), *Dry run* (`Shift Ctrl ⏎`), *Open Settings* (`Ctrl ,`) on the Clean view or *Back to the Clean view* on Settings, and *Switch theme*. An action that cannot run SHALL NOT be listed: *Scan again* while a scan or flush runs; *Flush selection* and *Dry run* unless the receipt is ready; *Flush selection* when the receipt holds an irreversible item (those flushes need the confirmation in the receipt). Running an action SHALL do exactly what its shortcut or button does.

#### Scenario: Flush from the palette
- **WHEN** the receipt is ready and safe and the owner runs *Flush selection*
- **THEN** the flush starts as with `Ctrl ⏎`

#### Scenario: Risky receipt
- **WHEN** the receipt includes an irreversible option
- **THEN** *Flush selection* is not listed and *Dry run* still is

#### Scenario: Busy
- **WHEN** a scan is running
- **THEN** *Scan again*, *Flush selection* and *Dry run* are not listed
