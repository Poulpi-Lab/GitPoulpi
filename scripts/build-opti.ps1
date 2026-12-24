<#
.SYNOPSIS
    Optimized build for official releases.

.DESCRIPTION
    Builds gitpoulpi (CLI + TUI + daemon), gitpoulpi-launch, gitpoulpi-updater and the shim (copied as gitpoulpi-tui and gitpoulpi-mcp)
    with the `dist` profile (thin LTO, 16 codegen units, stripped): slow to
    build, smallest and fastest binaries. Outputs land in target\dist\.
    Linux/macOS twin: scripts/build-opti.sh.

.EXAMPLE
    pwsh scripts/build-opti.ps1
    build-opti          (root shortcut, cmd or PowerShell; extra args go to cargo)
#>
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path -Parent $PSScriptRoot)

$bins = 'gitpoulpi', 'gitpoulpi-tui', 'gitpoulpi-mcp', 'gitpoulpi-launch', 'gitpoulpi-updater'

# Windows refuses to delete a running .exe (an open TUI, a session daemon) but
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
Get-ChildItem 'target\dist\*.exe.*.old' -ErrorAction SilentlyContinue |
    Remove-Item -Force -ErrorAction SilentlyContinue
foreach ($bin in $bins) {
    $f = Join-Path 'target\dist' "$bin.exe"
    if (Test-Path $f) {
        $old = "$f.$([DateTime]::Now.Ticks).old"
        Move-Item $f $old
        Copy-Item $old $f
    }
}

. (Join-Path $PSScriptRoot 'wsl-helper-target.ps1')
# sccache cannot cache LTO'd final links and gains little here: build without it.
$env:RUSTC_WRAPPER = ''
# AWS-LC (under rustls) is compiled from source, never an installed copy.
$env:AWS_LC_SYS_USE_SYSTEM = '0'
cargo build --profile dist --locked -p gitpoulpi-cli -p gitpoulpi-updater -p gitpoulpi-shim @args
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

# gitpoulpi-tui and gitpoulpi-mcp are copies of the shim (as in the release archives).
foreach ($n in 'gitpoulpi-tui', 'gitpoulpi-mcp') { Copy-Item -Force 'target\dist\gitpoulpi-shim.exe' "target\dist\$n.exe" }

Write-Host ''
Write-Host 'Optimized binaries (target\dist):'
foreach ($bin in $bins) {
    $f = Join-Path 'target\dist' "$bin.exe"
    if (Test-Path $f) {
        '  {0,-15} {1,6:N1} MB' -f $bin, ((Get-Item $f).Length / 1MB) | Write-Host
    }
}
