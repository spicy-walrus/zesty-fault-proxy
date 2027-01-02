# What only a running app shows on Windows: closing its window, a second start, and that quitting is the end of it.
# It starts the built app and a zesty of its own, so windows appear. From apps/studio:
#   cargo build --locked --manifest-path ../../Cargo.toml; npx tauri build --debug --no-bundle; pwsh test/windows.ps1 -App <app.exe> -Zesty <zesty.exe>
# It refuses to run where the app has settings already: it removes what it makes.
param([Parameter(Mandatory)][string]$App, [Parameter(Mandatory)][string]$Zesty)
$ErrorActionPreference = 'Stop'
$data = "$env:APPDATA\dev.zesty.studio"
if (Test-Path $data) { throw "$data is there: this is not a place to try it" }
if (Get-Process zesty-studio -ErrorAction SilentlyContinue) { throw 'zesty Studio runs already' }

Add-Type @'
using System; using System.Text; using System.Runtime.InteropServices; using System.Collections.Generic;
public static class Win {
  delegate bool Each(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] static extern IntPtr GetMenu(IntPtr h);
  [DllImport("user32.dll")] static extern IntPtr GetSubMenu(IntPtr m, int i);
  [DllImport("user32.dll")] static extern int GetMenuItemCount(IntPtr m);
  [DllImport("user32.dll")] static extern uint GetMenuItemID(IntPtr m, int i);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetMenuString(IntPtr m, uint i, StringBuilder s, int n, uint f);
  [DllImport("ntdll.dll")] public static extern int NtSuspendProcess(IntPtr process);
  [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr h, Each f, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  // All the words in a window of Windows' own.
  public static string Words(IntPtr h) { var all = new StringBuilder(); EnumChildWindows(h, (c, l) => { var s = new StringBuilder(600); GetWindowText(c, s, 600); all.Append(s).Append(" "); return true; }, IntPtr.Zero); return all.ToString(); }
  public static IntPtr Of(int id, string cls) {
    IntPtr found = IntPtr.Zero;
    EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); var c = new StringBuilder(100); GetClassName(h, c, 100); if (p == id && c.ToString() == cls) found = h; return true; }, IntPtr.Zero);
    return found;
  }
  // The id of the first item of any menu of the window whose words begin so.
  public static uint Item(IntPtr window, string words) {
    var bar = GetMenu(window);
    for (int i = 0; i < GetMenuItemCount(bar); i++) {
      var menu = GetSubMenu(bar, i);
      for (int j = 0; j < GetMenuItemCount(menu); j++) { var s = new StringBuilder(100); GetMenuString(menu, (uint)j, s, 100, 0x400); if (s.ToString().StartsWith(words)) return GetMenuItemID(menu, j); }
    }
    return 0;
  }
}
'@

$port = 9223
$home_ = Join-Path ([IO.Path]::GetTempPath()) "zesty-studio-windows-$PID"
$env:FAULT_PROXY_HOME = "$home_\zesty"; $env:FAULT_PROXY_CONTROL = '127.0.0.1:8991'; $env:FAULT_PROXY_BIN = $Zesty
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-port=$port"
New-Item -ItemType Directory -Force $home_ | Out-Null
$failed = 0
$apps = [Collections.Generic.List[object]]::new()

function Wait-Until([scriptblock]$is, [int]$ms = 10000) {
  $until = [DateTime]::Now.AddMilliseconds($ms)
  while (-not (& $is)) { if ([DateTime]::Now -gt $until) { return $false }; Start-Sleep -Milliseconds 100 }
  $true
}
# One expression in the app's page, over the web view's debugging port.
function In-Page([string]$expression) {
  $js = 'const [p] = (await (await fetch(`http://127.0.0.1:' + $port + '/json`)).json()).filter((t) => t.type === "page"); const ws = new WebSocket(p.webSocketDebuggerUrl); await new Promise((r) => (ws.onopen = r)); ws.onmessage = (m) => { process.stdout.write(String(JSON.parse(m.data).result?.result?.value ?? "")); process.exit(0); }; ws.send(JSON.stringify({ id: 1, method: "Runtime.evaluate", params: { expression: process.env.EXPRESSION, awaitPromise: true, returnByValue: true } })); setTimeout(() => process.exit(1), 8000);'
  $env:EXPRESSION = $expression
  $answer = & node --input-type=module -e $js 2>&1
  $script:nodeError = if ($LASTEXITCODE) { $answer -join "`n" } else { '' }
  if ($LASTEXITCODE) { return '' }
  $answer -join ''
}
function Start-App {
  $stderr = Join-Path $home_ "app-$([Guid]::NewGuid().ToString('N')).stderr"
  $p = Start-Process $App -PassThru -RedirectStandardError $stderr; $apps.Add($p)
  if (-not (Wait-Until { [Win]::Of($p.Id, 'Tauri Window') -ne [IntPtr]::Zero })) { throw 'no window' }
  if (-not (Wait-Until { (In-Page "document.body.innerText.length > 0") -eq 'true' } 20000)) {
    $answer = try { (Invoke-WebRequest "http://127.0.0.1:$port/json" -TimeoutSec 3 -UseBasicParsing).Content } catch { $_ | Out-String }
    $listening = try { $connections = @(Get-NetTCPConnection -State Listen -LocalPort $port -ErrorAction Stop); if ($connections.Count) { $connections | Format-Table -AutoSize | Out-String } else { 'none' } } catch { "unavailable: $_" }
    $stderrText = if (Test-Path $stderr) { Get-Content $stderr -Raw } else { '(no stderr file)' }
    $exitCode = if ($p.HasExited) { $p.ExitCode } else { 'still running' }
    $webView = @('HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'HKLM:\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}') | ForEach-Object { (Get-ItemProperty $_ -Name pv -ErrorAction SilentlyContinue).pv } | Where-Object { $_ } | Select-Object -First 1
    if (-not $webView) { $webView = '(not found)' }
    Write-Host "Node error:`n$script:nodeError`nWebView debugger /json:`n$answer`nListening on ${port}:`n$listening`nApp stderr:`n$stderrText`nApp exit code: $exitCode`nWebView2 runtime version: $webView"
    throw 'the page never came'
  }
  $p
}
function Start-Zesty {
  $said = & $Zesty start --port 8992 2>&1 | Out-String
  if ($said -notmatch 'process (\d+)') { throw "zesty didn't start: $said" }
  & $Zesty --session default read api.example.test | Out-Null
  $script:zestyId = [int]$Matches[1]
}
# A fault of the app's own, made from a request, as a person makes it.
function Arm-Own {
  curl.exe -s -m 10 -o NUL --proxy http://127.0.0.1:8992 http://api.example.test/v1/bills
  $armed = In-Page "window.__TAURI_INTERNALS__.invoke('arm', {session: 'default', flow: 1, wanted: {host: 'api.example.test', method: 'GET', path: '/v1/bills', fault: {kind: 'error', status: 503}, once: true}}).then((e) => e.id, (e) => 'not armed: ' + JSON.stringify(e))"
  if ($armed -notlike 'studio-*') { throw "$armed" }
}
function Send-Quit($app) {
  $window = [Win]::Of($app.Id, 'Tauri Window')
  [void][Win]::PostMessage($window, 0x111, [IntPtr][int64][Win]::Item($window, 'Quit zesty Studio'), [IntPtr]::Zero)
}
function Answer([string]$button) {
  $pressed = { (In-Page "(() => { const b = [...document.querySelectorAll('dialog[open] button')].find((b) => b.textContent.trim().startsWith('$button') && !b.disabled); b?.click(); return !!b })()") -eq 'true' }
  if (-not (Wait-Until $pressed 20000)) { throw "no button '$button' to press" }
}
function Case([string]$name, [scriptblock]$body) {
  $script:zestyId = 0
  try { & $body; "ok    $name" }
  catch { $script:failed++; "FAIL  $name : $_" }
  finally {
    $apps | Where-Object { -not $_.HasExited } | Stop-Process -Force; $apps.Clear()
    Get-Process zesty-studio -ErrorAction SilentlyContinue | Stop-Process -Force
    if ($script:zestyId) { Stop-Process -Id $script:zestyId -Force -ErrorAction SilentlyContinue }
    Start-Sleep -Milliseconds 800
    Remove-Item -Recurse -Force $data, "$env:FAULT_PROXY_HOME" -ErrorAction SilentlyContinue
  }
}
# Starts it again: that one must end by itself, and the window of the first must show.
function Start-App-Shows($first) {
  $second = Start-Process $App -PassThru; $apps.Add($second)
  if (-not $second.WaitForExit(5000)) { throw 'the second start runs on' }
  if (-not (Wait-Until { [Win]::IsWindowVisible([Win]::Of($first.Id, 'Tauri Window')) } 5000)) { throw "the first's window stays hidden" }
}
# Gone within 5 s of what it was told.
function Ends($app) { if (-not $app.WaitForExit(5000)) { throw 'it still runs 5 s later' } }

Case 'the X hides the window, and Windows says so, once' {
  Start-Zesty; $a = Start-App; $w = [Win]::Of($a.Id, 'Tauri Window')
  [void][Win]::PostMessage($w, 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
  if (-not (Wait-Until { -not [Win]::IsWindowVisible($w) -and [Win]::Of($a.Id, '#32770') -ne [IntPtr]::Zero } 5000)) { throw "hidden: $(-not [Win]::IsWindowVisible($w)), no message by Windows" }
  [void][Win]::PostMessage([Win]::Of($a.Id, '#32770'), 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
  if (-not (Wait-Until { [Win]::Of($a.Id, '#32770') -eq [IntPtr]::Zero } 5000)) { throw 'the message stays' }
  Start-App-Shows $a
  [void][Win]::PostMessage($w, 0x10, [IntPtr]::Zero, [IntPtr]::Zero); Start-Sleep 2
  if ([Win]::Of($a.Id, '#32770') -ne [IntPtr]::Zero) { throw 'said twice' }
  if ($a.HasExited) { throw 'the app ended' }
}
Case 'a second start shows the window of the first, and ends' {
  Start-Zesty; $a = Start-App; $w = [Win]::Of($a.Id, 'Tauri Window')
  [void][Win]::PostMessage($w, 0x10, [IntPtr]::Zero, [IntPtr]::Zero); Start-Sleep 1
  Start-App-Shows $a
}
Case 'quit with nothing armed' {
  Start-Zesty; $a = Start-App
  Send-Quit $a; Ends $a
}
Case 'quit with a fault armed, undone' {
  Start-Zesty; $a = Start-App; Arm-Own
  Send-Quit $a; Answer 'Undo the fault'; Ends $a
  $left = & $Zesty rules armed | Out-String
  if ($left -match 'studio-') { throw "still armed: $left" }
}
Case 'quit with a fault armed, and a zesty that hangs' {
  Start-Zesty; $a = Start-App; Arm-Own
  [void][Win]::NtSuspendProcess((Get-Process -Id $script:zestyId).Handle)
  Send-Quit $a; Answer 'Undo the fault'; Ends $a
}
Case 'quit with a zesty that hangs, nothing armed' {
  Start-Zesty; $a = Start-App
  [void][Win]::NtSuspendProcess((Get-Process -Id $script:zestyId).Handle)
  Send-Quit $a; Answer 'Quit'; Ends $a
}
Case 'undo all that was cut off is said at the next start, once' {
  Start-Zesty; & $Zesty --session default fail GET /v1/bills 503 | Out-Null; $a = Start-App
  Send-Quit $a
  if (-not (Wait-Until { (In-Page "[...document.querySelectorAll('dialog[open] button')].some((b) => b.textContent.startsWith('Undo all'))") -eq 'true' } 20000)) { throw 'no "Undo all" to press' }
  [void][Win]::NtSuspendProcess((Get-Process -Id $script:zestyId).Handle)
  Answer 'Undo all'; Ends $a
  $b = Start-App
  if (-not (Wait-Until { [Win]::Of($b.Id, '#32770') -ne [IntPtr]::Zero } 8000)) { throw 'nothing is said' }
  $said = [Win]::Words([Win]::Of($b.Id, '#32770'))
  if ($said -notlike '*zesty-fault-proxy rules armed*') { throw "said: $said" }
  [void][Win]::PostMessage([Win]::Of($b.Id, '#32770'), 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
  if (-not (Wait-Until { [Win]::Of($b.Id, '#32770') -eq [IntPtr]::Zero } 5000)) { throw 'the message stays' }
  Start-Sleep 1; $b | Stop-Process -Force; $b.WaitForExit()
  $c = Start-App; Start-Sleep 3
  if ([Win]::Of($c.Id, '#32770') -ne [IntPtr]::Zero) { throw 'said twice' }
}
Remove-Item -Recurse -Force $home_, "$env:LOCALAPPDATA\dev.zesty.studio" -ErrorAction SilentlyContinue
if ($failed) { throw "$failed failed" }
