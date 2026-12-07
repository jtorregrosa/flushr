# settings-view Specification

## Purpose
The Settings screen lets the owner change how flushr behaves, edit the cookies keep list and the custom locations, and see every change take effect at once, without a Save button.

## Requirements

### Requirement: The screen opens and closes from anywhere in the app
The app SHALL open the Settings screen from the *Settings* button in the top bar and from `Ctrl ,`, and SHALL return to the Clean view with `Esc` or the *Back* button, which replaces *Settings* while the screen is open. The section index SHALL also start with a *‹ Back* button above the `Settings` heading. Opening it SHALL NOT interrupt a running scan or flush.

#### Scenario: Open and return
- **WHEN** the owner presses `Ctrl ,` and then `Esc`
- **THEN** the Settings screen is shown and then the Clean view again

#### Scenario: A flush keeps running
- **WHEN** the owner opens Settings while a flush runs
- **THEN** the flush continues and its progress is shown again on return

#### Scenario: Back from the section index
- **WHEN** Settings is open and the owner clicks *‹ Back* above the section index
- **THEN** the Clean view returns

### Requirement: Settings apply as they are changed
Every control SHALL save its value as soon as it changes and show the stored value afterwards. A value the engine rejects SHALL leave the previous value in place and show the reason.

#### Scenario: Theme
- **WHEN** the owner picks *Ink* in *Theme*
- **THEN** the app switches to Ink at once and the choice is still *Ink* after a restart

#### Scenario: Rejected value
- **WHEN** a change is rejected by the settings engine
- **THEN** the control shows the previous value and an error line names the reason

### Requirement: The page lists every setting in six sections
The page SHALL show a section index and the sections *General* (theme, size units, language, remember window), *Cleaning* (show only installed apps, close after flushing, confirm risky flushes), *Cookies to keep*, *Custom locations*, *Updates* (check for updates, include beta releases, community cleaners) and *Advanced* (debug log). Choosing an index entry SHALL scroll to its section.

#### Scenario: Index navigation
- **WHEN** the owner chooses *Updates* in the index
- **THEN** the *Updates* section scrolls into view

#### Scenario: No Expert mode
- **WHEN** the owner opens the *Cleaning* section
- **THEN** there is no *Expert mode* switch

### Requirement: Changes that affect the catalog rescan
Changing *Custom locations* or *Community cleaners* SHALL rebuild the sources and, when a scan has already run, start a scan so the Clean view lists the new sources. Before the first scan it SHALL NOT start one; it SHALL re-run the presence check instead. Changing other settings SHALL NOT start a scan.

#### Scenario: Custom location added
- **WHEN** the owner adds a folder to *Custom locations* after a scan
- **THEN** a *Custom* source is listed after the rescan, off by default

#### Scenario: Not scanned yet
- **WHEN** the owner adds a folder before any scan
- **THEN** no scan starts

### Requirement: Cookies to keep is edited as one list of sites
The screen SHALL list the kept sites and their count, let the owner add a site by typing it or by choosing from the cookie hosts found in the browsers' databases, and remove a site with its remove button. A site covers its subdomains. A host already kept SHALL be marked in the picker. An invalid domain SHALL be refused with a message.

#### Scenario: Add by picking
- **WHEN** the owner chooses `github.com` in the picker
- **THEN** it appears in the list, the count increases and the keep list file contains it

#### Scenario: Remove
- **WHEN** the owner removes `github.com`
- **THEN** it leaves the list at once and cookies for that site are no longer kept

#### Scenario: Invalid domain
- **WHEN** the owner types a value that is not a domain
- **THEN** nothing is added and the reason is shown

### Requirement: Custom locations are edited as a list of folders and files
The screen SHALL list the custom locations with a kind note (*Folder*, *File*, *Missing* or *Protected*), let the owner add a folder or a file with the native picker, and remove one with its remove button. Locations SHALL be absolute. A location inside a protected place stays listed with the note *Protected*, because a flush always refuses it.

#### Scenario: Add a folder
- **WHEN** the owner chooses *Add folder* and picks `D:\Builds\obj`
- **THEN** the path is listed with the note *Folder* and saved

#### Scenario: Cancelled picker
- **WHEN** the owner closes the picker without choosing
- **THEN** the list is unchanged

#### Scenario: Protected path
- **WHEN** the owner adds a protected system path
- **THEN** it is listed with the note *Protected* and a flush leaves it alone

### Requirement: The Debug log row names the log folder
The *Debug log* row in *Advanced* SHALL say that it adds detailed messages, file paths included, to the log, SHALL name the folder where the log is kept, and SHALL apply as soon as it is switched, without asking for a restart.

#### Scenario: Log folder shown
- **WHEN** the owner opens the *Advanced* section
- **THEN** the *Debug log* row names the log folder, for example `C:\Users\me\AppData\Local\jtorregrosa\flushr\data\logs`

#### Scenario: No restart
- **WHEN** the owner turns *Debug log* on
- **THEN** no restart is asked for and the next log messages include debug detail
