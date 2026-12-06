## 1. Flush

- [x] 1.1 `os/links.rs`: file identity and link count; uv uses it; test with real hard links
- [x] 1.2 `execute.rs`: link tally per flush; freed bytes on the last link; dry run from the plan; test with 50 pairs deleted in parallel and a file a project keeps

## 2. Sandbox

- [x] 2.1 `scripts/sandbox/dev.ps1` and `inside-dev.ps1`: UAC on, seeded caches with hard links, uv stand-in, scans, dry run, flush, checks; README
- [x] 2.2 Run it and record the results in the PR

## 3. Checks

- [x] 3.1 `pwsh scripts/ci.ps1` green
