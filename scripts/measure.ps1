# Measures Raya's memory and idle CPU: starts a release build with its own data folder,
# waits for it to settle, then sums private memory and CPU time of the app and its WebView.
# Usage:  ./scripts/measure.ps1 [-Exe target\release\raya-desktop.exe] [-Settle 25] [-Window 30]
param(
  [string]$Exe = (Join-Path (Split-Path $PSScriptRoot -Parent) "target\release\raya-desktop.exe"),
  [int]$Settle = 25,
  [int]$Window = 30,
  [string]$DataDir = ""
)
$ErrorActionPreference = "Stop"
if (-not $DataDir) { $DataDir = Join-Path $env:TEMP "raya-measure-$PID" }
New-Item -ItemType Directory -Force $DataDir | Out-Null
$env:RAYA_DATA_DIR = $DataDir
$env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $DataDir "webview"
$p = Start-Process $Exe -PassThru

function Get-Tree([int]$root) {
  # The app, its children, and the WebView2 processes that use this run's data folder.
  $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId, CommandLine
  $ids = [System.Collections.Generic.List[int]]::new(); $ids.Add($root); $i = 0
  while ($i -lt $ids.Count) {
    foreach ($c in ($all | Where-Object { $_.ParentProcessId -eq $ids[$i] })) { if (-not $ids.Contains([int]$c.ProcessId)) { $ids.Add([int]$c.ProcessId) } }
    $i++
  }
  foreach ($w in ($all | Where-Object { $_.CommandLine -and $_.CommandLine.Contains($DataDir) })) { if (-not $ids.Contains([int]$w.ProcessId)) { $ids.Add([int]$w.ProcessId) } }
  Get-Process -Id $ids -ErrorAction SilentlyContinue
}

Start-Sleep $Settle
$cpu0 = (Get-Tree $p.Id | ForEach-Object { $_.TotalProcessorTime.TotalMilliseconds } | Measure-Object -Sum).Sum
Start-Sleep $Window
$tree = Get-Tree $p.Id
$cpu1 = ($tree | ForEach-Object { $_.TotalProcessorTime.TotalMilliseconds } | Measure-Object -Sum).Sum
$priv = ($tree | Measure-Object -Property PrivateMemorySize64 -Sum).Sum
$ws = ($tree | Measure-Object -Property WorkingSet64 -Sum).Sum
"processes: {0}" -f $tree.Count
"private memory: {0:N1} MB" -f ($priv / 1MB)
"working set: {0:N1} MB" -f ($ws / 1MB)
"idle CPU over {0}s: {1:N0} ms ({2:N2}% of one core)" -f $Window, ($cpu1 - $cpu0), (($cpu1 - $cpu0) / ($Window * 10))
$tree | Sort-Object Id -Descending | ForEach-Object { Stop-Process -Id $_.Id -Force -ErrorAction SilentlyContinue }
