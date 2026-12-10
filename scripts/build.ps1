param(
    [switch]$Install,
    [string]$Target = 'D:\Games\Fit Steam Importer.exe'
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'toolchain.ps1')

$built = Join-Path $Repo 'src-tauri\target\release\fit-steam-importer.exe'
$testScript = Join-Path $PSScriptRoot 'test.ps1'
$logFile = Join-Path $env:LOCALAPPDATA 'local.fit.steamimporter\debug.log'

if ($Install) {
    if (Test-Path $testScript) {
        & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $testScript
        if ($LASTEXITCODE -ne 0) { throw 'Tests failed. The installed app was not replaced.' }
    } else {
        Invoke-Cargo test --locked
    }
}

Invoke-Cargo build --release --locked
if (-not (Test-Path $built) -or (Get-Item $built).Length -eq 0) { throw "The build did not produce $built." }
Write-Host "Built $built"
if (-not $Install) { return }

function Get-Running {
    Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.Path -and ($_.Path -ieq $Target) }
}

. (Join-Path $PSScriptRoot 'close-fit.ps1')
foreach ($process in @(Get-Running)) { Close-Fit -Process $process -LogFile $logFile }

# In-place update: only the exe is swapped. User data lives in the app data folder and is checked after.
$dataDir = Split-Path $logFile
$kept = 'settings.json', 'collections.json', 'deck.json', 'deck_known_hosts', 'deck_ed25519', 'deck_ed25519.pub', 'launch-tests.json'
$before = @{}
foreach ($name in $kept) { $file = Join-Path $dataDir $name; if (Test-Path $file) { $before[$name] = (Get-FileHash -LiteralPath $file).Hash } }

$backup = Join-Path $env:TEMP 'Fit Steam Importer.exe.bak'
$hadPrevious = Test-Path $Target
if ($hadPrevious) { Copy-Item -LiteralPath $Target -Destination $backup -Force }
Copy-Item -LiteralPath $built -Destination $Target -Force
$started = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()
$process = Start-Process -FilePath $Target -WorkingDirectory (Split-Path $Target) -PassThru

$window = $false
for ($i = 0; $i -lt 30 -and -not $process.HasExited; $i++) {
    Start-Sleep -Milliseconds 500
    $process.Refresh()
    if ($process.MainWindowHandle -ne 0) { $window = $true; break }
}

if ($window -and -not (Wait-FitReady $process)) {
    throw "The new Fit (PID $($process.Id)) opened a window but its WebView2 never started a page, so it is blank and stuck at startup. The new exe is in place. Close it yourself (taskbar, Close window), then start Fit again."
}

if (-not $window) {
    Write-Warning 'The new build did not open its window. Restoring the previous exe.'
    if (-not $process.HasExited) { $process.Kill(); $process.WaitForExit(5000) | Out-Null }
    if ($hadPrevious) {
        Copy-Item -LiteralPath $backup -Destination $Target -Force
        Remove-Item -LiteralPath $backup -Force
        Start-Process -FilePath $Target -WorkingDirectory (Split-Path $Target) | Out-Null
    }
    throw 'Install failed; the previous version was restored.'
}

Write-Host "Fit is running (PID $($process.Id)) with window '$($process.MainWindowTitle)'."
$lost = @($before.Keys | Where-Object { -not (Test-Path (Join-Path $dataDir $_)) -or ($_ -like 'deck_*' -and (Get-FileHash -LiteralPath (Join-Path $dataDir $_)).Hash -ne $before[$_]) })
if ($lost) { Write-Warning "User data missing after the update: $($lost -join ', ')" } else { Write-Host "User data kept ($($before.Count) files checked in the app data folder)." }
$scanned = $false
for ($i = 0; $i -lt 40 -and -not $scanned; $i++) {
    Start-Sleep -Milliseconds 500
    if (Test-Path $logFile) {
        $scanned = [bool](Get-Content -LiteralPath $logFile -Tail 400 | Where-Object {
            $_ -match '^\[(\d+)\] (.*)$' -and [int64]$Matches[1] -ge $started -and $Matches[2] -match 'Steam library|Games folder'
        })
    }
}
if ($scanned) { Write-Host 'debug.log shows the startup scan.' } else { Write-Warning 'No scan was logged yet (Scan when Fit starts may be off).' }
if ($hadPrevious) { Remove-Item -LiteralPath $backup -Force }
Write-Host "Installed $Target"
