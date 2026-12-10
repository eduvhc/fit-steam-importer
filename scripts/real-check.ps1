param(
    [string]$Target = 'D:\Games\Fit Steam Importer.exe',
    [string]$Out = (Join-Path $env:TEMP 'fit-real-shots'),
    [int]$Port = 9333
)
$ErrorActionPreference = 'Stop'
$Repo = Split-Path -Parent $PSScriptRoot
if (-not (Test-Path (Join-Path $Repo 'node_modules\playwright'))) { throw 'Playwright is not installed (npm install in the repo).' }
if (-not (Test-Path $Target)) { throw "Fit is not installed at $Target." }

function Get-Fit { Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.Path -and ($_.Path -ieq $Target) } }

. (Join-Path $PSScriptRoot 'close-fit.ps1')
$LogFile = Join-Path $env:LOCALAPPDATA 'local.fit.steamimporter\debug.log'
function Stop-Fit { foreach ($process in @(Get-Fit)) { Close-Fit -Process $process -LogFile $LogFile } }

function Wait-Window($process) {
    for ($i = 0; $i -lt 40 -and -not $process.HasExited; $i++) {
        Start-Sleep -Milliseconds 500
        $process.Refresh()
        if ($process.MainWindowHandle -ne 0) { return $true }
    }
    return $false
}

Stop-Fit
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-port=$Port --remote-debugging-address=127.0.0.1"
$env:FIT_NO_AUTO_SYNC = '1'
try {
    $process = Start-Process -FilePath $Target -WorkingDirectory (Split-Path $Target) -PassThru
} finally {
    Remove-Item Env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS -ErrorAction SilentlyContinue
    Remove-Item Env:FIT_NO_AUTO_SYNC -ErrorAction SilentlyContinue
}
if (-not (Wait-Window $process)) { throw 'Fit did not open its window.' }
if (-not (Wait-FitReady $process)) { throw "Fit (PID $($process.Id)) is blank and stuck at startup: its WebView2 never started a page. Close it yourself, then run this again." }
Start-Sleep -Seconds 4

try {
    Push-Location $Repo
    node ui-tests/visual/real-check.mjs $Out $Port
    if ($LASTEXITCODE -ne 0) { throw 'The real-app check failed.' }
} finally {
    Pop-Location
    Stop-Fit
    $normal = Start-Process -FilePath $Target -WorkingDirectory (Split-Path $Target) -PassThru
    if ((Wait-Window $normal) -and (Wait-FitReady $normal)) { Write-Host "Fit restarted normally (PID $($normal.Id)) without the debugging port." }
    else { Write-Warning "Fit (PID $($normal.Id)) did not finish starting: its WebView2 never started a page. Close it yourself and start Fit again." }
}
Write-Host "Screenshots are in $Out"
