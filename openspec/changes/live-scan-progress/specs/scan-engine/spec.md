## MODIFIED Requirements

### Requirement: Progress streams per option
While scanning, the scanner SHALL emit an event when each option starts and when it finishes, the latter carrying the option's file count and reclaimable bytes, followed by one final event when the scan ends. While an option collects items, the scanner SHALL also emit in-progress events with the option's counts so far, at most one every 100 ms per option. The presence check SHALL emit no events.

#### Scenario: Event order
- **WHEN** a scan of three options completes
- **THEN** each option's finished event follows its started event, any in-progress events of an option come between the two, and the final event comes last

#### Scenario: Long walk reports while it runs
- **WHEN** an option walks a folder with 50,000 files for more than 100 ms
- **THEN** at least one in-progress event for that option arrives before its finished event, with counts no greater than the finished ones
