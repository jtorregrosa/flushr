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
