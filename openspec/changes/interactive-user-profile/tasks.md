# Tasks

## 1. Profile resolution

- [x] 1.1 Add a user profile type in `flushr-scan` read from the registry (profile list and the user's `User Shell Folders` and `Environment`), with `%USERPROFILE%` expansion and defaults; unit tests with `MemoryRegistry`.
- [x] 1.2 Add `Environment::for_user` that overrides the per-user names and re-derives the extra ones; tests.
- [x] 1.3 Map `HKCU` to `HKEY_USERS\<SID>` in the read-only registry and in the registry editor when a user SID is given.

## 2. Session

- [x] 2.1 Add `os::session` in `flushr-clean` (signed-in user of the session vs process user, as SIDs), with `// SAFETY:` comments and a smoke test.
- [x] 2.2 Add `flushr_clean::session::Session` (resolved once) giving the environment, registries and protected user folders.
- [x] 2.3 Switch the app and CLI call sites to the session; deep-scan roots use its profile.

## 3. Docs and integration

- [x] 3.1 Update ADR 0010's consequence about the administrator's profile.
- [x] 3.2 Run `pwsh scripts/ci.ps1` and verify it is green.
