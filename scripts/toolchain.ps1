$script:Repo = Split-Path -Parent $PSScriptRoot
$script:Manifest = Join-Path $Repo 'src-tauri\Cargo.toml'

function Find-FitToolchain {
    if ($env:FIT_TOOLCHAIN -and (Test-Path (Join-Path $env:FIT_TOOLCHAIN 'cargo\bin\cargo.exe'))) { return $env:FIT_TOOLCHAIN }
    $codex = Join-Path $env:USERPROFILE 'Documents\Codex'
    if (Test-Path $codex) {
        $found = Get-ChildItem -LiteralPath $codex -Directory -Recurse -Depth 4 -Filter 'tauri-build' -ErrorAction SilentlyContinue |
            Where-Object { Test-Path (Join-Path $_.FullName 'cargo\bin\cargo.exe') } |
            Sort-Object LastWriteTime -Descending | Select-Object -First 1
        if ($found) { return $found.FullName }
    }
    return $null
}

function Use-FitToolchain {
    $root = Find-FitToolchain
    if ($root) {
        $llvm = (Get-ChildItem -LiteralPath $root -Directory | Where-Object Name -Like 'llvm*' | Select-Object -First 1).FullName
        $alias = Join-Path $root 'alias'
        $env:CARGO_HOME = Join-Path $root 'cargo'
        $env:RUSTUP_HOME = Join-Path $root 'rustup'
        $env:PATH = "$alias;$llvm\bin;$root\cargo\bin;$env:PATH"
        $lld = Get-ChildItem -LiteralPath "$root\rustup\toolchains" -Recurse -Filter rust-lld.exe | Select-Object -First 1 -ExpandProperty FullName
        $sdk = Join-Path $root 'sdk\xwin'
        $env:LIB = "$sdk\crt\lib\x86_64;$sdk\sdk\lib\um\x86_64;$sdk\sdk\lib\ucrt\x86_64"
        $env:INCLUDE = "$sdk\crt\include;$sdk\sdk\include\ucrt;$sdk\sdk\include\um;$sdk\sdk\include\shared;$sdk\sdk\include\winrt"
        $clangHeaders = Get-ChildItem -LiteralPath "$llvm\lib\clang" -Directory -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($clangHeaders) { $env:INCLUDE += ";$($clangHeaders.FullName)\include" }
        $env:RUSTFLAGS = "-C linker=$lld -C linker-flavor=lld-link -C link-arg=/ignore:4099"
        $env:CC = "$alias\clang-cl.exe"
        $env:CXX = "$alias\clang-cl.exe"
        $env:AR = "$llvm\bin\llvm-lib.exe"
        $env:RC = "$alias\rc.exe"
        $env:CFLAGS = '--target=x86_64-pc-windows-msvc'
        $env:CXXFLAGS = '--target=x86_64-pc-windows-msvc'
        Write-Host "Toolchain: $root"
        return (Join-Path $root 'cargo\bin\cargo.exe')
    }
    $cargo = Get-Command cargo -ErrorAction SilentlyContinue
    if ($cargo) { Write-Host "Toolchain: cargo on PATH ($($cargo.Source))"; return $cargo.Source }
    throw 'No Rust toolchain found. Install rustup (MSVC) or set FIT_TOOLCHAIN to a tauri-build folder.'
}

function Invoke-Cargo {
    param([Parameter(ValueFromRemainingArguments)][string[]]$Arguments)
    $rest = @($Arguments | Select-Object -Skip 1)
    & $script:Cargo $Arguments[0] --manifest-path $script:Manifest @rest
    if ($LASTEXITCODE -ne 0) { throw "cargo $($Arguments -join ' ') failed with exit code $LASTEXITCODE" }
}

$script:Cargo = Use-FitToolchain
