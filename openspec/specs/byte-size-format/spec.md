# byte-size-format Specification

## Purpose
Defines how flushr prints byte counts everywhere in the product (hero figure, receipt, rows, CLI), so sizes read the same in every surface and in both unit systems.

## Requirements

### Requirement: Unit systems
The system SHALL format sizes in either IEC units (powers of 1024: B, KiB, MiB, GiB, TiB, PiB, EiB) or SI units (powers of 1000: B, kB, MB, GB, TB, PB, EB), as selected by the user. IEC is the default.

#### Scenario: IEC default
- **WHEN** 1,331,439,861 bytes are formatted with default settings
- **THEN** the text is `1.24 GiB`

#### Scenario: SI selected
- **WHEN** 1,240,000,000 bytes are formatted with SI units
- **THEN** the text is `1.24 GB`

### Requirement: Three significant digits
The system SHALL print sizes of one unit or more with exactly three significant digits, and sizes below one unit as a whole number of bytes.

#### Scenario: Small value
- **WHEN** 1023 bytes are formatted in IEC units
- **THEN** the text is `1023 B`

#### Scenario: Fractional value
- **WHEN** 1536 bytes are formatted in IEC units
- **THEN** the text is `1.50 KiB`

### Requirement: Rounding carries to the next unit
The system SHALL move to the next unit when rounding reaches the unit base, instead of printing four digits.

#### Scenario: Carry
- **WHEN** 1,048,575 bytes are formatted in IEC units
- **THEN** the text is `1.00 MiB`, not `1024 KiB`

### Requirement: Totals never overflow
The system SHALL saturate at the maximum representable size when adding sizes, never wrapping around.

#### Scenario: Saturating sum
- **WHEN** sizes whose sum exceeds the maximum are added
- **THEN** the total equals the maximum representable size
