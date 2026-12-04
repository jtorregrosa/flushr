# cookies-to-keep Specification

## Purpose
One list of domains whose cookies survive every flush, shared by all browsers with a cookie cleaner: how domains are normalized and matched, where the list is stored, how cookie hosts are listed for the picker, and how the command line edits it.

## Requirements

### Requirement: Domains are normalized
A domain added to the keep list SHALL be trimmed, stripped of leading dots and lower-cased. An entry that is empty after normalization or contains whitespace, `/` or `:` SHALL be rejected. The list SHALL hold each normalized domain once and keep them sorted.

#### Scenario: Leading dot and case
- **WHEN** the user adds ` .Mail.Google.COM `
- **THEN** the list contains `mail.google.com`

#### Scenario: URL rejected
- **WHEN** the user adds `https://example.com`
- **THEN** the entry is rejected and the list is unchanged

### Requirement: A kept domain keeps its subdomains
A cookie host SHALL be kept when, after removing leading dots and lower-casing, it equals a listed domain or ends with `.` followed by a listed domain.

#### Scenario: Subdomain kept
- **WHEN** the list contains `google.com`
- **THEN** cookies of `mail.google.com` and `.google.com` are kept and cookies of `notgoogle.com` are not

### Requirement: The keep list is stored as JSON
The keep list SHALL be stored in the flushr config folder as `cookies-to-keep.json`, a JSON array of strings, written atomically. A UTF-8 byte order mark SHALL be accepted. A missing file SHALL read as an empty list. A file that cannot be read, is not a JSON array of strings, or holds an invalid domain SHALL be reported as an error and SHALL NOT be treated as an empty list. The config folder SHALL be `FLUSHR_CONFIG_DIR` when set, else the per-user configuration folder for flushr.

#### Scenario: Missing file
- **WHEN** no `cookies-to-keep.json` exists
- **THEN** the keep list is empty and no error is reported

#### Scenario: Malformed file
- **WHEN** the file contains `{"keep": "google.com"}`
- **THEN** loading fails with an error naming the file

#### Scenario: Round trip
- **WHEN** the list `github.com, google.com` is saved and loaded again
- **THEN** the loaded list equals the saved list

### Requirement: Cookie hosts can be listed
flushr SHALL list the distinct cookie hosts stored in the cookie databases found by a scan, across every browser, normalized like domains, without modifying the databases. A database that cannot be read SHALL be reported and the others SHALL still be listed.

#### Scenario: Two browsers
- **WHEN** a Chromium database holds `.github.com` and a Firefox database holds `github.com` and `example.org`
- **THEN** the hosts listed are `example.org` and `github.com`

### Requirement: Command-line access
`flushr cookies hosts [--json]` SHALL scan the cookie options and print each host with a marker when it is kept. `flushr cookies keep [--add <domain>]... [--remove <domain>]... [--json]` SHALL apply the changes, save the list and print it; an invalid domain or an unreadable list SHALL exit with code 2 without saving.

#### Scenario: Add a domain
- **WHEN** the user runs `flushr cookies keep --add github.com --json` with an empty list
- **THEN** the output is `["github.com"]`, the file holds the same list and the exit code is 0

#### Scenario: Invalid domain
- **WHEN** the user runs `flushr cookies keep --add "a b"`
- **THEN** the exit code is 2 and the stored list is unchanged
