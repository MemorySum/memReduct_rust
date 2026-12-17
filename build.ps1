# Build helper for Mem Reduct (Rust).
#
# The GNU toolchain needs the MinGW-w64 tools on PATH: windows-sys declares
# its imports as raw-dylib, and rustc calls dlltool (which in turn needs the
# assembler) to turn them into import libraries.
#
# Usage:
#   pwsh -File build.ps1                          # cargo build --release
#   pwsh -File build.ps1 build -p memreduct-cli
#   pwsh -File build.ps1 run --release -p memreduct-cli -- status
#
# This script deliberately has no param() block: every argument is taken
# from $args and handed to cargo unchanged.

$ErrorActionPreference = 'Stop'

function Find-MingwBin {
    if ($env:MINGW_HOME) {
        $candidate = Join-Path $env:MINGW_HOME 'bin'
        if (Test-Path (Join-Path $candidate 'gcc.exe')) { return $candidate }
    }

    $packages = Join-Path $env:LOCALAPPDATA 'Microsoft\WinGet\Packages'
    if (Test-Path $packages) {
        $found = Get-ChildItem $packages -Directory -Filter 'BrechtSanders.WinLibs*' -ErrorAction SilentlyContinue |
            ForEach-Object { Join-Path $_.FullName 'mingw64\bin' } |
            Where-Object { Test-Path (Join-Path $_ 'gcc.exe') } |
            Select-Object -First 1
        if ($found) { return $found }
    }

    foreach ($name in @('x86_64-w64-mingw32-gcc.exe', 'gcc.exe')) {
        $command = Get-Command $name -ErrorAction SilentlyContinue
        if ($command) { return (Split-Path $command.Source -Parent) }
    }

    return $null
}

$mingw = Find-MingwBin
if (-not $mingw) {
    throw 'MinGW-w64 was not found. Install it with: winget install BrechtSanders.WinLibs.POSIX.MSVCRT  (or set MINGW_HOME).'
}

$CargoArgs = @($args)
if ($CargoArgs.Count -eq 0) {
    $CargoArgs = @('build', '--release')
}

$env:PATH = "$mingw;$env:USERPROFILE\.cargo\bin;$env:PATH"
Write-Host "MinGW: $mingw"

& cargo @CargoArgs
exit $LASTEXITCODE
