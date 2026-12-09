<#
.SYNOPSIS
    Optimized build of the desktop window.

.DESCRIPTION
    Builds gitpoulpi-desktop with the `dist` profile of the desktop\ workspace (thin LTO,
    stripped): slow to build, smallest and fastest binary. It lands in desktop\target\dist\
    (or $env:CARGO_TARGET_DIR\dist\). Linux/macOS twin: scripts/build-desktop-opti.sh.

.EXAMPLE
    pwsh scripts/build-desktop-opti.ps1
    build-desktop-opti  (root shortcut, cmd or PowerShell; extra args go to cargo)
#>
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path (Split-Path -Parent $PSScriptRoot) 'desktop')

$out = if ($env:CARGO_TARGET_DIR) { Join-Path $env:CARGO_TARGET_DIR 'dist' } else { 'target\dist' }
$exe = Join-Path $out 'gitpoulpi-desktop.exe'

# Same as build-desktop: move a binary that may be running aside before the long LTO link.
Get-ChildItem (Join-Path $out 'gitpoulpi-desktop.exe.*.old') -ErrorAction SilentlyContinue |
    Remove-Item -Force -ErrorAction SilentlyContinue
if (Test-Path $exe) { Move-Item $exe "$exe.$([DateTime]::Now.Ticks).old" }

# sccache cannot cache LTO'd final links and gains little here: build without it.
. (Join-Path $PSScriptRoot 'wsl-helper-target.ps1')
$env:RUSTC_WRAPPER = ''
cargo build --profile dist --locked -p gitpoulpi-desktop @args
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host ''
Write-Host "Optimized desktop binary ($out, from desktop\):"
if (Test-Path $exe) {
    '  {0,-17} {1,6:N1} MB' -f 'gitpoulpi-desktop', ((Get-Item $exe).Length / 1MB) | Write-Host
}
