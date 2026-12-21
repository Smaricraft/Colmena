# Diagnostics for the e2e step on windows-latest. Never fails the job; output goes to the log and to $env:E2E_LOG_DIR.
$ErrorActionPreference = 'Continue'
$logDir = $env:E2E_LOG_DIR
New-Item -ItemType Directory -Force $logDir | Out-Null
$app = Join-Path $env:GITHUB_WORKSPACE 'target\release\colmena-desktop.exe'

Write-Host '== Session'
whoami
[Environment]::UserInteractive
query user 2>&1
Get-Process -Name explorer -ErrorAction SilentlyContinue | Select-Object Id, SessionId

Write-Host '== WebView2 and Edge versions'
foreach ($k in @(
    'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}',
    'HKLM:\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}',
    'HKCU:\Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}',
    'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{56EB18F8-B008-4CBD-B6D2-8C97FE7E9062}')) {
  $pv = (Get-ItemProperty -Path $k -Name pv -ErrorAction SilentlyContinue).pv
  Write-Host "$k = $pv"
}
Get-ChildItem 'C:\Program Files (x86)\Microsoft\EdgeWebView\Application' -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Name
Get-Command msedgedriver.exe -All -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source
$driver = Get-ChildItem "$env:LOCALAPPDATA\colmena-e2e\msedgedriver" -Recurse -Filter msedgedriver.exe -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty FullName
Write-Host "cached msedgedriver: $driver"
if ($driver) { & $driver --version }

Write-Host '== Launch the app directly for 15 s'
$p = Start-Process -FilePath $app -PassThru
Start-Sleep -Seconds 15
$p.Refresh()
Write-Host "HasExited=$($p.HasExited) ExitCode=$(if ($p.HasExited) { $p.ExitCode } else { 'n/a' }) MainWindowTitle='$($p.MainWindowTitle)'"
Get-Process msedgewebview2 -ErrorAction SilentlyContinue | Select-Object Id, SessionId, StartTime | Format-Table | Out-String | Write-Host
if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
Start-Sleep -Seconds 2
Get-ChildItem "$env:LOCALAPPDATA\com.smaricraft.colmena" -Recurse -Depth 2 -ErrorAction SilentlyContinue | Select-Object -First 20 FullName | Out-String | Write-Host

function Test-Session([string]$name, [string[]]$extraArgs, [hashtable]$envVars) {
  Write-Host "== Variant $name"
  Get-Process colmena-desktop, msedgewebview2 -ErrorAction SilentlyContinue | Stop-Process -Force
  Start-Sleep -Seconds 2
  $saved = @{}
  foreach ($k in $envVars.Keys) { $saved[$k] = [Environment]::GetEnvironmentVariable($k); [Environment]::SetEnvironmentVariable($k, $envVars[$k]) }
  $dlog = Join-Path $logDir "msedgedriver-$name.log"
  $d = Start-Process -FilePath $driver -ArgumentList '--port=9515', '--verbose', "--log-path=$dlog" -PassThru
  foreach ($k in $envVars.Keys) { [Environment]::SetEnvironmentVariable($k, $saved[$k]) }
  Start-Sleep -Seconds 3
  $opts = @{ binary = $app; webviewOptions = @{} }
  if ($extraArgs) { $opts.args = $extraArgs }
  $body = @{ capabilities = @{ alwaysMatch = @{ browserName = 'webview2'; 'ms:edgeOptions' = $opts } } } | ConvertTo-Json -Depth 6
  try {
    $r = Invoke-RestMethod -Method Post -Uri 'http://127.0.0.1:9515/session' -Body $body -ContentType 'application/json' -TimeoutSec 90
    Write-Host "RESULT ${name}: session created"
    $t = Invoke-RestMethod -Method Get -Uri "http://127.0.0.1:9515/session/$($r.value.sessionId)/title" -TimeoutSec 30
    Write-Host "RESULT ${name}: title=$($t.value)"
    Invoke-RestMethod -Method Delete -Uri "http://127.0.0.1:9515/session/$($r.value.sessionId)" -TimeoutSec 30 | Out-Null
  } catch { Write-Host "RESULT ${name}: session failed: $($_.Exception.Message)" }
  Write-Host 'DevToolsActivePort files:'
  Get-ChildItem -Path "$env:LOCALAPPDATA\com.smaricraft.colmena", (Split-Path $app), $env:TEMP -Recurse -Depth 3 -Filter DevToolsActivePort -ErrorAction SilentlyContinue | ForEach-Object { "$($_.FullName) [$($_.LastWriteTime)]" } | Write-Host
  Stop-Process -Id $d.Id -Force -ErrorAction SilentlyContinue
  Get-Process colmena-desktop -ErrorAction SilentlyContinue | Stop-Process -Force
}

Write-Host '== Edge and WebView2 policies'
foreach ($k in 'HKLM:\SOFTWARE\Policies\Microsoft\Edge', 'HKCU:\SOFTWARE\Policies\Microsoft\Edge', 'HKLM:\SOFTWARE\Policies\Microsoft\Edge\WebView2', 'HKLM:\SOFTWARE\Policies\Microsoft\EdgeUpdate') {
  if (Test-Path $k) { Write-Host "-- $k"; Get-Item $k | Out-String | Write-Host; Get-ChildItem $k -Recurse -ErrorAction SilentlyContinue | Out-String | Write-Host }
}
Get-ChildItem env: | Where-Object Name -like 'WEBVIEW2*' | Out-String | Write-Host

Write-Host '== Direct launch with WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222'
Get-Process colmena-desktop, msedgewebview2 -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Seconds 2
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=9222'
$p = Start-Process -FilePath $app -PassThru
Remove-Item env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS
Start-Sleep -Seconds 15
Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | Where-Object { $_.CommandLine -notmatch '--type=' } | ForEach-Object { Write-Host "browser cmd: $($_.CommandLine)" }
try { Invoke-RestMethod -Uri 'http://127.0.0.1:9222/json/version' -TimeoutSec 10 | Out-String | Write-Host } catch { Write-Host "port 9222: $($_.Exception.Message)" }
Get-ChildItem -Path "$env:LOCALAPPDATA\com.smaricraft.colmena" -Recurse -Depth 3 -Filter DevToolsActivePort -ErrorAction SilentlyContinue | ForEach-Object { Write-Host "found $($_.FullName)" }
Get-Process colmena-desktop, msedgewebview2 -ErrorAction SilentlyContinue | Stop-Process -Force

if ($driver) {
  $appData = "$env:LOCALAPPDATA\com.smaricraft.colmena"
  Test-Session 'baseline' $null @{}
}
exit 0
