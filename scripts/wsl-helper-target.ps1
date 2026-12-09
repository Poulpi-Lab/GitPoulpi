# Dot-sourced by the Windows build scripts. A Windows build embeds the WSL
# helper (crates/gitpoulpi-cli-backend/build.rs), a static Linux program that
# needs the x86_64-unknown-linux-musl target of the toolchain. Install it once
# when rustup is there, so the build has git in WSL and prints no warning.
$wslTarget = 'x86_64-unknown-linux-musl'
if ($env:GITPOULPI_WSL_HELPER_BUILD -ne '0' -and (Get-Command rustup -ErrorAction SilentlyContinue)) {
    if (-not ((rustup target list --installed) -contains $wslTarget)) {
        Write-Host "Installing the Rust target $wslTarget (needed for git in WSL)..."
        rustup target add $wslTarget
        if ($LASTEXITCODE -ne 0) {
            Write-Warning "rustup could not add ${wslTarget}: this build will not offer git in WSL."
        }
    }
}
