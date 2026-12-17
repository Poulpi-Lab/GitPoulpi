@echo off
rem Shortcut for scripts\build-desktop-opti.ps1: the optimized build of the
rem desktop window (dist profile, thin LTO), with its size.
rem Run `build-desktop-opti` from the repo root (PowerShell: `.\build-desktop-opti`).
pwsh -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\build-desktop-opti.ps1" %* || exit /b %ERRORLEVEL%
