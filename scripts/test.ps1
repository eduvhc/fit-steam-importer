param(
    # CI: no local toolchain or installed app; Playwright must be present instead of being skipped.
    [switch]$CI,
    # CI runs these groups as parallel jobs; locally the default runs everything.
    [ValidateSet('all', 'rust', 'lint', 'ui')][string]$Only = 'all'
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'toolchain.ps1')
Use-FitToolchain

$failed = @()
function Step($name, [scriptblock]$body) {
    Write-Host "== $name" -ForegroundColor Cyan
    $global:LASTEXITCODE = 0
    try { & $body; if ($LASTEXITCODE -ne 0) { throw "exit code $LASTEXITCODE" } }
    catch { Write-Host "FAILED: $name ($_)" -ForegroundColor Red; $script:failed += $name }
}

$rust = $Only -in 'all', 'rust'; $lint = $Only -in 'all', 'lint'; $ui = $Only -in 'all', 'ui'
if ($rust) {
    # cargo-nextest when installed (CI); its runner does not run doctests, and Fit has none.
    $nextest = [bool](Get-Command cargo-nextest -ErrorAction SilentlyContinue)
    Step 'cargo test' { if ($nextest) { & $script:Cargo nextest run --manifest-path $Manifest --locked --no-fail-fast } else { & $script:Cargo test --manifest-path $Manifest --locked } }
}
if ($lint) {
    Step 'cargo fmt' { & $script:Cargo fmt --manifest-path $Manifest --check }
    Step 'cargo clippy' { & $script:Cargo clippy --manifest-path $Manifest --all-targets --locked -- -D warnings }
}
if ($ui) {
Step 'Type check (tsc)' { Push-Location $Repo; try { npx --no-install tsc -p jsconfig.json } finally { Pop-Location } }
Step 'UI tests' { Push-Location $Repo; try { node --test "ui-tests/*.test.js" } finally { Pop-Location } }
if (Test-Path (Join-Path $Repo 'node_modules\playwright')) {
    Step 'Screenshots and overflow' {
        $shots = if ($env:FIT_SHOTS_DIR) { $env:FIT_SHOTS_DIR } else { Join-Path $Repo 'ui-tests\visual\out' }
        Push-Location $Repo; try { node ui-tests/visual/shots.mjs $shots } finally { Pop-Location }
    }
} elseif ($CI) { Write-Host 'FAILED: Screenshots and overflow (Playwright is not installed; run npm ci)' -ForegroundColor Red; $failed += 'Screenshots and overflow' }
else { Write-Host '== Screenshots and overflow: skipped, Playwright is not installed' -ForegroundColor DarkGray }
}
if ($rust) { Step 'CLI smoke test' {
    $exe = Join-Path $Repo 'src-tauri\target\debug\fit-steam-importer.exe'
    $data = Join-Path ([IO.Path]::GetTempPath()) ("fit-smoke-" + [guid]::NewGuid())
    New-Item -ItemType Directory $data | Out-Null
    try {
        $env:FIT_DATA_DIR = $data; $env:FIT_LOG_DIR = Join-Path $data 'logs'
        $json = & $exe --cli status --json | Out-String
        if ($LASTEXITCODE -notin 0, 1) { throw "status exited $LASTEXITCODE" }
        $status = $json | ConvertFrom-Json
        if ($status.PSObject.Properties.Name -notcontains 'steam') { throw 'status --json has no steam field' }
        $usage = Start-Process $exe -ArgumentList '--cli', 'nonsense' -Wait -PassThru -WindowStyle Hidden -RedirectStandardOutput (Join-Path $data 'out.txt')
        if ($usage.ExitCode -ne 2) { throw "unknown command exited $($usage.ExitCode) instead of 2" }
        $global:LASTEXITCODE = 0
    } finally { Remove-Item Env:FIT_DATA_DIR, Env:FIT_LOG_DIR -ErrorAction SilentlyContinue; Remove-Item -Recurse -Force $data }
} }

if ($failed.Count) { Write-Host "Failed: $($failed -join ', ')" -ForegroundColor Red; exit 1 }
Write-Host 'All checks passed.' -ForegroundColor Green
exit 0
