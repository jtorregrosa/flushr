# Security policy

flushr deletes files and edits browser databases, so bugs that delete the wrong thing are security bugs too.

## Supported versions

flushr has no releases yet. Once it does, only the latest release gets fixes.

## Reporting a vulnerability

Please **do not open a public issue**. Use GitHub's private vulnerability reporting: *Security → Report a vulnerability* on this repository.

Include what you ran, what happened, what you expected, and the flushr version. You will get an acknowledgement within 7 days and a status update within 30 days.

## In scope

- Deleting, or offering to delete, anything outside what the selected rules describe (path traversal, symlink or junction following, wrong expansion of variables).
- Deleting protected system paths, or files of other users.
- Ignoring "cookies to keep", or cleaning cookies when that list can't be read.
- Code execution through rule files, settings files, IPC or the webview (CSP bypass, command injection).
- Privilege escalation through the installer or the updater.

## Out of scope

- Secure deletion: flushr does not shred files or wipe free space, and deleted data may be recoverable by design.
- Attacks that require an attacker who already runs code as the same user.
