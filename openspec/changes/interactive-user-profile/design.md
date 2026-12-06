## Context

ADR 0010 makes release builds always elevated. On a standard account, the consent prompt asks for an administrator's credentials, and the process then runs as that administrator, with that account's environment and `HKEY_CURRENT_USER`. ADR 0008 planned a notice for this case; it was never built. Every rule path comes from `Environment::from_process()` and every registry rule from `HKEY_CURRENT_USER`, so the scan measures the administrator's caches.

## Goals / Non-Goals

**Goals:**
- Resolve rules (paths and `HKCU`) against the user signed in to the session when another account elevated flushr.
- Change nothing when the accounts match.
- Keep the Windows calls in the OS layer of `flushr-clean`; the profile logic stays testable with the in-memory registry.

**Non-Goals:**
- Moving flushr's own settings, logs or WebView data to the signed-in user.
- Cleaning other users' profiles (a multi-user feature BleachBit does not have).
- A UI notice: with the right profile resolved, there is nothing for the user to do.

## Decisions

- **Who is "the signed-in user".** `WTSQuerySessionInformationW(WTS_CURRENT_SERVER_HANDLE, WTS_CURRENT_SESSION, WTSUserName / WTSDomainName)` gives the account of the session the process runs in, without special privileges (unlike `WTSQueryUserToken`, which needs `SeTcbPrivilege`). `LookupAccountNameW` turns `DOMAIN\name` into a SID; the process user's SID comes from its token (`TokenUser`). Both SIDs are compared as strings (`ConvertSidToStringSidW`). Over Remote Desktop, the process's own session is used, which is the right one.
  - Alternative: the owner of `explorer.exe` in the session. Rejected: more calls, and Explorer may be restarting.
- **Where the profile comes from.** The registry, read through the existing `Registry` trait so tests use `MemoryRegistry`:
  - `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList\<SID>\ProfileImagePath` for the profile folder;
  - `HKU\<SID>\Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders` for `AppData`, `Local AppData`, `Personal`, `Desktop`, `My Music`, `My Pictures`, `My Video` (`REG_EXPAND_SZ`; `%USERPROFILE%` is expanded with the profile folder, other references fall back to the default);
  - `HKU\<SID>\Environment\TEMP` for temp, defaulting to `<Local AppData>\Temp`.
  The hive is loaded because the user is signed in. Without a profile folder, resolution fails and flushr keeps the process account.
  - Alternative: `SHGetKnownFolderPath` with the user's token. Rejected: needs a token of the other user, which a non-`SYSTEM` process cannot get cleanly.
- **One resolution per process.** `flushr_clean::session::Session::current()` resolves once (`OnceLock`) and hands out the environment, the read-only registry, the registry editor and the protected user folders. App and CLI call sites switch from `Environment::from_process()` / `system_registry()` to it.
- **`HKCU` mapping.** `WinRegistry` and `WinRegistryEditor` take an optional user SID; with one, `HKCU\x` opens `HKEY_USERS\<SID>\x`. Other hives are unchanged.

## Risks / Trade-offs

- [The profile folder in the registry is stale or moved] → only the known `User Shell Folders` values are used, and a missing folder simply measures nothing.
- [Group policy redirects folders to a network share] → the redirected value is used as written; network paths are already outside what a scan expects and are protected by the plan rules.
- [Settings and keep list belong to the administrator] → accepted (non-goal); documented in the ADR.

## Migration Plan

None: no stored data changes.

## Open Questions

None.
