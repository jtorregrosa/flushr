## ADDED Requirements

### Requirement: Only chosen project artifacts are flushed
A flush that includes options of the Projects source SHALL plan from a scan report narrowed to the chosen artifacts: the artifacts that are not chosen, and every item inside them, are left out of the report the engine receives, so the plan cannot reach them.

#### Scenario: Active project kept
- **WHEN** a flush runs with `projects/node_modules` on the receipt and only the idle project's `node_modules` chosen
- **THEN** the plan holds only items under the idle project's folder and the active project's folder is untouched

#### Scenario: Nothing chosen
- **WHEN** every artifact of a selected kind is switched off
- **THEN** that option is not on the receipt and the flush does not list it

#### Scenario: Command line
- **WHEN** `flushr flush` runs with a projects option (by default or with `--option`)
- **THEN** only the artifacts of projects idle for more than `cleaning.project_idle_days` are planned, as in the Projects view without hand switches
