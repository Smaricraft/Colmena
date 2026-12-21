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

if ($driver) {
  Write-Host '== WebView2 session straight through msedgedriver (verbose)'
  $dlog = Join-Path $logDir 'msedgedriver-direct.log'
  $d = Start-Process -FilePath $driver -ArgumentList '--port=9515', '--verbose', "--log-path=$dlog" -PassThru
  Start-Sleep -Seconds 3
  $body = @{ capabilities = @{ alwaysMatch = @{ browserName = 'webview2'; 'ms:edgeOptions' = @{ binary = $app; webviewOptions = @{} } } } } | ConvertTo-Json -Depth 6
  try {
    $r = Invoke-RestMethod -Method Post -Uri 'http://127.0.0.1:9515/session' -Body $body -ContentType 'application/json' -TimeoutSec 90
    Write-Host "session created: $($r.value.sessionId)"
    Invoke-RestMethod -Method Delete -Uri "http://127.0.0.1:9515/session/$($r.value.sessionId)" -TimeoutSec 30 | Out-Null
  } catch { Write-Host "session failed: $($_.Exception.Message) $($_.ErrorDetails.Message)" }
  Stop-Process -Id $d.Id -Force -ErrorAction SilentlyContinue
  Get-Process colmena-desktop -ErrorAction SilentlyContinue | Stop-Process -Force
  if (Test-Path $dlog) { Get-Content $dlog -Tail 60 }
}
exit 0
