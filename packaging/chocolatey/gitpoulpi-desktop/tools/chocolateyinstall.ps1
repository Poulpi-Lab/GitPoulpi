# TEMPLATE, NOT PUBLISHED. see packaging/chocolatey/tools/chocolateyinstall.ps1 (the terminal product's).
# @SHA256_WINDOWS_DESKTOP_SETUP@ is the first field of gitpoulpi-desktop-<version>-x86_64-pc-windows-msvc-setup.exe.sha256.
#
# Chocolatey runs elevated, so this installs for all users into Program Files (/ALLUSERS), with the Start
# menu shortcut. /CHANNEL=choco makes the installer write channel=choco into the marker, so GitPoulpi Desktop
# runs `choco upgrade gitpoulpi-desktop` for updates.
#
# Package parameters, for an internalised package on a private feed:
#   choco install gitpoulpi-desktop --params "/Channel:choco-internal /Feed:https://nexus.example/repository/choco/"
#
$ErrorActionPreference = 'Stop'

$pp = Get-PackageParameters
$channel = 'choco'
if ($pp.ContainsKey('Channel') -and $pp['Channel'] -match '^[a-z-]+$') { $channel = $pp['Channel'] }
$silentArgs = '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP- /ALLUSERS /TASKS="startmenu" /CHANNEL=' + $channel
if ($pp.ContainsKey('Feed') -and $pp['Feed']) { $silentArgs += ' /FEED="' + $pp['Feed'] + '"' }

$packageArgs = @{
    packageName    = $env:ChocolateyPackageName
    fileType       = 'exe'
    url64bit       = 'https://github.com/Poulpi-Lab/GitPoulpi/releases/download/releases/v@VERSION@/gitpoulpi-desktop-@VERSION@-x86_64-pc-windows-msvc-setup.exe'
    checksum64     = '@SHA256_WINDOWS_DESKTOP_SETUP@'
    checksumType64 = 'sha256'
    silentArgs     = $silentArgs
    validExitCodes = @(0)
    softwareName   = 'GitPoulpi Desktop'
}

Install-ChocolateyPackage @packageArgs
