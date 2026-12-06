## MODIFIED Requirements

### Requirement: The view model is built from the catalog and the scan
The app SHALL build the Clean view from the catalog, the latest scan report and the remembered selections. Sources SHALL be grouped by category in catalog order; each source SHALL carry its options with their sizes, risk tags and selection, its derived row state and its detail text. A shared link group SHALL add its bytes to the selected total, to its first holder's source row and to that row's category when every holder is on: its option selected and, for a project artifact, the artifact chosen. Option sizes and available sizes SHALL NOT include shared groups. Absent sources SHALL be hidden when *Show only installed apps* is on, except the System source.

#### Scenario: Selected total
- **WHEN** Chrome has `cache` (300 MiB) selected and `cookies` (2 MiB) not selected
- **THEN** the Chrome row is on, its size is 300 MiB, and the view total includes 300 MiB and not the cookies

#### Scenario: Category totals
- **WHEN** the browsers group has 1.2 GiB available of which 900 MiB selected
- **THEN** its group header shows `900 MiB / 1.2 GiB` and the spill bar segment for browsers is split in the same proportion

#### Scenario: Absent source hidden
- **WHEN** the scan found nothing for Opera and *Show only installed apps* is on
- **THEN** Opera is not listed

#### Scenario: Store and projects together
- **GIVEN** a shared group of 40 MiB held by `pnpm/store` and a chosen `node_modules` artifact, with the store alone counting 60 MiB
- **WHEN** both are on
- **THEN** the pnpm row shows 100 MiB and the total includes it, and with the artifact off the row shows 60 MiB
