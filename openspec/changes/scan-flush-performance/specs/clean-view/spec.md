## ADDED Requirements

### Requirement: Deep options that are off are not scanned
A scan SHALL leave out every option with a deep search that the remembered selections leave off (its source off, or the option off). After that scan such an option SHALL show an unknown size, its source SHALL stay listed with `· not scanned` after its detail text, and a flush SHALL ignore it. The next scan with the option on SHALL measure it.

#### Scenario: Deep scan off
- **WHEN** Expert mode is on, the Deep scan source is off and the owner scans
- **THEN** the profile is not walked, the Deep scan row reads `0 of 9 on · not scanned` with an unknown size, and the other sources show their results

#### Scenario: Turned on after the scan
- **WHEN** the owner turns Deep scan on after that scan
- **THEN** its size stays unknown until the next scan, which measures it
