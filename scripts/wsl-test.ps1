# Runs the WSL tests on this machine: builds the git helper for Linux, then a full task round
# trip in the default distro (which needs git), the helper with Raya ended from outside, and
# the before and after numbers.
# Usage:  ./scripts/wsl-test.ps1 [-Only wsl_measure] [-Repo /home/me/project] [-Base main]
#   -Repo: measure on this repository of the distro (it is only read).
param([string]$Only = "", [string]$Repo = "", [string]$Base = "main")
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$target = "x86_64-unknown-linux-musl"
Push-Location $root
try {
  rustup target add $target
  cargo rustc --release -p raya-git-helper --bin raya-git-helper --target $target --target-dir target/git-helper -- "-Clinker=rust-lld" "-Clink-self-contained=yes"
  if ($LASTEXITCODE -ne 0) { throw "the git helper did not build" }
  $env:RAYA_GIT_HELPER = Join-Path $root "target\git-helper\$target\release\raya-git-helper"
  if ($Repo) { $env:RAYA_MEASURE_REPO = $Repo; $env:RAYA_MEASURE_BASE = $Base }
  # One at a time, each in a process of its own: each has its own log of processes.
  $tests = if ($Only) { @($Only) } else { @("wsl_task", "wsl_plain", "wsl_folder", "wsl_raya_skill", "wsl_raya_ended", "wsl_measure") }
  $failed = @()
  foreach ($t in $tests) {
    cargo test -p raya-core --test wsl_smoke -- $t --ignored --nocapture
    if ($LASTEXITCODE -ne 0) { $failed += $t }
  }
  if ($failed) { throw "failed: $($failed -join ', ')" }
} finally { Pop-Location }
