# Builds the signed Windows release and, through WSL, the signed Linux release (AppImage,
# .deb, .rpm), then writes the update feed (latest.json) with both.
# Upload the files it prints to <site>/updates/ on the server.
# Usage:  ./scripts/release.ps1 -Notes "What changed"   [-LinuxDir <folder>] [-SkipLinux] [-Distro Ubuntu-22.04]
#   -LinuxDir: the Linux packages GitHub Actions built for this version (the "raya-linux"
#   artifact, unzipped). They are signed here, with the local key. Without it, the Linux
#   packages are built in WSL (which needs the WebKitGTK libraries installed there).
# Needs the signing key at %USERPROFILE%\.tauri\raya-updater.key (never commit it).
param(
  [string]$Notes = "",
  # Where the installers and latest.json are served from (the site on the VPS).
  [string]$BaseUrl = "https://useraya.io/updates",
  # The WSL distro that builds the Linux packages (needs Rust, Node and the WebKitGTK libraries).
  [string]$Distro = "Ubuntu-22.04",
  [string]$LinuxDir = "",
  [switch]$SkipLinux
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
# whisper.cpp (voice in the terminal) is compiled with the app: it needs CMake (the one that
# comes with Visual Studio's C++ tools) and LLVM's libclang for its Rust bindings.
if (-not (Get-Command cmake -ErrorAction SilentlyContinue)) {
  $vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
  $cmake = if (Test-Path $vswhere) { & $vswhere -latest -products * -find "**\CMake\bin\cmake.exe" | Select-Object -First 1 }
  if (-not $cmake) { throw "CMake not found: install Visual Studio's C++ tools (with CMake) or CMake itself" }
  $env:Path += ";" + (Split-Path $cmake)
}
if (-not $env:LIBCLANG_PATH) {
  if (-not (Test-Path "$env:ProgramFiles\LLVM\bin\libclang.dll")) { throw "LLVM not found: winget install LLVM.LLVM" }
  $env:LIBCLANG_PATH = "$env:ProgramFiles\LLVM\bin"
}

# The git helper the app puts inside WSL is built for Linux along with the app.
rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl
if ($LASTEXITCODE -ne 0) { throw "could not add the Linux targets for the git helper" }

Push-Location $desktop
try { npx tauri build } finally { Pop-Location }
if ($LASTEXITCODE -ne 0) { throw "tauri build failed: nothing was released" }

$bundle = Join-Path $root "target\release\bundle\nsis"
$exe = "Raya_${version}_x64-setup.exe"
$sig = Get-Content (Join-Path $bundle "$exe.sig") -Raw

$out = Join-Path $root "target\release\update"
New-Item -ItemType Directory -Force $out | Out-Null
Copy-Item (Join-Path $bundle $exe) $out -Force
# The site's download buttons and install.sh use names without a version: <site>/download/.
$dl = Join-Path $out "download"
Remove-Item -Recurse -Force $dl -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $dl | Out-Null
Copy-Item (Join-Path $bundle $exe) (Join-Path $dl "Raya-setup.exe") -Force

$latest = [ordered]@{
  version  = $version
  notes    = $Notes
  pub_date = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
  platforms = [ordered]@{
    "windows-x86_64" = [ordered]@{
      signature = $sig.Trim()
      url       = "$BaseUrl/$exe"
    }
  }
}
if ($LinuxDir) {
  # Packages built by GitHub Actions: sign them here and add them to the feed.
  $files = @{
    appimage = Get-ChildItem $LinuxDir -Recurse -Filter "Raya_${version}_amd64.AppImage" | Select-Object -First 1
    deb      = Get-ChildItem $LinuxDir -Recurse -Filter "Raya_${version}_amd64.deb" | Select-Object -First 1
    rpm      = Get-ChildItem $LinuxDir -Recurse -Filter "Raya-${version}-1.x86_64.rpm" | Select-Object -First 1
  }
  foreach ($k in @("appimage", "deb", "rpm")) {
    $f = $files[$k]
    if (-not $f) { throw "Linux $k for $version not found in $LinuxDir" }
    Copy-Item $f.FullName $out -Force
    $copy = Join-Path $out $f.Name
    Push-Location $desktop
    try { npx tauri signer sign $copy | Out-Null } finally { Pop-Location }
    if ($LASTEXITCODE -ne 0) { throw "signing $($f.Name) failed" }
    $entry = [ordered]@{ signature = (Get-Content "$copy.sig" -Raw).Trim(); url = "$BaseUrl/$($f.Name)" }
    Remove-Item "$copy.sig"
    Copy-Item $copy (Join-Path $dl @{ appimage = "Raya.AppImage"; deb = "raya_amd64.deb"; rpm = "raya.x86_64.rpm" }[$k]) -Force
    $latest.platforms["linux-x86_64-$k"] = $entry
    if ($k -eq "appimage") { $latest.platforms["linux-x86_64"] = $entry }
  }
} elseif (-not $SkipLinux) {
  $toWsl = { param($p) (wsl.exe -d $Distro -- wslpath -a ($p -replace '\\', '/')).Trim() }
  $script = & $toWsl (Join-Path $root "scripts\release-linux.sh")
  wsl.exe -d $Distro -- sh $script (& $toWsl $root) (& $toWsl $out) (& $toWsl $keyFile) $BaseUrl
  if ($LASTEXITCODE -ne 0) { throw "Linux build failed (run with -SkipLinux to release Windows only)" }
  $linux = Get-Content (Join-Path $out "linux.json") -Raw | ConvertFrom-Json
  foreach ($p in $linux.PSObject.Properties) { $latest.platforms[$p.Name] = $p.Value }
  Remove-Item (Join-Path $out "linux.json")
}
$latest | ConvertTo-Json -Depth 5 | Set-Content (Join-Path $out "latest.json") -Encoding utf8NoBOM
Write-Host "Release files in $out :"
Get-ChildItem $out | ForEach-Object { Write-Host "  $($_.Name)" }

# Keep the site's asset links in step with this release
# (the ?v= query makes Cloudflare and browsers fetch the new files).
$site = Join-Path $root "apps\site"
foreach ($f in @("index.html", "assets\site.js")) {
  $p = Join-Path $site $f
  $s = [IO.File]::ReadAllText($p)
  $s = $s -replace '(site\.(?:css|js))\?v=[\w.-]+', "`$1?v=$version"
  [IO.File]::WriteAllText($p, $s)
}
Write-Host "Site asset links updated to ?v=$version (apps\site)."
Write-Host "Upload, in this order: the packages to <site>/updates/, the files in $dl to <site>/download/,"
Write-Host "latest.json to <site>/updates/, then assets\site.css and assets\site.js, and index.html last"
Write-Host "(the page must never go up before the css and js it names)."
