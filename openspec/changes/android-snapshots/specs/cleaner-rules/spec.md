## ADDED Requirements

### Requirement: The Android emulator cleaner ships
The shipped rule set SHALL include a flushr-authored `android_emulator` cleaner labelled `Android Emulator` with one option, `quick_boot`, that deletes the folder `snapshots\default_boot` of every virtual device in `%UserProfile%\.android\avd\*.avd`, with its contents, and carries a warning about the cold boot. It MUST NOT touch other snapshot folders (saved by hand) or any other file of a virtual device. The cleaner SHALL be skipped while `emulator.exe` or a `qemu-system-*` emulator process runs for the signed-in user. The option SHALL be tagged `SLOW` (caution) and be off by default.

#### Scenario: Saved snapshots stay
- **GIVEN** a virtual device holds `snapshots\default_boot\ram.img`, `snapshots\before_login\ram.img` and `userdata-qemu.img.qcow2`
- **WHEN** the `android_emulator` cleaner is scanned
- **THEN** `default_boot` and its `ram.img` are yielded and nothing else is

#### Scenario: Emulator running
- **GIVEN** `qemu-system-x86_64.exe` runs for the signed-in user
- **WHEN** a flush includes the `android_emulator` cleaner
- **THEN** the source is skipped with the running-application notice
