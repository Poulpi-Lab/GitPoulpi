<#
.SYNOPSIS
    Daily build of the desktop window.

.DESCRIPTION
    Builds gitpoulpi-desktop with the `release` profile of the desktop\ workspace
    (16 codegen units, no LTO). The binary lands in desktop\target\release\
    (or $env:CARGO_TARGET_DIR\release\). Packaging: build-desktop-opti (the `dist` profile).
    Linux/macOS twin: scripts/build-desktop.sh.

.EXAMPLE
    pwsh scripts/build-desktop.ps1
    build-desktop       (root shortcut, cmd or PowerShell; extra args go to cargo)
#>
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path (Split-Path -Parent $PSScriptRoot) 'desktop')

$out = if ($env:CARGO_TARGET_DIR) { Join-Path $env:CARGO_TARGET_DIR 'release' } else { 'target\release' }
$exe = Join-Path $out 'gitpoulpi-desktop.exe'

# Windows refuses to delete a running .exe but lets it be renamed: move the previous binary aside so an
# open window never fails the build's final copy. The asides are swept on a later run.
Get-ChildItem (Join-Path $out 'gitpoulpi-desktop.exe.*.old') -ErrorAction SilentlyContinue |
    Remove-Item -Force -ErrorAction SilentlyContinue
if (Test-Path $exe) { Move-Item $exe "$exe.$([DateTime]::Now.Ticks).old" }

. (Join-Path $PSScriptRoot 'wsl-helper-target.ps1')
cargo build --release --locked -p gitpoulpi-desktop @args
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host ''
Write-Host "Desktop binary ($out, from desktop\):"
if (Test-Path $exe) {
    '  {0,-17} {1,6:N1} MB' -f 'gitpoulpi-desktop', ((Get-Item $exe).Length / 1MB) | Write-Host
}
