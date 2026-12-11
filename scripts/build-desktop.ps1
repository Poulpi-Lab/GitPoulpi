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

# Windows refuses to delete a running .exe (an open window) but
# lets it be renamed: move the previous binaries aside before building so the
# final copy never fails with "Access denied" after a long link. The running
# processes keep their renamed image; the asides are swept on a later run.
#
# The aside is copied straight back to the old name (the copy is not running,
# so cargo can still replace it): the launcher path must never be missing
# during the build. Shortcuts and taskbar pins name that path, and when the
# shell resolves a link whose target is missing it follows NTFS link tracking
# (the file's object id) to another name of the same file and rewrites the
# .lnk. Cargo's build-dir layout makes target\<profile>\<bin>.exe a hard link
# to target\<profile>\build\<crate>\<hash>\out\<bin>.exe, so a pin resolved
# mid-build was re-pointed into a hash folder a later build empties. Keep the
# copy (docs/developer/where-we-are.md, "Conventions that bit us").
Get-ChildItem (Join-Path $out 'gitpoulpi-desktop.exe.*.old') -ErrorAction SilentlyContinue |
    Remove-Item -Force -ErrorAction SilentlyContinue
if (Test-Path $exe) {
    $old = "$exe.$([DateTime]::Now.Ticks).old"
    Move-Item $exe $old
    Copy-Item $old $exe
}

. (Join-Path $PSScriptRoot 'wsl-helper-target.ps1')
cargo build --release --locked -p gitpoulpi-desktop @args
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host ''
Write-Host "Desktop binary ($out, from desktop\):"
if (Test-Path $exe) {
    '  {0,-17} {1,6:N1} MB' -f 'gitpoulpi-desktop', ((Get-Item $exe).Length / 1MB) | Write-Host
}
