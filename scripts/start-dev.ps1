# WORLDOS Local Full-Stack Dev Launcher (Windows PowerShell)
# Starts PostgreSQL + PostGIS (Docker), worldos-api (8080), worldos-worker, and apps/web (5173).

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
Set-Location $RepoRoot

$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
if (-not $env:DATABASE_URL) {
    $env:DATABASE_URL = "postgres://worldos:worldos_dev_password@localhost:5433/worldos"
}
if (-not $env:APP_DATABASE_URL) {
    $env:APP_DATABASE_URL = "postgres://worldos_app:worldos_app_dev_password@localhost:5433/worldos"
}

Write-Host "1/4 Starting PostgreSQL + PostGIS container..." -ForegroundColor Cyan
docker compose up -d

Write-Host "2/4 Building worldos-api and worldos-worker..." -ForegroundColor Cyan
cargo build --bin worldos-api --bin worldos-worker

Write-Host "3/4 Launching worldos-api (http://127.0.0.1:8080) and worldos-worker..." -ForegroundColor Cyan
Start-Process powershell -ArgumentList "-NoExit", "-Command", "Set-Location '$RepoRoot'; `$env:PATH='$env:USERPROFILE\.cargo\bin;' + `$env:PATH; `$env:DATABASE_URL='$env:DATABASE_URL'; `$env:APP_DATABASE_URL='$env:APP_DATABASE_URL'; cargo run --bin worldos-api"
Start-Process powershell -ArgumentList "-NoExit", "-Command", "Set-Location '$RepoRoot'; `$env:PATH='$env:USERPROFILE\.cargo\bin;' + `$env:PATH; `$env:DATABASE_URL='$env:DATABASE_URL'; cargo run --bin worldos-worker"

Write-Host "4/4 Launching TypeScript web UI (http://localhost:5173)..." -ForegroundColor Cyan
Set-Location (Join-Path $RepoRoot "apps\web")
npm run dev
