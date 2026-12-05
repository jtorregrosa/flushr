## ADDED Requirements

### Requirement: One NTFS index per volume and scan
When the scanner is given access to NTFS volumes, it SHALL read the file records of every NTFS volume holding a walk root or a deep root once per scan, before walking, and walk and deep searches SHALL list folders on that volume from the index. File and glob searches SHALL NOT use it. The index SHALL NOT outlive the scan.

#### Scenario: Not elevated
- **WHEN** the volumes cannot be read (an unelevated process)
- **THEN** the scan walks every folder and reports no issue for it

### Requirement: Index listings match the walk
A folder listed from the index SHALL yield the items the folder walk yields: links listed with zero bytes and never descended, folders after their contents, claimed folders skipped, and file sizes equal to the logical size of the unnamed data stream. Folders SHALL be found through their long or short (8.3) names.

#### Scenario: Same items as the walk
- **GIVEN** an indexed volume holding `T\a.txt` (10 bytes), `T\sub\b.txt` (20 bytes) and a junction `T\j`
- **WHEN** `walk.all` on `T` is scanned
- **THEN** it yields `T\a.txt` with 10 bytes, `T\sub\b.txt` with 20 bytes, `T\sub` after `T\sub\b.txt`, and `T\j` as a link with zero bytes, and nothing below `T\j`

#### Scenario: Short path names
- **GIVEN** `TEMP` is `C:\Users\JTORR~1\AppData\Local\Temp` and `C:` is indexed
- **WHEN** a walk on `%Temp%` is scanned
- **THEN** the folder is found through its short name and listed from the index under that path

### Requirement: Folders the index cannot place are walked
A folder SHALL be walked from the file system when its volume has no index, when a component of its path is a link or is not in the index, or when the index failed to build.

#### Scenario: Folder outside the index
- **GIVEN** an index of `C:` only
- **WHEN** a walk on `D:\Cache` is scanned
- **THEN** `D:\Cache` is walked from the file system

### Requirement: Command-line scan timings include volume indexes
`flushr scan --timings` SHALL also print, for each volume the scan needed, how long its index took to build and how many entries it holds, or why the volume was walked instead. `flushr scan --walk` SHALL walk every folder without building indexes.

#### Scenario: Timings
- **WHEN** `flushr scan --timings` runs elevated on a machine whose profile is on NTFS volume `C:`
- **THEN** standard error shows a line for `C:` with the build time and entry count
