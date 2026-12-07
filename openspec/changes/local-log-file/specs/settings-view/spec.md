# Spec Delta

## ADDED Requirements

### Requirement: The Debug log row names the log folder
The *Debug log* row in *Advanced* SHALL say that it adds detailed messages, file paths included, to the log, SHALL name the folder where the log is kept, and SHALL apply as soon as it is switched, without asking for a restart.

#### Scenario: Log folder shown
- **WHEN** the owner opens the *Advanced* section
- **THEN** the *Debug log* row names the log folder, for example `C:\Users\me\AppData\Local\jtorregrosa\flushr\data\logs`

#### Scenario: No restart
- **WHEN** the owner turns *Debug log* on
- **THEN** no restart is asked for and the next log messages include debug detail
