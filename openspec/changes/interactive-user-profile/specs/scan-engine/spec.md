## ADDED Requirements

### Requirement: Rules resolve against the signed-in user
When the account signed in to the app's Windows session differs from the account the process runs as, environment references SHALL resolve against the signed-in user's profile: `%UserProfile%`, `%AppData%`, `%LocalAppData%`, `%LocalAppDataLow%`, `%Temp%`, `%Tmp%`, `%Documents%`, `%UserName%`, `%HomeDrive%` and `%HomePath%`. Registry keys under `HKCU` SHALL be read from that user's hive. When both accounts are the same, or the signed-in user's profile cannot be read, the process environment SHALL be used unchanged.

#### Scenario: Another account approved the prompt
- **GIVEN** user `ana` is signed in and administrator `admin` approved flushr's elevation prompt
- **WHEN** the path `%LocalAppData%\npm-cache` is expanded
- **THEN** it yields `ana`'s local app data folder, not `admin`'s

#### Scenario: Registry under the signed-in user
- **GIVEN** user `ana` is signed in and the process runs as `admin`
- **WHEN** a `winreg` action names `HKCU\Software\Demo`
- **THEN** the key is looked up in `ana`'s hive

#### Scenario: Same account
- **WHEN** the signed-in user is the account the process runs as
- **THEN** paths and `HKCU` resolve exactly as from the process environment
