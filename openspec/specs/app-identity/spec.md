# app-identity Specification

## Purpose
Defines how flushr identifies itself to the user: the app icon Windows shows wherever the app appears, and the mark at the start of the top bar.

## Requirements

### Requirement: App icon
The executable, the window, the taskbar button, the installer and the Start menu and desktop shortcuts SHALL show the flushr icon: the mark (three square bars, the middle one lime, shifted right, ending in a step and pixel squares) on a dark rounded plate.

#### Scenario: Installed app in the taskbar
- **WHEN** the installed app is running
- **THEN** its taskbar button shows the flushr icon, not the Tauri default or the earlier receipt icon

#### Scenario: Installer
- **WHEN** the owner opens the installer
- **THEN** the installer file and its window show the flushr icon

### Requirement: Small icon sizes are drawn for the pixel grid
The Windows icon SHALL hold frames of 16, 24, 32, 48, 64 and 256 px. The 16, 24 and 32 px frames SHALL be drawn on their own pixel grid, not scaled down from the large icon, so every bar edge falls on a whole pixel.

#### Scenario: 16 px frame
- **WHEN** Windows shows the icon at 16 px (title of an Explorer list, notification area)
- **THEN** the three bars and the lime bar are distinct, with edges that fall on whole pixels and no blurred rows

### Requirement: Top bar mark
The top bar SHALL start with the flushr lockup (mark and name) in one colour, `text/primary`, drawn for its size. It SHALL carry no lime, SHALL expose the accessible name `flushr`, and SHALL stay part of the window drag region.

#### Scenario: Clean screen
- **WHEN** the Clean screen is shown
- **THEN** the top bar shows the one-colour lockup and the Flush button is still the only lime on screen

#### Scenario: Screen reader
- **WHEN** a screen reader reads the top bar
- **THEN** it announces `flushr` once for the lockup

#### Scenario: Drag from the mark
- **WHEN** the owner drags the window by the lockup
- **THEN** the window moves, as it does from the empty part of the top bar

#### Scenario: Theme switch
- **WHEN** the theme changes between Paper and Ink
- **THEN** the lockup takes the new theme's `text/primary` without reloading
