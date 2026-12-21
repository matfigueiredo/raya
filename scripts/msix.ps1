# Builds the Microsoft Store package (MSIX) from the release build.
# Usage:  ./scripts/msix.ps1            (after scripts/release.ps1, or with -Build)
#         ./scripts/msix.ps1 -Build     (builds the release exe first)
#         ./scripts/msix.ps1 -TestSign  (also signs with a local test certificate, for trying it on this PC)
# The Store signs the package itself: upload the unsigned .msix to Partner Center.
# Identity values (name, publisher) come from packaging/msix/identity.json (Partner Center > Product identity).
param(
  [switch]$Build,
  [switch]$TestSign
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$desktop = Join-Path $root "apps\desktop"
$msix = Join-Path $root "packaging\msix"
$conf = Get-Content (Join-Path $desktop "src-tauri\tauri.conf.json") -Raw | ConvertFrom-Json
$version = "$($conf.version).0"   # MSIX wants four numbers; the Store wants the last one to be 0
$id = Get-Content (Join-Path $msix "identity.json") -Raw | ConvertFrom-Json

$sdk = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\makeappx.exe" | Sort-Object FullName | Select-Object -Last 1
if (-not $sdk) { throw "makeappx.exe not found: install the Windows SDK" }
$bin = $sdk.DirectoryName

if ($Build) {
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
  Push-Location $desktop
  try { npx tauri build --no-bundle --config src-tauri/tauri.ci.conf.json } finally { Pop-Location }
  if ($LASTEXITCODE -ne 0) { throw "tauri build failed: no package was made" }
}
$exe = Join-Path $root "target\release\raya-desktop.exe"
if (-not (Test-Path $exe)) { throw "No release build at $exe (run with -Build)" }

# Stage: the program, the tile images and the manifest with this version's values.
$stage = Join-Path $root "target\release\msix-stage"
Remove-Item -Recurse -Force $stage -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force (Join-Path $stage "Assets") | Out-Null
Copy-Item $exe $stage
Copy-Item (Join-Path $msix "Assets\*") (Join-Path $stage "Assets")
$manifest = (Get-Content (Join-Path $msix "AppxManifest.template.xml") -Raw).
  Replace("{{NAME}}", $id.name).
  Replace("{{PUBLISHER}}", [Security.SecurityElement]::Escape($id.publisher)).
  Replace("{{PUBLISHER_DISPLAY}}", [Security.SecurityElement]::Escape($id.publisherDisplayName)).
  Replace("{{STORE_NAME}}", [Security.SecurityElement]::Escape($id.storeName)).
  Replace("{{VERSION}}", $version)
[IO.File]::WriteAllText((Join-Path $stage "AppxManifest.xml"), $manifest)

$out = Join-Path $root "target\release\msix"
New-Item -ItemType Directory -Force $out | Out-Null
$package = Join-Path $out "Raya_${version}_x64.msix"
& (Join-Path $bin "makeappx.exe") pack /d $stage /p $package /o | Out-Host
if ($LASTEXITCODE) { throw "makeappx failed" }

if ($TestSign) {
  # A self-signed certificate whose subject matches the package publisher. Installing the
  # package on this PC also needs that certificate trusted (Trusted People), once, as admin.
  $cert = Get-ChildItem Cert:\CurrentUser\My | Where-Object { $_.Subject -eq $id.publisher } | Select-Object -First 1
  if (-not $cert) {
    $cert = New-SelfSignedCertificate -Type Custom -Subject $id.publisher -KeyUsage DigitalSignature `
      -FriendlyName "Raya MSIX test" -CertStoreLocation Cert:\CurrentUser\My `
      -TextExtension @("2.5.29.37={text}1.3.6.1.5.5.7.3.3", "2.5.29.19={text}")
  }
  & (Join-Path $bin "signtool.exe") sign /fd SHA256 /sha1 $cert.Thumbprint $package | Out-Host
  if ($LASTEXITCODE) { throw "signtool failed" }
}
Write-Host "MSIX: $package"
