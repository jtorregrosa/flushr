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

The top bar SHALL start with the flushr lockup in one colour, `text/primary`, drawn for its size: the name first, then the mark after it on the same baseline. It SHALL carry no lime, SHALL expose the accessible name `flushr`, and SHALL stay part of the window drag region.

#### Scenario: Clean screen

- **WHEN** the Clean screen is shown
- **THEN** the top bar shows the one-colour lockup and the Flush button is still the only lime on screen

#### Scenario: Name before the mark

- **WHEN** the top bar is shown
- **THEN** the name `flushr` comes first and the mark follows it to the right, its pixels pointing away from the name

#### Scenario: Screen reader

- **WHEN** a screen reader reads the top bar
- **THEN** it announces `flushr` once for the lockup

#### Scenario: Drag from the mark

- **WHEN** the owner drags the window by the lockup
- **THEN** the window moves, as it does from the empty part of the top bar

#### Scenario: Theme switch

- **WHEN** the theme changes between Paper and Ink
- **THEN** the lockup takes the new theme's `text/primary` without reloading

### Requirement: Top bar mark follows the app's activity

The top-bar lockup SHALL animate according to what the app is doing, in one colour and without lime: Boot once when the window opens; Index while a volume is being indexed; Scan while any other part of a scan runs; Flush while a flush runs; Done once when a flush finishes; and the still lockup otherwise. A state that arrives during Boot SHALL start when Boot ends.

#### Scenario: Start-up

- **WHEN** the window opens
- **THEN** the lockup plays Boot once (bars draw, the middle bar slides out, the four pixels break off in order, the name appears) and then shows the state of the app

#### Scenario: Indexing C:

- **WHEN** a scan is indexing a volume
- **THEN** the lockup plays Index until the index is ready, then Scan while the scan continues

#### Scenario: Scan

- **WHEN** a scan runs and no volume is being indexed
- **THEN** the four pixels leave the stack one after another and come back, in a loop, until the scan ends

#### Scenario: Flush

- **WHEN** a flush runs
- **THEN** the pixels and then the middle bar in blocks break off in a loop, and the middle bar never shows a seam between blocks

#### Scenario: Flush finishes

- **WHEN** a flush finishes cleanly
- **THEN** the lockup plays Done once and ends on the still lockup

#### Scenario: Nothing running

- **WHEN** the app is idle, ready, empty or showing an error
- **THEN** the lockup is still and identical to the static lockup

#### Scenario: Lime rule

- **WHEN** the lockup animates on the Clean screen
- **THEN** it stays in `text/primary` and the Flush button is still the only lime on screen

### Requirement: The four pixels move as one group

In every motion, the step and the three squares SHALL follow one pattern, staggered in one order, so the step never moves on its own timing.

#### Scenario: Scan with the step

- **WHEN** the lockup plays Scan
- **THEN** the step leaves the stack first, with the same steps, fade and duration as the squares that follow it

### Requirement: The animated mark stays decorative

The animated lockup SHALL keep the accessible name `flushr`, stay part of the window drag region, and SHALL NOT announce state changes to assistive technology; the status bar remains the place that reports activity.

#### Scenario: Screen reader during a scan

- **WHEN** a screen reader reads the top bar while the lockup plays Scan
- **THEN** it announces `flushr` once and nothing about the motion

### Requirement: Top bar mark honours reduced motion

When the system asks for reduced motion, the top-bar lockup SHALL NOT move or change size: Boot and Done SHALL be skipped, and Index, Scan and Flush SHALL only fade the four pixels in turn.

#### Scenario: Reduced motion during a scan

- **WHEN** `prefers-reduced-motion: reduce` is set and a scan runs
- **THEN** the bars stay still and only the four pixels fade in and out in turn

#### Scenario: Reduced motion at start-up

- **WHEN** `prefers-reduced-motion: reduce` is set and the window opens
- **THEN** the lockup appears still at once, with no Boot
