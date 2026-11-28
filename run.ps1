# FAR SHORE - one-click runner for Windows PowerShell
# Usage: powershell -ExecutionPolicy Bypass -File run.ps1
$ErrorActionPreference = "Stop"

$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
Set-Location $PSScriptRoot

Write-Host "=== build ==="
cargo build
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "=== selftest ==="
cargo run --quiet -- selftest
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "=== simulate 60 days ==="
if (-not (Test-Path "out")) { New-Item -ItemType Directory -Path "out" | Out-Null }
cargo run --quiet -- simulate --days 60 --csv out/sim60.csv
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "=== done: out/sim60.csv ==="
