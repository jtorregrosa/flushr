## Why

Release builds always run elevated (ADR 0010). When a standard user starts flushr and an administrator account approves the prompt, the process runs as that administrator: `%USERPROFILE%`, `%AppData%`, `%LocalAppData%`, `%Temp%` and `HKCU` all point to the administrator's profile. Every per-user source then measures and flushes the wrong account, and the user who asked for the clean sees their own caches untouched. The developer cleaners planned next (issue #51) add a dozen more per-user sources, so this gap is closed first (issue #56).

## What Changes

- At start, flushr compares the account signed in to its Windows session with the account the process runs as. When they differ, rules resolve against the signed-in user's profile: profile folder, roaming and local app data, temp, Documents and the other known folders, read from that user's registry hive and profile list.
- `HKCU` registry rules read and delete under that user's hive (`HKEY_USERS\<SID>`).
- The protected folders (Documents, Desktop, Music, Pictures, Videos) are the signed-in user's.
- The same account (the usual case: an administrator approving their own prompt, or a dev build) changes nothing.
- If the signed-in user cannot be resolved (no session user, profile not loaded), flushr keeps the process account and logs why.
- flushr's own settings stay where they are today (the process account's app data).

## Capabilities

### New Capabilities

### Modified Capabilities

- `scan-engine`: environment and `HKCU` resolve to the signed-in user when another account elevated the app.
- `flush-engine`: flushes, protected folders and registry deletions act on that same user.

## Impact

- `crates/flushr-clean/src/os/session.rs` (new, `unsafe` with `// SAFETY:`): signed-in user of the session and the process user, as SIDs.
- `crates/flushr-scan`: a user profile read from the registry, `Environment::for_user`, and `HKCU` mapped to `HKEY_USERS\<SID>` in the read-only registry.
- `crates/flushr-clean`: the registry editor maps `HKCU` the same way; a `session` module gives the environment, registries and user folders of the resolved user, once per process.
- `crates/flushr-app`, `crates/flushr-cli`: use the session instead of the process environment.
- `windows-sys` features: `Win32_System_RemoteDesktop`, `Win32_Security_Authorization`. No new dependency.
- ADR 0010: the consequence about the administrator's profile is updated.
