# Local end-to-end test of the in-app updater. Builds two copies of Fit under a separate test
# identifier and name (own install folder, own app data, own single-instance lock), serves a fake
# latest.json from 127.0.0.1, and checks: update found, background download with progress,
# quiet install (no wizard), relaunch on the new version, and user data kept.
# Needs the updater signing key at %USERPROFILE%\.tauri\fit-steam-importer.key (read, never printed).
# Never touches the real Fit install, its data, Steam collections, Vibepollo or the Deck.
param([int]$Port = 8765, [int]$CdpPort = 9334)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'toolchain.ps1')
. (Join-Path $PSScriptRoot 'close-fit.ps1')

$Name = 'Fit Update Test'
$Identifier = 'local.fit.steamimporter.updatetest'
$work = Join-Path $env:TEMP 'fit-update-e2e'
$feed = Join-Path $work 'feed'
$data = Join-Path $env:LOCALAPPDATA $Identifier
$installDir = Join-Path $env:LOCALAPPDATA "$Name"
$exe = Join-Path $installDir "fit-steam-importer.exe"
$keyFile = Join-Path $env:USERPROFILE '.tauri\fit-steam-importer.key'
if (-not (Test-Path $keyFile)) { throw 'The updater signing key is missing, so signed test updates cannot be built.' }
if (Test-Path $installDir) { throw "$installDir already exists; remove the old test install first." }
Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $feed, (Join-Path $work 'games') | Out-Null

function Build-Version([string]$Version) {
    $config = @{
        identifier = $Identifier; productName = $Name; version = $Version
        plugins = @{ updater = @{ endpoints = @("http://127.0.0.1:$Port/latest.json"); dangerousInsecureTransportProtocol = $true } }
    } | ConvertTo-Json -Depth 6 -Compress
    $configFile = Join-Path $work "config-$Version.json"
    [IO.File]::WriteAllText($configFile, $config)
    $env:TAURI_SIGNING_PRIVATE_KEY = (Get-Content -Raw -LiteralPath $keyFile)
    $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = ''
    try {
        Push-Location $Repo
        npx tauri build --bundles nsis --config $configFile | Out-Host
        if ($LASTEXITCODE -ne 0) { throw "Building test version $Version failed." }
    } finally {
        Pop-Location
        Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY, Env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD -ErrorAction SilentlyContinue
    }
    $setup = Get-ChildItem (Join-Path $Repo 'src-tauri\target\release\bundle\nsis') -Filter "${Name}_${Version}_*-setup.exe" | Select-Object -First 1
    $copy = Join-Path $work (Split-Path $setup -Leaf)
    Copy-Item $setup.FullName $copy
    Copy-Item "$($setup.FullName).sig" "$copy.sig"
    return $copy
}

$old = Build-Version '1.0.0'
$new = Build-Version '9.9.9'
Copy-Item $new (Join-Path $feed 'setup.exe')
@{ version = '9.9.9'; notes = 'Update test'; pub_date = (Get-Date).ToUniversalTime().ToString('o')
   platforms = @{ 'windows-x86_64' = @{ signature = (Get-Content -Raw "$new.sig").Trim(); url = "http://127.0.0.1:$Port/setup.exe" } } } |
    ConvertTo-Json -Depth 5 | ForEach-Object { [IO.File]::WriteAllText((Join-Path $feed 'latest.json'), $_) }

Write-Host 'Installing test version 1.0.0 quietly...'
Start-Process -FilePath $old -ArgumentList '/S' -Wait
if (-not (Test-Path $exe)) { throw "The quiet install did not create $exe." }

# Seed user data the update must keep. The Deck stays off and the games folder is empty.
New-Item -ItemType Directory -Force $data, (Join-Path $data 'logs') | Out-Null
@{ gamesFolder = (Join-Path $work 'games'); deckEnabled = $false; deckAutoSync = $false } | ConvertTo-Json | ForEach-Object { [IO.File]::WriteAllText((Join-Path $data 'settings.json'), $_) }
'steamdeck.test ssh-ed25519 AAAATESTKEY' | Set-Content (Join-Path $data 'deck_known_hosts')
'test key, not a real key' | Set-Content (Join-Path $data 'deck_ed25519')
'[1] seeded' | Set-Content (Join-Path $data 'logs\crash.log')
$kept = 'settings.json', 'deck_known_hosts', 'deck_ed25519', 'logs\crash.log'
$before = @{}; foreach ($file in $kept) { $before[$file] = (Get-FileHash (Join-Path $data $file)).Hash }

$server = Start-Process -FilePath python -ArgumentList '-m', 'http.server', $Port, '--bind', '127.0.0.1', '--directory', $feed -PassThru -WindowStyle Hidden
$running = $null
try {
    $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-port=$CdpPort --remote-debugging-address=127.0.0.1"
    $env:FIT_NO_AUTO_SYNC = '1'
    try { $app = Start-Process -FilePath $exe -PassThru } finally { Remove-Item Env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS, Env:FIT_NO_AUTO_SYNC -ErrorAction SilentlyContinue }
    for ($i = 0; $i -lt 40 -and $app.MainWindowHandle -eq 0; $i++) { Start-Sleep -Milliseconds 500; $app.Refresh() }
    Start-Sleep -Seconds 3
    $versionBefore = (Get-Item $exe).VersionInfo.ProductVersion
    $started = Get-Date

    Push-Location $Repo
    try { node ui-tests/visual/update-e2e.mjs $CdpPort; if ($LASTEXITCODE -ne 0) { throw 'The update flow failed in the app.' } } finally { Pop-Location }

    if (-not $app.WaitForExit(30000)) { throw 'The old version did not exit for the update.' }
    for ($i = 0; $i -lt 120 -and -not $running; $i++) {
        Start-Sleep -Milliseconds 500
        $running = Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.Path -ieq $exe -and $_.StartTime -gt $started } | Select-Object -First 1
    }
    if (-not $running) { throw 'Fit did not relaunch after the quiet update.' }
    $versionAfter = (Get-Item $exe).VersionInfo.ProductVersion
    if ($versionAfter -notlike '9.9.9*') { throw "Expected 9.9.9 after the update, found $versionAfter." }
    $changed = @($kept | Where-Object { -not (Test-Path (Join-Path $data $_)) -or (Get-FileHash (Join-Path $data $_)).Hash -ne $before[$_] })
    if ($changed) { throw "User data changed by the update: $($changed -join ', ')" }
    Write-Host "PASS: $versionBefore -> $versionAfter, quiet install, relaunched (PID $($running.Id)), $($kept.Count) user files kept."
} finally {
    if ($running) { $running.Refresh(); for ($i = 0; $i -lt 20 -and $running.MainWindowHandle -eq 0; $i++) { Start-Sleep -Milliseconds 500; $running.Refresh() }; Close-Fit -Process $running -LogFile (Join-Path $data 'debug.log') }
    Stop-Process -Id $server.Id -ErrorAction SilentlyContinue
    $uninstaller = Join-Path $installDir 'uninstall.exe'
    # The uninstaller refuses while the just-closed app is still exiting, so give it a moment and retry.
    for ($i = 0; $i -lt 5 -and (Test-Path $uninstaller); $i++) { Start-Sleep -Seconds 3; Start-Process -FilePath $uninstaller -ArgumentList '/S' -Wait; Start-Sleep -Seconds 3 }
    if (Test-Path $installDir) { Write-Warning "The test install is still in $installDir; run its uninstall.exe /S." }
    Remove-Item -Recurse -Force $data, $work -ErrorAction SilentlyContinue
}
