## ADDED Requirements

### Requirement: Other tools' programs run as the signed-in user
A native command that runs another tool's program SHALL start it from an absolute path found at a fixed location, with fixed arguments passed as an array, without a shell, a window or input, and with a timeout after which flushr ends the process and fails the item. When flushr runs elevated, the program SHALL run with the desktop shell's token and that user's environment, never with flushr's elevated token; when flushr is not elevated, it SHALL start the program directly. An exit code other than 0 SHALL fail the item with `<tool> exited with code <n>`.

#### Scenario: Program fails
- **WHEN** the program exits with code 2
- **THEN** the item fails with `uv exited with code 2`

#### Scenario: Program hangs
- **WHEN** the program does not finish within its timeout
- **THEN** flushr ends it and the item fails with `uv did not finish in time and was stopped`

#### Scenario: Elevated flushr
- **WHEN** flushr runs elevated and runs a program
- **THEN** the program runs unelevated as the user who owns the desktop shell

### Requirement: uv prunes its own cache
The native command `flushr.uv.cache_prune` SHALL run `uv.exe cache prune`, with `uv.exe` found in `%UserProfile%\.local\bin` or `%UserProfile%\.cargo\bin` and never through `PATH`. The probe SHALL list one 0-byte item when uv and `%LocalAppData%\uv\cache` both exist and nothing otherwise. Running the command SHALL report as freed the drop, across the prune, in the bytes of cache files that have no other hard link. A dry run SHALL NOT run uv.

#### Scenario: Linked file
- **GIVEN** the cache holds an unused 1,000-byte file and a 300-byte file an environment also links
- **WHEN** a prune removes the unused file
- **THEN** the option reports 1,000 bytes freed

#### Scenario: uv not installed
- **WHEN** no `uv.exe` exists in those folders
- **THEN** the probe finds nothing and no item is listed
