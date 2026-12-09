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

function Stop-Fit {
    foreach ($process in @(Get-Fit)) {
        Write-Host "Closing Fit (PID $($process.Id))..."
        [void]$process.CloseMainWindow()
        if (-not $process.WaitForExit(20000)) { throw 'Fit did not close within 20 seconds (it may be busy). Nothing was changed; try again when it is idle.' }
    }
}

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
Start-Sleep -Seconds 4

try {
    Push-Location $Repo
    node ui-tests/visual/real-check.mjs $Out $Port
    if ($LASTEXITCODE -ne 0) { throw 'The real-app check failed.' }
} finally {
    Pop-Location
    Stop-Fit
    $normal = Start-Process -FilePath $Target -WorkingDirectory (Split-Path $Target) -PassThru
    if (Wait-Window $normal) { Write-Host "Fit restarted normally (PID $($normal.Id)) without the debugging port." }
}
Write-Host "Screenshots are in $Out"
