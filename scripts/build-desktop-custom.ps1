<#
.SYNOPSIS
  Interactive custom build of the desktop window: the languages, themes, logo colors and
  features it can leave out (AI, the History workbench and its Lua scripts), for a smaller
  binary. It is scripts\build-custom.ps1 in its desktop mode, over
  `cargo run -p xtask -- build-custom --desktop`. Output: desktop\target\custom\.
  Bash twin: scripts/build-desktop-custom.sh. Details: docs/user/custom-builds.md.

.EXAMPLE
  .\build-desktop-custom                          # pick in Out-GridView, else prompts
  .\build-desktop-custom -Langs fr,de -Themes nord -NoAi
  .\build-desktop-custom -Last -DryRun

  Any parameter = non-interactive (the parameters of build-custom.ps1).
#>
# A child pwsh, not `& script @args`: the arguments reach this script as plain strings, and splatted
# into a script call `-Langs` would bind as a positional value instead of the parameter's name.
pwsh -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot 'build-custom.ps1') -Desktop @args
exit $LASTEXITCODE
