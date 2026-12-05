## Why

The `winapp2-rules` change parses a winapp2.ini file that the caller supplies (`--winapp2 <FILE>`). Nobody should need to find and download that file by hand: the *Community cleaners* setting (Settings → Updates, off by default) must fetch it, keep it current, and add its sources to the list. ADR 0004 rules out bundling it (CC BY-SA 4.0, weekly upstream cadence).

## What Changes

- New `flushr_winapp2::store`: the downloaded file lives in the per-user data folder (`community\Winapp2.ini`) next to `community\winapp2.json` (version, download time, source URL, size). Writes are atomic.
- New `flushr_winapp2::fetch`: blocking HTTPS download with `ureq` using the Windows TLS stack (schannel through `native-tls`, system root certificates), a 30 s timeout, at most 3 redirects, refusing plain HTTP except to loopback (tests), and reading at most `MAX_FILE_BYTES`.
- `update`: download, check that the text is UTF-8 with a `; Version:` header and loads at least one source, then replace the stored file. A failed download or a file that does not look like winapp2 keeps the last good file. The same version is reported as up to date and not rewritten.
- `flushr_settings::data_dir()` (`FLUSHR_DATA_DIR` override) for the per-user data folder.
- When `updates.community_cleaners` is on, `scan`, `catalog` and `flush` load the stored file and add its sources; its load issues are a warning on stderr, never a failure. `--winapp2 <FILE>` still overrides the stored file. Turning the setting off hides the sources and keeps the file, so turning it on again works offline.
- New CLI `flushr community [status] [--json]`, `flushr community update [--url <URL>]`, `flushr community remove`. Status shows version, age, whether a weekly check is due, and the attribution (winapp2 project, CC BY-SA 4.0).

Out of scope: the Settings view toggle and automatic weekly check in the app (settings-view #11 uses these functions).

## Capabilities

### New Capabilities
- `winapp2-download`: download, storage, update and use of the community winapp2.ini file.

### Modified Capabilities

None.

## Impact

- Crates: `flushr-winapp2` (new modules `store`, `fetch`; deps `ureq` with `native-tls-no-default`, `serde`, `serde_json`), `flushr-settings` (`data_dir`), `flushr-cli` (`community` subcommand; scan/catalog/flush load the stored file).
- Network access appears for the first time, only on an explicit update. `deny.toml` keeps banning OpenSSL; on Windows `native-tls` uses schannel.
