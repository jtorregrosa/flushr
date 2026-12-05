# Runs the same gates as .github/workflows/ci.yml, locally. Stops at the first failure.
# Usage: pwsh scripts/ci.ps1 [-Quick]   (-Quick skips cargo deny, the UI build and the e2e run)
param([switch]$Quick)
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)

function Step([string]$name, [scriptblock]$cmd) {
  Write-Host "==> $name" -ForegroundColor Cyan
  & $cmd
  if ($LASTEXITCODE -ne 0) { Write-Host "FAILED: $name" -ForegroundColor Red; exit $LASTEXITCODE }
}

Step 'pnpm install' { pnpm install --frozen-lockfile --silent }
if (-not $Quick) { Step 'UI build' { pnpm --filter flushr-ui build } }
Step 'cargo fmt' { cargo fmt --all -- --check }
Step 'clippy' { cargo clippy --workspace --all-targets --locked -- -D warnings }
Step 'tests' { cargo nextest run --workspace --locked }
Step 'doc tests' { cargo test --workspace --doc --locked }
Step 'bindings drift' { git diff --exit-code -- ui/src/lib/bindings.ts }
Step 'machete' { cargo machete }
if (-not $Quick) { Step 'cargo deny' { cargo deny check } }
Step 'UI lint' { pnpm lint }
Step 'UI check' { pnpm check }
Step 'UI tests' { pnpm test }
if (-not $Quick) { Step 'UI e2e' { pnpm --filter flushr-ui test:e2e } }
Step 'typos' { typos }
Write-Host 'All gates passed.' -ForegroundColor Green
