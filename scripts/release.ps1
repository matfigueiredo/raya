# Builds a signed Windows release and writes the update feed (latest.json).
# Usage:  ./scripts/release.ps1 -Notes "What changed"
# Needs the signing key at %USERPROFILE%\.tauri\raya-updater.key (never commit it).
param(
  [string]$Notes = "",
  [string]$Repo = "matfigueiredo/raya-site"
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$desktop = Join-Path $root "apps\desktop"
$conf = Get-Content (Join-Path $desktop "src-tauri\tauri.conf.json") -Raw | ConvertFrom-Json
$version = $conf.version

$keyFile = Join-Path $env:USERPROFILE ".tauri\raya-updater.key"
if (-not (Test-Path $keyFile)) { throw "Signing key not found at $keyFile" }
$env:TAURI_SIGNING_PRIVATE_KEY = Get-Content $keyFile -Raw
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = ""
$env:Path += ";$env:USERPROFILE\.cargo\bin"

Push-Location $desktop
try { npx tauri build } finally { Pop-Location }

$bundle = Join-Path $root "target\release\bundle\nsis"
$exe = "Raya_${version}_x64-setup.exe"
$sig = Get-Content (Join-Path $bundle "$exe.sig") -Raw

$out = Join-Path $root "target\release\update"
New-Item -ItemType Directory -Force $out | Out-Null
Copy-Item (Join-Path $bundle $exe) $out -Force

$latest = [ordered]@{
  version  = $version
  notes    = $Notes
  pub_date = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
  platforms = [ordered]@{
    "windows-x86_64" = [ordered]@{
      signature = $sig.Trim()
      url       = "https://github.com/$Repo/releases/download/v$version/$exe"
    }
  }
}
$latest | ConvertTo-Json -Depth 5 | Set-Content (Join-Path $out "latest.json") -Encoding utf8NoBOM
Write-Host "Release files in $out :"
Get-ChildItem $out | ForEach-Object { Write-Host "  $($_.Name)" }
