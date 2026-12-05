# flushr-winapp2

Loads [winapp2.ini](https://github.com/MoscaDotTo/Winapp2), the community cleaner database,
into the same `flushr_core::rules` model as the shipped CleanerML rules.

- **Untrusted data.** The file is downloaded, not bundled (CC BY-SA 4.0). It is parsed
  strictly, nothing in it runs, and files over 16 MiB are rejected whole. Paths must start with
  an environment variable or a drive; `..` and `$$` are refused.
- **Faults are isolated.** A faulty line or entry is reported as an `Issue` with its line
  number; every other entry still loads.
- **Sources.** Entries are grouped by `Section`, or by `LangSecRef` for numbers that name one
  application (3029 Google Chrome, 3035 Opera GX, …). Generic numbers (3021–3025) and unknown
  ones make one source per entry. Ids are `winapp2_` plus a slug of the label.
- **No duplicates.** A group whose application a shipped cleaner covers (by number, or by
  matching name) is left out and listed in `Community::skipped`.
- **Never on by default.** The catalog marks community sources and keeps every option off until
  the user turns it on.

| winapp2 key | Becomes |
| --- | --- |
| `FileKeyN=folder\|patterns[\|RECURSE\|REMOVESELF]` | `delete` actions (`file`, `glob`, `walk.files`, `walk.all`) |
| `RegKeyN=key[\|value]` | `winreg` actions |
| `ExcludeKeyN=FILE\|PATH\|…` | exclusions on the file actions |
| `ExcludeKeyN=REG\|…` | registry actions dropped at load |
| `Detect`, `DetectFile`, `SpecialDetect` | detection that gates the option at scan time |
| `DetectOS` | entry not loaded outside its Windows range |
| `Warning` | option warning (shown as an `IRREVERSIBLE` caution tag) |

## Download and storage

`fetch` downloads the file over HTTPS only (plain HTTP is accepted for loopback test servers),
with a 30 s timeout, at most 3 redirects and the 16 MiB cap. `update` stores the text only when
it parses as winapp2 with at least one source; a failed or invalid download keeps the previous
copy. `store` keeps `community\Winapp2.ini` plus `community\winapp2.json` (version, download
time, URL, size) in the app data folder (`FLUSHR_DATA_DIR` overrides it); a newer-file check is
due after 7 days.

```powershell
cargo run -p flushr-cli -- community update
cargo run -p flushr-cli -- community --json
cargo run -p flushr-cli -- settings set updates.community_cleaners true
```

Inspect any local file with the CLI:

```powershell
cargo run -p flushr-cli -- catalog --winapp2 path\to\Winapp2.ini
cargo run -p flushr-cli -- scan --winapp2 path\to\Winapp2.ini --cleaner winapp2_opera_gx
```

Check the current upstream file (prints counts and issues):

```powershell
$env:FLUSHR_WINAPP2 = 'path\to\Winapp2.ini'
cargo nextest run -p flushr-winapp2 --run-ignored only --no-capture
```
