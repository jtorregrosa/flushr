## ADDED Requirements

### Requirement: Custom title bar
The main window SHALL have no native decorations. The top bar SHALL act as the title bar: dragging its empty area SHALL move the window, double-clicking it SHALL maximize or restore the window, and it SHALL end with minimize, maximize/restore and close buttons. The window SHALL stay resizable from its edges.

#### Scenario: Maximize and restore
- **WHEN** the owner clicks the maximize button
- **THEN** the window fills the work area and the button changes to restore

#### Scenario: Close
- **WHEN** the owner clicks the close button
- **THEN** the app closes as it does with `Alt+F4`
