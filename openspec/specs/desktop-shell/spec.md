# desktop-shell Specification

## Purpose
Defines process-level behavior of the flushr desktop app on Windows: how many instances run, how the window is sized and restored, and which content the window may load.

## Requirements

### Requirement: Single instance
The app SHALL run as a single instance per user. Launching it again SHALL restore and focus the existing window instead of starting a second process.

#### Scenario: Second launch
- **GIVEN** flushr is running and minimized
- **WHEN** the user launches flushr again
- **THEN** the existing window is restored and focused, and no second window appears

### Requirement: Window geometry
The main window SHALL open at 1280×800 on first run, SHALL NOT shrink below 960×600, and SHALL reopen with the size and position it had when last closed.

#### Scenario: Remembered geometry
- **GIVEN** the user resized and moved the window, then closed the app
- **WHEN** the app is started again
- **THEN** the window opens with the previous size and position

### Requirement: Local content only
The window SHALL load only the bundled UI. Remote scripts, styles, frames and connections other than the app's own IPC SHALL be blocked by the content security policy.

#### Scenario: Remote script blocked
- **WHEN** the UI attempts to load a script from a remote origin
- **THEN** the load is refused

### Requirement: Theme follows the system by default
The UI SHALL use the Paper (light) theme or the Ink (dark) theme according to the operating system color preference until the user picks a theme.

#### Scenario: Dark system
- **GIVEN** Windows is set to dark mode and the user has not picked a theme
- **WHEN** the window opens
- **THEN** the UI uses the Ink theme

### Requirement: Custom title bar
The main window SHALL have no native decorations. The top bar SHALL act as the title bar: dragging its empty area SHALL move the window, double-clicking it SHALL maximize or restore the window, and it SHALL end with minimize, maximize/restore and close buttons. The window SHALL stay resizable from its edges.

#### Scenario: Maximize and restore
- **WHEN** the owner clicks the maximize button
- **THEN** the window fills the work area and the button changes to restore

#### Scenario: Close
- **WHEN** the owner clicks the close button
- **THEN** the app closes as it does with `Alt+F4`

### Requirement: Release builds run as administrator
The release executable SHALL declare `requireAdministrator` in its application manifest, so Windows asks for consent before it starts. Development and test builds SHALL keep the default manifest and run unelevated. Every way the installed app is started (the installer's *Run flushr* box, the relaunch after an update, and the Start menu and desktop shortcuts) SHALL end with flushr running elevated, after the consent prompt where the starting process is unelevated.

#### Scenario: Release start
- **WHEN** the installed app is started from the Start menu
- **THEN** Windows shows the consent prompt and the app runs elevated

#### Scenario: Desktop shortcut
- **WHEN** the desktop shortcut is opened
- **THEN** Windows shows the consent prompt and the app runs elevated

#### Scenario: Installer finish page
- **WHEN** an unelevated user finishes the installer with *Run flushr* checked
- **THEN** Windows shows the consent prompt and the app runs elevated

#### Scenario: Relaunch after an update
- **WHEN** *Install and restart* installs a newer version
- **THEN** the new installer runs elevated, as the app was, and starts the app elevated again without another prompt

#### Scenario: Development run
- **WHEN** `pnpm dev` starts the app from an unelevated terminal
- **THEN** the app runs unelevated and scans by walking folders
