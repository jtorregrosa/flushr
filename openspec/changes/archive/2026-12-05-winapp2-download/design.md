## Context

`flushr_winapp2::load(text, shipped)` turns winapp2.ini text into community rules; the CLI accepts `--winapp2 <FILE>`. The settings model already has `updates.community_cleaners` (off) and `updates.check` (on). No crate does network I/O yet.

## Goals / Non-Goals

**Goals:** a safe, explicit download path; a stored file that survives failed updates; the setting decides whether the stored file is used.

**Non-Goals:** the Settings view and automatic scheduling (settings-view #11); signature checks (upstream publishes none).

## Decisions

### D1 HTTP client: `ureq` 3 with native TLS
`ureq` is blocking (no async runtime), small and maintained. Features: `default-features = false, features = ["native-tls-no-default"]`, with `TlsProvider::NativeTls` and `RootCerts::PlatformVerifier`, so Windows' schannel and certificate store do TLS: no bundled roots, no OpenSSL, no ring. Agent: `timeout_global` 30 s, `max_redirects` 3, user agent `flushr/<version>`. Alternatives: `reqwest` (pulls tokio), WinHTTP by hand (unsafe code outside the OS layer).

### D2 URL policy before connecting
`fetch(url)` parses the scheme and host itself: `https` is allowed; `http` only for `127.0.0.1`, `localhost` or `[::1]` (integration tests run a one-shot local server); anything else fails with `FetchError::InsecureUrl` before any connection. `https_only` cannot be used because tests need loopback HTTP; redirects are still capped. The body is read with `with_config().limit(MAX_FILE_BYTES + 1)` as bytes; more than the limit → `TooLarge`; non-UTF-8 → `NotText`. HTTP error statuses → `Status(code)`.

### D3 Storage in the data folder
`flushr_settings::data_dir()` = `FLUSHR_DATA_DIR` or `ProjectDirs::data_local_dir()` (machine-local: the file is a cache, not roaming). `flushr_winapp2::store` takes the folder explicitly:
- `Stored { text: String, meta: Meta }`, `Meta { version, downloaded: u64, url, bytes: u64 }` (serde camelCase JSON).
- `read(dir) -> Result<Option<Stored>, StoreError>`: missing ini → `None`; missing or broken metadata with a present ini → metadata rebuilt from the file (version from the header, downloaded 0).
- `write(dir, text, meta)`: ini first, then metadata, each via temp file + rename.
- `remove(dir)`: deletes both, missing is fine.
- `Meta::check_due(now)`: `now - downloaded > 7 days`.

### D4 Update
`update(dir, url, shipped, now) -> Result<Outcome, UpdateError>`: fetch; `load(text, shipped)`; reject when `version` is `None` or `rules.cleaners` is empty (`NotWinapp2`); when the stored version equals the new one → `Outcome::UpToDate { version }`; else write and `Outcome::Updated { version, sources, previous }`. Errors never touch the store. `now` is a parameter for tests.

### D5 CLI wiring
A helper `context::community(settings, shipped) -> Option<(Community, String origin)>` loads the stored file when the setting is on. `--winapp2` wins. scan merges rules, catalog calls `add_community`, flush merges too (community options are only selected explicitly with `--option`, since they are never default-on). Stored-file issues print once to stderr: `warning: N problems in the stored winapp2.ini (run flushr catalog --winapp2 <path> to list them)`; exit status unaffected. `flushr community` subcommands as in the spec; `update` prints `Updated to <version> (<n> sources)` or `Already up to date (<version>)`.

### D6 Turning the setting off keeps the file
Keeping it means turning the setting on again works offline and costs nothing; `community remove` deletes it explicitly.

## Risks / Trade-offs

- Upstream could publish a broken file → only valid files replace the stored one; the last good file stays.
- Trusting the network source → the content is untrusted data already (strict parser, no commands).
- Corporate proxies → ureq honours proxy environment variables by default.
