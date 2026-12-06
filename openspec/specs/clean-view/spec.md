# clean-view Specification

## Purpose
The Clean view is the main screen of the desktop app: it measures what can be removed, lets the owner choose sources and options, and shows the receipt of what a flush would free before anything is deleted.

## Requirements

### Requirement: The view model is built from the catalog and the scan
The app SHALL build the Clean view from the catalog, the latest scan report and the remembered selections. Sources SHALL be grouped by category in catalog order; each source SHALL carry its options with their sizes, risk tags and selection, its derived row state and its detail text. Absent sources SHALL be hidden when *Show only installed apps* is on, except the System source.

#### Scenario: Selected total
- **WHEN** Chrome has `cache` (300 MiB) selected and `cookies` (2 MiB) not selected
- **THEN** the Chrome row is on, its size is 300 MiB, and the view total includes 300 MiB and not the cookies

#### Scenario: Category totals
- **WHEN** the browsers group has 1.2 GiB available of which 900 MiB selected
- **THEN** its group header shows `900 MiB / 1.2 GiB` and the spill bar segment for browsers is split in the same proportion

#### Scenario: Absent source hidden
- **WHEN** the scan found nothing for Opera and *Show only installed apps* is on
- **THEN** Opera is not listed

### Requirement: Selections follow the derived row toggle and are remembered
Turning a row on or off and toggling an option SHALL follow the catalog selection rules, return the updated view and save the selections to `selections.json`. Remembered selections SHALL be applied at the next start; sources without a remembered selection SHALL use the safe defaults. Unsupported options SHALL not be selectable.

#### Scenario: Row toggled on for the first time
- **WHEN** the owner turns on the Chrome row with no remembered selection
- **THEN** exactly the options on by default are selected and the selection is saved

#### Scenario: Selection survives a restart
- **WHEN** the owner turns off Chrome `cache` and restarts the app
- **THEN** Chrome `cache` is still off

### Requirement: The app scans on its own and reports progress
The app SHALL start a scan only when the owner asks for one, and on its own only after a real flush and after a Settings change that rebuilds the sources once a scan has run; it SHALL NOT scan when the window opens. Scans SHALL run on a background thread. While scanning, it SHALL emit progress with options finished, options total, files and bytes found so far (including the partial counts of options still running), the source and option being read, the hero sentence and the status line, at most one event every 80 ms and a last one when the scan goes quiet; the view SHALL be in the Scanning state and SHALL draw each progress event as it arrives (hero figure, progress bar, options label, sentence, status bar and a busy dot on the row being read). When the scan ends it SHALL emit the new view. A second scan request while scanning SHALL be ignored; a cancel request SHALL stop the scan and keep the previous results.

#### Scenario: No scan at startup
- **WHEN** the app starts
- **THEN** no scan runs, the view is in the Idle state, and a presence check that stops at the first item of each source lists the installed apps without measuring them

#### Scenario: Progress then result
- **WHEN** a scan of 10 options runs
- **THEN** progress events report increasing finished counts up to 10 and a final view event carries the results with state Ready

#### Scenario: Where the scan is
- **WHEN** the scan is reading the Cache option of Google Chrome and has found 3,208 files
- **THEN** the hero sentence reads *Reading Google Chrome · Cache — 3,208 files so far.* and the Google Chrome row shows the busy dot

#### Scenario: Live figures
- **WHEN** a progress event arrives with 1.2 GiB found
- **THEN** the hero figure reads 1.2 GiB without waiting for the scan to end

#### Scenario: Cancelled scan
- **WHEN** the owner cancels a scan that has finished 4 of 10 options
- **THEN** the view returns to the results of the previous scan, or to the Idle state when there were none

### Requirement: Layout states
The Clean view SHALL show the Idle state before any scan (the installed sources listed with their toggles and unknown sizes `—`, hero `0 B` in secondary text with *NOT SCANNED*, a sentence inviting a scan, a Scan button in the receipt, Flush hidden, status Ready), the Scanning state while a scan runs with no previous results (hero counting up, rows appearing as sources finish, Flush disabled, status Busy), the Empty state when nothing is selected or nothing was found (total `0 B`, an explanatory sentence, Flush disabled, status Ready), and the Ready state otherwise (Flush enabled showing the selected total).

#### Scenario: Not scanned
- **WHEN** the app opens
- **THEN** the hero reads *NOT SCANNED*, every installed source is listed with its toggle and size `—`, the receipt offers *Scan*, and pressing it starts a scan

#### Scenario: Nothing found
- **WHEN** the scan finishes without any item
- **THEN** the hero shows `0 B`, the sentence says there is nothing to flush, and the Flush button is disabled

#### Scenario: Ready
- **WHEN** 9.47 GiB is selected
- **THEN** the hero shows `9.47` with unit `GiB` and the Flush button reads `Flush 9.47 GiB`

### Requirement: Sizes use the configured units
Every size in the view SHALL be formatted with the unit system from the settings, with three significant digits, matching `flushr_core::size`.

#### Scenario: SI units
- **WHEN** the units setting is `si` and 1,500,000 bytes are selected
- **THEN** the total reads `1.50 MB`

### Requirement: Rows expand inline one at a time
Clicking a source row anywhere but its toggle, activating its chevron or pressing Enter on a focused row SHALL expand its options below it; doing it again SHALL collapse them, and expanding another row SHALL collapse the first. Only a click on the row's toggle (or Space on the focused row) SHALL switch the source. Clicking an option line SHALL still switch the option, since it has nothing to expand. Option lines SHALL always show their risk tag; a source row SHALL show the risk tag of its most severe selected option only.

#### Scenario: Click expands
- **WHEN** the owner clicks the Chrome row name
- **THEN** Chrome's options are shown and the Chrome row stays on

#### Scenario: Click on the toggle switches
- **WHEN** the owner clicks the Chrome row toggle
- **THEN** the Chrome row switches off and its options stay collapsed

#### Scenario: One open row
- **WHEN** Chrome is expanded and the owner expands Firefox
- **THEN** Firefox's options are shown and Chrome's are hidden

#### Scenario: Row risk tag
- **WHEN** Chrome `cookies` (SIGNS OUT, caution) is selected
- **THEN** the Chrome row shows `SIGNS OUT`; when it is deselected the tag disappears from the row but stays on the option line

### Requirement: The view is usable from the keyboard
The source list SHALL be a single tab stop with arrow keys moving between rows and options, Space toggling the focused row or option, Enter expanding or collapsing the focused row, and Ctrl+Enter requesting a flush (Shift+Ctrl+Enter a dry run) when Flush is enabled. Focus SHALL be visible with the `state/focus` ring and every control SHALL have an accessible name.

#### Scenario: Toggle with Space
- **WHEN** the Chrome row has focus and the owner presses Space
- **THEN** the Chrome row toggles exactly as if its switch had been clicked

#### Scenario: Flush shortcut disabled when empty
- **WHEN** nothing is selected and the owner presses Ctrl+Enter
- **THEN** no flush is requested

### Requirement: Notices explain what was left out
The view SHALL list a notice when sources need administrator rights and the app is not elevated, with a *Restart as administrator* action that relaunches the app elevated with only the `--elevated-restart` argument, and a notice for each source blocked because its application is running.

#### Scenario: Admin notice
- **WHEN** the app runs unelevated and the System source has admin-only options
- **THEN** a notice row says those options need administrator rights and offers *Restart as administrator*

#### Scenario: Elevated
- **WHEN** the app already runs elevated
- **THEN** no administrator notice is shown

### Requirement: Themes and motion
The view SHALL follow the theme setting (`system`, `paper`, `ink`), let the owner cycle it from the status bar and save the choice, and SHALL disable counting and transition animation when the system asks for reduced motion.

#### Scenario: Theme toggle
- **WHEN** the theme is `paper` and the owner activates the theme toggle
- **THEN** the view switches to Ink, the status bar reads `Ink` and the setting is saved as `ink`

### Requirement: Deep options that are off are not scanned
A scan SHALL leave out every option with a deep search that the remembered selections leave off (its source off, or the option off). After that scan such an option SHALL show an unknown size, its source SHALL stay listed with `· not scanned` after its detail text, and a flush SHALL ignore it. The next scan with the option on SHALL measure it.

#### Scenario: Deep scan off
- **WHEN** Expert mode is on, the Deep scan source is off and the owner scans
- **THEN** the profile is not walked, the Deep scan row reads `0 of 9 on · not scanned` with an unknown size, and the other sources show their results

#### Scenario: Turned on after the scan
- **WHEN** the owner turns Deep scan on after that scan
- **THEN** its size stays unknown until the next scan, which measures it

### Requirement: Progress names the volume being indexed
While a scan indexes a volume and no option is being read, the hero sentence SHALL read *Indexing C: so folders read faster…* (with that volume's drive). While a volume is indexed, the status line SHALL start with *Scanning · indexing C:*, followed by the option and file counts.

#### Scenario: Indexing before the first walk
- **WHEN** the scan is indexing `C:` and every option that started has finished
- **THEN** the hero sentence reads *Indexing C: so folders read faster…* and the status line reads *Scanning · indexing C: · 4 of 20 options · 312 files*
