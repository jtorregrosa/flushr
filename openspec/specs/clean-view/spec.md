# clean-view Specification

## Purpose
The Clean view is the main screen of the desktop app: it measures what can be removed, lets the owner choose sources and options, and shows the receipt of what a flush would free before anything is deleted.

## Requirements

### Requirement: The view model is built from the catalog and the scan
The app SHALL build the Clean view from the catalog, the latest scan report and the remembered selections. Sources SHALL be grouped by category in catalog order; each source SHALL carry its options with their sizes, risk tags and selection, its derived row state and its detail text. A shared link group SHALL add its bytes to the selected total, to its first holder's source row and to that row's category when every holder is on: its option selected and, for a project artifact, the artifact chosen. Option sizes and available sizes SHALL NOT include shared groups. Absent sources SHALL be hidden when *Show only installed apps* is on, except the System source.

#### Scenario: Selected total
- **WHEN** Chrome has `cache` (300 MiB) selected and `cookies` (2 MiB) not selected
- **THEN** the Chrome row is on, its size is 300 MiB, and the view total includes 300 MiB and not the cookies

#### Scenario: Category totals
- **WHEN** the browsers group has 1.2 GiB available of which 900 MiB selected
- **THEN** its group header shows `900 MiB / 1.2 GiB` and the spill bar segment for browsers is split in the same proportion

#### Scenario: Absent source hidden
- **WHEN** the scan found nothing for Opera and *Show only installed apps* is on
- **THEN** Opera is not listed

#### Scenario: Store and projects together
- **GIVEN** a shared group of 40 MiB held by `pnpm/store` and a chosen `node_modules` artifact, with the store alone counting 60 MiB
- **WHEN** both are on
- **THEN** the pnpm row shows 100 MiB and the total includes it, and with the artifact off the row shows 60 MiB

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
The view SHALL list a notice when sources need administrator rights and the app is not elevated, with a *Restart as administrator* action that relaunches the app elevated with only the `--elevated-restart` argument, and a notice for each source blocked because its application is running. The running applications SHALL be checked again, without a scan, when the window gets the focus back and every 3 seconds while the view is ready and the window is visible, so the notices follow the applications that run now.

#### Scenario: Admin notice
- **WHEN** the app runs unelevated and the System source has admin-only options
- **THEN** a notice row says those options need administrator rights and offers *Restart as administrator*

#### Scenario: Elevated
- **WHEN** the app already runs elevated
- **THEN** no administrator notice is shown

#### Scenario: Application closed after the scan
- **WHEN** the scan found Chrome running, the owner closes Chrome and returns to flushr
- **THEN** the *SKIPPED* notice for Google Chrome disappears without a new scan

#### Scenario: Application started after the scan
- **WHEN** the view is ready and the owner starts Firefox
- **THEN** within a few seconds a *SKIPPED* notice for Firefox appears

#### Scenario: Nothing changed
- **WHEN** the running applications are checked again and they are the same as before
- **THEN** the view is not sent again

### Requirement: Themes and motion
The view SHALL follow the theme setting (`system`, `paper`, `ink`), let the owner cycle it from the status bar and save the choice, and SHALL disable counting and transition animation when the system asks for reduced motion.

#### Scenario: Theme toggle
- **WHEN** the theme is `paper` and the owner activates the theme toggle
- **THEN** the view switches to Ink, the status bar reads `Ink` and the setting is saved as `ink`

### Requirement: Progress names the volume being indexed
While a scan indexes a volume and no option is being read, the hero sentence SHALL read *Indexing C: so folders read faster…* (with that volume's drive). While a volume is indexed, the status line SHALL start with *Scanning · indexing C:*, followed by the option and file counts.

#### Scenario: Indexing before the first walk
- **WHEN** the scan is indexing `C:` and every option that started has finished
- **THEN** the hero sentence reads *Indexing C: so folders read faster…* and the status line reads *Scanning · indexing C: · 4 of 20 options · 312 files*

### Requirement: Project artifacts are chosen one by one
An artifact found by the project scan SHALL be on the receipt only when its kind (an option of the Projects source) is selected and, unless the owner switched it by hand, its project has not changed for more than `cleaning.project_idle_days`. A project whose last change is unknown counts as active. Hand switches SHALL be kept in memory, by folder, until flushr closes. Selected sizes in the Clean view SHALL count only the chosen artifacts, and a chosen artifact inside another chosen artifact of a selected kind SHALL count as part of the outer one only; available sizes count everything found.

#### Scenario: Idle project on, active project off
- **WHEN** the scan finds `node_modules` in a project unchanged for 90 days and in one changed today, with the default 30 days
- **THEN** the first is on the receipt, the second is not, and the Projects row reads `1 of 2 projects on`

#### Scenario: Hand switch wins
- **WHEN** the owner switches on the artifact of the active project and switches off the idle project
- **THEN** only the active project's artifact is on the receipt, also after a rescan

#### Scenario: Kind off
- **WHEN** the owner turns the `node_modules` kind off
- **THEN** no `node_modules` folder is on the receipt, whatever its project's activity or hand switch

#### Scenario: Incremental cache inside target
- **WHEN** a project's `target` (110 MiB) holds `debug\incremental` (45 MiB) and both kinds are on
- **THEN** the receipt counts 110 MiB for the project, and 45 MiB when only `rust_incremental` is on

### Requirement: The Projects row opens its own view
The Projects row in Developer tools SHALL open the Projects view instead of expanding (click or `Enter`). The view SHALL replace the hero and the source list while the receipt, Flush and the status bar stay. *Back* or `Esc` returns to the Clean view; an open project closes first. Besides the *Back* that replaces *Settings* in the top bar, the view's header SHALL start with a *‹ Back* button before its `PROJECTS` eyebrow.

#### Scenario: Content
- **WHEN** the Projects view is open after a scan
- **THEN** it shows the selected total, how many projects are idle, the folders to look in (`All fixed drives` when none is set) with *Add folder*, the idle threshold, one chip per kind and the projects grouped by folder with their artifacts

#### Scenario: Open and return
- **WHEN** the owner presses `Enter` on the Projects row, then `Esc`
- **THEN** the Projects view opens with the receipt beside it, and `Esc` returns to the Clean view with the Projects row focused

#### Scenario: Keyboard in the list
- **WHEN** a project row has focus
- **THEN** arrows move between rows, `Space` switches the project (all its artifacts), `Enter` opens its artifact lines and `Space` on an artifact line switches that folder

#### Scenario: Folders change
- **WHEN** the owner adds a folder to look in
- **THEN** it is saved in `cleaning.project_roots` and a scan starts

#### Scenario: Back from the header
- **WHEN** the Projects view is open and the owner clicks *‹ Back* in its header
- **THEN** the Clean view returns

### Requirement: Deep sources that are off are not scanned
A scan SHALL leave out every option with a deep search that the remembered selections leave off (its source off, or the option off). After that scan such an option SHALL show an unknown size, its source SHALL stay listed with `· not scanned` after its detail text, and a flush SHALL ignore it. The next scan with the option on SHALL measure it.

#### Scenario: Leftover files on by default
- **WHEN** the owner scans with the default selections
- **THEN** the three Leftover files options are measured with the rest

#### Scenario: Leftover files off
- **WHEN** the owner turns *Leftover files* off and scans
- **THEN** the profile is not walked, the *Leftover files* row ends with `· not scanned` and shows an unknown size, and the other sources show their results

#### Scenario: Turned on after the scan
- **WHEN** the owner turns *Leftover files* on after that scan
- **THEN** its size stays unknown until the next scan, which measures it

### Requirement: Sources the scan could not reach are skipped with a notice
When every option of a source failed in the last scan with an issue from a native command, the Clean view SHALL show a *SKIPPED* notice reading `<Source> is left alone: <reason>.`, with the probe's message as the reason. A source with only some options failing SHALL get no notice.

#### Scenario: Docker Desktop stopped
- **WHEN** the scan could not reach the Docker engine because Docker Desktop is not running
- **THEN** a *SKIPPED* notice reads `Docker engine is left alone: Docker Desktop is not running.`

#### Scenario: One option failed
- **WHEN** one native option of a source with several options failed
- **THEN** no notice is shown for that source
