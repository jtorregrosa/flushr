## MODIFIED Requirements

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
