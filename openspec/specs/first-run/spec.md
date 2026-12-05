# first-run Specification

## Purpose
The first time flushr opens it asks three short questions before or during the first scan: the browser used most, whether to keep the owner signed in, and whether to show expert options.

## Requirements

### Requirement: The first run asks three questions beside the running scan
Until the first run is done, the Clean view SHALL replace the source list with three questions: the browser used most, keeping the owner signed in, and showing expert options. The questions SHALL NOT start a scan; when the owner starts one, its progress SHALL stay visible in the hero and the status bar. The questions SHALL appear again only if `general.first_run_done` is false.

#### Scenario: First launch
- **WHEN** flushr starts with `general.first_run_done` false
- **THEN** the Clean view shows the three questions and no scan runs

#### Scenario: Already done
- **WHEN** `general.first_run_done` is true
- **THEN** the Clean view shows the source list and no questions

### Requirement: Answers apply at once and are remembered
Each answer SHALL be saved the moment it is given, without a Save button. The main browser SHALL be saved as `general.main_browser`, the expert answer as `cleaning.expert`. The *Continue* button SHALL save `general.first_run_done` and show the source list. It SHALL always be enabled so every question can be skipped.

#### Scenario: Choose a browser
- **WHEN** the owner picks Firefox as the main browser
- **THEN** `general.main_browser` is saved and Firefox is listed first in the Browsers group

#### Scenario: Skip everything
- **WHEN** the owner presses *Continue* without answering
- **THEN** `general.first_run_done` is saved, the settings keep their defaults and the questions do not return

### Requirement: The browser question offers the browsers the scan found
The browser question SHALL list the browser sources found by the last scan or, before any scan, by the presence check. Until the presence check answers it SHALL read *Detecting browsers…* and offer no choice.

#### Scenario: Browsers found
- **WHEN** the scan finishes and finds Chrome and Firefox
- **THEN** the question offers Chrome and Firefox

#### Scenario: Not scanned yet
- **WHEN** no scan has run
- **THEN** the question offers the installed browsers found by the presence check

### Requirement: Keeping the owner signed in opens the cookie picker
Answering *Yes* to the sign-in question SHALL open the cookies-to-keep picker of the Settings screen. Closing Settings SHALL return to the questions. Answering *No* SHALL change nothing.

#### Scenario: Yes
- **WHEN** the owner answers *Yes*
- **THEN** the Settings screen opens at *Cookies to keep* with the picker open

#### Scenario: Back to the questions
- **WHEN** the owner closes Settings
- **THEN** the first-run questions are shown again with their answers
