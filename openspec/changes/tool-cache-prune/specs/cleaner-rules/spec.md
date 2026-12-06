## ADDED Requirements

### Requirement: The uv cleaner ships
The shipped rule set SHALL include a flushr-authored `uv` cleaner labelled `uv` with one option, `cache_prune`, that uses only `flushr.uv.cache_prune`. The cleaner SHALL be skipped while `uv.exe` runs for the signed-in user. The option SHALL carry no risk tag and SHALL be off by default.

#### Scenario: Shipped uv cleaner
- **WHEN** the embedded rules are loaded and the catalog is built
- **THEN** cleaner `uv` has option `cache_prune` with one native action, and it is off by default
