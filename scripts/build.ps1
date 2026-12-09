<#
.SYNOPSIS
    Daily incremental build.

.DESCRIPTION
    Builds gitpoulpi (CLI + TUI + daemon), gitpoulpi-launch, gitpoulpi-updater and the shim (copied as gitpoulpi-tui and gitpoulpi-mcp)
    with the `release` profile (incremental, 16 codegen units, no LTO): fast
    rebuilds, optimized binaries. Outputs land in target\release\.
    Packaging stays on build-opti (the `dist` profile).
    Linux/macOS twin: scripts/build.sh.

.EXAMPLE
    pwsh scripts/build.ps1
    build               (root shortcut, cmd or PowerShell; extra args go to cargo)
#>
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path -Parent $PSScriptRoot)

$bins = 'gitpoulpi', 'gitpoulpi-tui', 'gitpoulpi-mcp', 'gitpoulpi-launch', 'gitpoulpi-updater'

# Same as build-opti: Windows refuses to delete a running .exe but lets it be
# renamed, so move the previous binaries aside and an open TUI or a session
# daemon never fails the final copy. The asides are swept on a later run.
Get-ChildItem 'target\release\*.exe.*.old' -ErrorAction SilentlyContinue |
    Remove-Item -Force -ErrorAction SilentlyContinue
foreach ($bin in $bins) {
    $f = Join-Path 'target\release' "$bin.exe"
    if (Test-Path $f) {
        Move-Item $f "$f.$([DateTime]::Now.Ticks).old"
    }
}

. (Join-Path $PSScriptRoot 'wsl-helper-target.ps1')
cargo build --release --locked -p gitpoulpi-cli -p gitpoulpi-updater -p gitpoulpi-shim @args
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

# gitpoulpi-tui and gitpoulpi-mcp are copies of the shim (as in the release archives).
foreach ($n in 'gitpoulpi-tui', 'gitpoulpi-mcp') { Copy-Item -Force 'target\release\gitpoulpi-shim.exe' "target\release\$n.exe" }

Write-Host ''
Write-Host 'Binaries (target\release):'
foreach ($bin in $bins) {
    $f = Join-Path 'target\release' "$bin.exe"
    if (Test-Path $f) {
        '  {0,-15} {1,6:N1} MB' -f $bin, ((Get-Item $f).Length / 1MB) | Write-Host
    }
}
