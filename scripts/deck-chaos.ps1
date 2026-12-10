# Chaos run for Send to Deck on a real Steam Deck (see scripts\deck-chaos.mjs for the scenarios).
# Restarts Fit gracefully with a local CDP port and automatic Deck updates off, runs every scenario
# against the game's copy on the Deck, then restarts Fit normally. It changes files on the Deck.
param(
    [Parameter(Mandatory)] [string]$Game,
    [string[]]$Only = @()
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'close-fit.ps1')
$fit = Get-Process 'Fit Steam Importer' -ErrorAction SilentlyContinue | Select-Object -First 1
$exe = if ($fit) { $fit.Path } else { 'D:\Games\Fit Steam Importer.exe' }
function Restart-Fit([switch]$Test) {
    $running = Get-Process 'Fit Steam Importer' -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($running) { Close-Fit -Process $running | Out-Null; Start-Sleep 2 }
    if ($Test) {
        $env:FIT_NO_AUTO_SYNC = '1'
        $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=9333 --remote-debugging-address=127.0.0.1'
    }
    Start-Process $exe
    Remove-Item Env:FIT_NO_AUTO_SYNC, Env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS -ErrorAction SilentlyContinue
    Start-Sleep 10
}
Restart-Fit -Test
try {
    node (Join-Path $PSScriptRoot 'deck-chaos.mjs') $Game @Only
} finally {
    Restart-Fit
}
