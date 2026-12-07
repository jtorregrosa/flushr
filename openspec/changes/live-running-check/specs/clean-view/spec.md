## MODIFIED Requirements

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
