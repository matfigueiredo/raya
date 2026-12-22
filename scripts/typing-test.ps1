# Drives a Raya build with its own data and checks, on screen, that a terminal takes typing.
# The window's WebGL is refused so the terminal draws text in the page, where it can be read;
# everything before drawing (Rust, feed.ts, xterm.js) is the same.
# Usage: typing-test.ps1 -Exe <raya-desktop.exe> [-Wsl] [-WebGL]   Exit code 0 = all passed.
param([Parameter(Mandatory)][string]$Exe, [switch]$Wsl, [switch]$WebGL, [int]$Port = 0, [string]$Distro = 'Ubuntu-22.04')
$ErrorActionPreference = 'Stop'
if (-not $Port) { $l = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, 0); $l.Start(); $Port = $l.LocalEndpoint.Port; $l.Stop() }
$tag = "rt$(Get-Random -Maximum 99999)"
$d = Join-Path $env:TEMP $tag
New-Item -ItemType Directory -Force "$d\data", "$d\wv", "$d\proj" | Out-Null
if ($Wsl) {
  $proj = (wsl.exe -d $Distro --exec bash -c "mkdir -p ~/$tag && cd ~/$tag && git init -q && git -c user.name=t -c user.email=t@example.invalid commit -q --allow-empty -m init && pwd").Trim()
} else {
  $proj = "$d\proj"; git -C $proj init -q
  git -C $proj -c user.name=t -c user.email=t@example.invalid commit -q --allow-empty -m init
}
Add-Type -Namespace W -Name U -MemberDefinition '[DllImport("user32.dll")] public static extern bool ShowWindow(System.IntPtr h, int c); [DllImport("user32.dll")] public static extern bool IsIconic(System.IntPtr h);'
$none = [Threading.CancellationToken]::None
$script:n = 0; $script:errors = @(); $results = [Collections.Generic.List[string]]::new()

function Send-Cdp($method, $params = @{}) {
  $script:n++; $id = $script:n
  $m = @{ id = $id; method = $method; params = $params } | ConvertTo-Json -Depth 8 -Compress
  $ws.SendAsync([ArraySegment[byte]]::new([Text.Encoding]::UTF8.GetBytes($m)), 'Text', $true, $none).Wait()
  while ($true) {
    $sb = [IO.MemoryStream]::new()
    do { $b = [byte[]]::new(262144); $task = $ws.ReceiveAsync([ArraySegment[byte]]::new($b), $none); if (-not $task.Wait(60000)) { throw "the window stopped answering ($method)" }; $r = $task.Result; $sb.Write($b, 0, $r.Count) } until ($r.EndOfMessage)
    $j = [Text.Encoding]::UTF8.GetString($sb.ToArray()) | ConvertFrom-Json
    if ($j.id -eq $id) { return $j.result }
    if ($j.method -match 'exceptionThrown|entryAdded') { $script:errors += ($j.params | ConvertTo-Json -Depth 6 -Compress) }
  }
}
function Eval($js) { $r = Send-Cdp 'Runtime.evaluate' @{ expression = $js; awaitPromise = $true; returnByValue = $true }; if ($r.exceptionDetails) { throw "page: $($r.exceptionDetails.exception.description) $($r.exceptionDetails.exception.value) [$($expression)$js]" }; $r.result.value }
function Press($key, $vk, $mod = 0, $text = '') {
  $k = @{ type = 'keyDown'; key = $key; windowsVirtualKeyCode = $vk; modifiers = $mod }; if ($text) { $k.text = $text }
  $null = Send-Cdp 'Input.dispatchKeyEvent' $k
  $null = Send-Cdp 'Input.dispatchKeyEvent' @{ type = 'keyUp'; key = $key; windowsVirtualKeyCode = $vk; modifiers = $mod }
}
function Type-Text($s, $ms = 15) { foreach ($c in "$s".ToCharArray()) { $vk = if ("$c" -match '[a-zA-Z0-9 ]') { [int][char]::ToUpper($c) } else { 0 }; Press "$c" $vk 0 "$c"; if ($ms) { Start-Sleep -Milliseconds $ms } } }
function Enter { Press 'Enter' 13 0 "`r" }
# The rows of the terminal in front, as drawn.
function Screen { (Eval "(()=>{const x=[...document.querySelectorAll('.xterm')].find(e=>e.offsetParent&&e.getBoundingClientRect().width>50);return x?[...x.querySelectorAll('.xterm-rows>div')].map(r=>r.textContent.replace(/\u00a0/g,' ').trimEnd()).join('\n'):''})()") -split "`n" }
function Wait-Screen([scriptblock]$ok, $seconds) { $end = (Get-Date).AddSeconds($seconds); do { $s = Screen; if (& $ok $s) { return $true }; Start-Sleep -Milliseconds 100 } while ((Get-Date) -lt $end); $false }
function Save-Shot($name) { $s = Send-Cdp 'Page.captureScreenshot' @{ format = 'png' }; $f = Join-Path $d "$(Split-Path (Split-Path $Exe) -Leaf)-$(if($Wsl){'wsl-'})$(if($WebGL){'webgl-'})$name.png"; [IO.File]::WriteAllBytes($f, [Convert]::FromBase64String($s.data)); $f }
function Step($name, [scriptblock]$body) {
  $w = [Diagnostics.Stopwatch]::StartNew(); $why = & $body | Select-Object -Last 1
  if ($why) { $results.Add("FAIL $name ($([int]$w.Elapsed.TotalSeconds)s): $why"); throw 'stop' }
  $results.Add("ok   $name ($([Math]::Round($w.Elapsed.TotalSeconds,1))s)")
}
# Types key by key; every key must show before the next one is pressed.
function Check-Typing($text) {
  for ($i = 1; $i -le $text.Length; $i++) {
    Type-Text $text[$i - 1] 0; $part = $text.Substring(0, $i).TrimEnd()
    if (-not (Wait-Screen { param($s) @($s | Where-Object { $_.Contains($part) }).Count -gt 0 } 4)) { return "key $i ('$($text[$i-1])') never showed; screen: $((Screen | Where-Object { $_ } | Select-Object -Last 2) -join ' / ')" }
  }
}
function Check-Run($cmd, $out, $seconds = 10) { Type-Text $cmd; Enter; if (-not (Wait-Screen { param($s) $s -ccontains $out } $seconds)) { return "'$out' never showed after '$cmd'; screen: $((Screen | Where-Object { $_ } | Select-Object -Last 3) -join ' / ')" } }

$p = $null; $ws = $null; $code = 1
try {
  $env:RAYA_DATA_DIR = "$d\data"; $env:WEBVIEW2_USER_DATA_FOLDER = "$d\wv"; $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-port=$Port"
  $p = Start-Process $Exe -PassThru
  $t = $null; foreach ($i in 1..40) { Start-Sleep -Milliseconds 500; try { $t = (Invoke-RestMethod "http://127.0.0.1:$Port/json" -TimeoutSec 2) | Where-Object { $_.type -eq 'page' -and $_.url -match 'tauri' } | Select-Object -First 1 } catch {}; if ($t) { break } }
  if (-not $t) { throw 'the window did not open' }
  $ws = [Net.WebSockets.ClientWebSocket]::new(); $ws.ConnectAsync([uri]$t.webSocketDebuggerUrl, $none).Wait()
  foreach ($x in 'Runtime', 'Log', 'Page') { $null = Send-Cdp "$x.enable" }
  Start-Sleep 2
  $dist = if ($Wsl) { "'$Distro'" } else { 'null' }
  $null = Eval "window.__TAURI_INTERNALS__.invoke('add_project',{path:$($proj | ConvertTo-Json),distro:$dist,mode:null}).then(p=>p.id)"
  $noGl = if ($WebGL) { '' } else { "const g=HTMLCanvasElement.prototype.getContext;HTMLCanvasElement.prototype.getContext=function(k,...a){return /webgl/.test(k)?null:g.call(this,k,...a)};" }
  $null = Send-Cdp 'Page.addScriptToEvaluateOnNewDocument' @{ source = "$noGl window.__sent='';window.__term='';const f=window.fetch;window.fetch=function(u,o){const s=String(u&&u.url||u);if(/pty_write/.test(s)&&typeof(o&&o.body)==='string'){try{const b=JSON.parse(o.body);window.__term=b.id;window.__sent+=b.data}catch{}}return f.apply(this,arguments)};" }
  $null = Send-Cdp 'Page.reload'; Start-Sleep 4
  $p.Refresh(); $hwnd = $p.MainWindowHandle

  Step 'open a terminal' { Press 'T' 84 10; if (-not (Wait-Screen { param($s) @($s | Where-Object { $_ -match '\S' }).Count -gt 0 } 25)) { if (-not $WebGL) { 'no prompt' } }; Start-Sleep 3 }
  if ($WebGL) {
    # Drawn by the graphics card: judged by the picture.
    $null = Eval "document.querySelector('.xterm-helper-textarea').focus()"
    Type-Text 'echo raya-teste-123' 120; Enter; Start-Sleep 2; $results.Add("look $(Save-Shot 'typed')"); $code = 0; return
  }
  $null = Eval "document.querySelector('.xterm-helper-textarea').focus()"
  Step 'type key by key: echo raya-teste-123' { Check-Typing 'echo raya-teste-123' }
  Step 'its output shows' { Enter; if (-not (Wait-Screen { param($s) $s -ccontains 'raya-teste-123' } 8)) { 'no output' } }
  # The commands of the test stay out of the shell's saved history from here on.
  if ($Wsl) { Type-Text ' unset HISTFILE' } else { Type-Text 'Set-PSReadLineOption -HistorySaveStyle SaveNothing' }; Enter; Start-Sleep 1
  Step '20 commands in a row' { foreach ($i in 1..20) { $e = Check-Run "echo cmd-$i-ok" "cmd-$i-ok"; if ($e) { return $e } } }
  Step 'paste' {
    $null = Eval "window.dispatchEvent(new CustomEvent('raya:paste',{detail:{id:window.__term,text:'echo colado-áéç-456'}}))"
    if (-not (Wait-Screen { param($s) @($s | Where-Object { $_.Contains('echo colado-áéç-456') }).Count -gt 0 } 6)) { return 'the pasted text never showed' }
    Enter; if (-not (Wait-Screen { param($s) $s -ccontains 'colado-áéç-456' } 6)) { 'no output of the pasted command' } }
  $big = "$d\big.txt"; $sw = [IO.StreamWriter]::new($big); 1..780000 | ForEach-Object { $sw.WriteLine("line $_ abcdefghijklmnopqrstuvwxyz 0123456789 abcdefghijklmnop") }; $sw.Close()
  $bigIn = if ($Wsl) { (wsl.exe -d $Distro --exec wslpath -a ($big -replace '\\', '/')).Trim() } else { $big }
  $cat = if ($Wsl) { "cat $bigIn; echo fim-`$((40+{0}))" } else { "cmd /c type $bigIn; echo fim-`$(40+{0})" }
  Step "print a $([int]((Get-Item $big).Length/1MB)) MB file" { Check-Run ($cat -f 2) 'fim-42' 420 }
  Step 'type after it' { Check-Run 'echo depois-1' 'depois-1' }
  Step 'minimize during output, restore' {
    Type-Text ($cat -f 3); Enter; Start-Sleep 1; $null = [W.U]::ShowWindow($hwnd, 6); Start-Sleep 4; $min = [W.U]::IsIconic($hwnd); Start-Sleep 4; $null = [W.U]::ShowWindow($hwnd, 4)
    if (-not $min) { return 'the window did not minimize' }
    if (-not (Wait-Screen { param($s) $s -ccontains 'fim-43' } 420)) { return 'the output never ended' }
    Check-Run 'echo depois-2' 'depois-2' }
  Step 'close a tab during output' {
    $first = Eval 'window.__term'; Press 'T' 84 10; Start-Sleep 6; $null = Eval "[...document.querySelectorAll('.xterm')].find(e=>e.offsetParent&&e.getBoundingClientRect().width>50).querySelector('textarea').focus()"
    Type-Text ($cat -f 4); Enter; Start-Sleep 1; if ((Eval 'window.__term') -eq $first) { return 'the second terminal did not take the keyboard' }
    Press 'W' 87 10; Start-Sleep 3; if ((Eval "document.querySelectorAll('.xterm').length") -ne 1) { return 'the tab did not close' }
    $null = Eval "document.querySelector('.xterm-helper-textarea').focus()"; Check-Run 'echo depois-3' 'depois-3' }
  $code = 0
} catch { if ("$_" -ne 'stop') { $results.Add("FAIL test broke: $_") } }
finally {
  if ($ws -and $ws.State -eq 'Open') { try { $results.Add("shot $(Save-Shot 'end')") } catch {}; $ws.Dispose() }
  if ($p) { $p.Refresh(); if ($p.HasExited) { $results.Add("the app had closed by itself, code $($p.ExitCode)"); $code = 1 } else { $null = $p.CloseMainWindow(); if (-not $p.WaitForExit(8000)) { Stop-Process -Id $p.Id -Confirm:$false } } }
  if ($Wsl -and $tag -match '^rt\d+$') { wsl.exe -d $Distro --exec bash -c "cd ~ && rm -rf ./$tag" }
  if (Test-Path "$d\big.txt") { Remove-Item "$d\big.txt" }
  "== $Exe$(if($Wsl){' (WSL)'}): $(if($code){'FAILED'}else{'PASSED'})"; $results; "page errors: $($script:errors.Count)"; $script:errors | Select-Object -First 5 | ForEach-Object { $_.Substring(0, [Math]::Min(400, $_.Length)) }
}
exit $code
