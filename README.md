<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/design/brand/lockup-ink.svg">
    <img src="docs/design/brand/lockup-paper.svg" alt="flushr" height="56">
  </picture>
</h1>

Measure what can go, show the receipt, let it go.

flushr is a fast disk cleaner for Windows written in Rust. It scans automatically, shows reclaimable space as a receipt you can edit, and deletes only what you put on it. It reclaims space; it does not do secure deletion (no shredding, no free-space wiping).

It builds on what [BleachBit](https://www.bleachbit.org/) learned (its CleanerML rules, exceptions and edge cases) but has a new interface.

> **Status:** early development. The engine works end to end through the CLI (rules, scan, flush) and the desktop app shows its Clean view and flushes from it (hold to confirm risky receipts, live receipt, cancel, retry); its Settings screen (`Ctrl ,`) edits preferences, the cookies to keep and custom locations; the command palette (`Ctrl K`) jumps to any source or action from the keyboard. Nothing is released yet.

## Documentation

- [Design system and screens](docs/design/DESIGN.md)
- [Architecture](docs/architecture.md) and [decision records](docs/adr/)
- [Releasing](docs/releasing.md): tags build a draft release with checksums and an SBOM. Installers are not Authenticode-signed yet, so Windows SmartScreen warns on first run; check the file against SHA256SUMS.txt.
- [Specifications](openspec/specs/) (current behavior) and [changes in progress](openspec/changes/)
- [Contributing](CONTRIBUTING.md) · [Security policy](SECURITY.md)

## Development

Requirements: Windows 10/11 with WebView2, [rustup](https://rustup.rs/) (the toolchain in `rust-toolchain.toml` installs itself), Node 24+ and pnpm 12 (`corepack enable`).

```powershell
pnpm install          # UI dependencies
pnpm dev              # run the desktop app with hot reload
cargo nextest run --workspace   # Rust tests (cargo install cargo-nextest)
pnpm test             # UI unit tests (Vitest)
pnpm test:e2e         # browser smoke tests (run `pnpm --filter flushr-ui exec playwright install chromium` once)
pnpm build            # NSIS installer in target/release/bundle
```

`pnpm dev` also opens the UI in a plain browser if you prefer: without Tauri it runs on in-memory demo data, and `?demo=empty` or `?demo=scanning` show the other two Clean view states. `?demo=error` makes Chrome look open so a flush ends with a skipped source to retry, and `?demo=type` asks to type `flush` instead of holding for risky receipts. The demo flush never deletes anything.

The CLI (`cargo run -p flushr-cli -- --help`) shares the same engine as the app. `cargo run -p flushr-cli -- rules` lists the embedded cleaning rules (BleachBit's CleanerML, see [crates/flushr-cleanerml](crates/flushr-cleanerml/README.md)) and any rule rejected while loading them. `cargo run -p flushr-cli -- scan [--cleaner <id>] [--json]` measures what each option would remove on this machine, without changing anything. `cargo run -p flushr-cli -- catalog [--json]` lists the sources by category with their risk tags and safe defaults. `cargo run -p flushr-cli -- flush --dry-run [--cleaner <id>] [--option <cleaner/option>]` shows what a flush of the safe defaults (or the given sources and options) would delete; `--yes` instead of `--dry-run` deletes it, permanently. `cargo run -p flushr-cli -- cookies hosts [--json]` lists the hosts that have cookies in your browsers, and `cookies keep [--add <domain>]... [--remove <domain>]...` edits the cookies to keep (a domain keeps its subdomains); flushes never delete their cookies. `cargo run -p flushr-cli -- settings [--json]` shows the settings, `settings set <key> <value>` changes one (for example `settings set general.units si`) and `settings reset` restores the defaults; a damaged settings file is kept as a backup and the defaults are used. `settings set cleaning.custom_locations <path>` adds the *Custom* source (off by default),. The *Leftover files* source finds `Thumbs.db`, `.DS_Store` and Office crash temporaries anywhere in your user folder. The System source also empties the Recycle Bin, flushes the DNS cache and clears the clipboard through native Windows calls. Options that clean app data in place (browser preferences, history and autofill rows, VLC and LibreOffice recent files) edit only what the rule names, replace the file atomically and leave files they do not recognize untouched. Both `catalog` and `scan` accept `--winapp2 <file>` to add the community cleaners of a local winapp2.ini (see [crates/flushr-winapp2](crates/flushr-winapp2/README.md)). `cargo run -p flushr-cli -- community update` downloads winapp2.ini from the winapp2 project (CC BY-SA 4.0) into the app data folder, `community [--json]` shows what is stored and `community remove` deletes it; with `settings set updates.community_cleaners true`, `catalog`, `scan` and `flush` add its sources (never selected by default).

## License

GPL-3.0-or-later. See [LICENSE](LICENSE). The CleanerML rule files come from BleachBit (© Andrew Ziem and contributors, GPL-3.0-or-later).
