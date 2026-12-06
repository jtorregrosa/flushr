## MODIFIED Requirements

### Requirement: The page lists every setting in six sections
The page SHALL show a section index and the sections *General* (theme, size units, language, remember window), *Cleaning* (show only installed apps, close after flushing, confirm risky flushes), *Cookies to keep*, *Custom locations*, *Updates* (check for updates, include beta releases, community cleaners) and *Advanced* (debug log). Choosing an index entry SHALL scroll to its section.

#### Scenario: Index navigation
- **WHEN** the owner chooses *Updates* in the index
- **THEN** the *Updates* section scrolls into view

#### Scenario: No Expert mode
- **WHEN** the owner opens the *Cleaning* section
- **THEN** there is no *Expert mode* switch
