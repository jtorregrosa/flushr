## MODIFIED Requirements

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
