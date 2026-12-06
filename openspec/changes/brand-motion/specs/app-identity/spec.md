## ADDED Requirements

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
