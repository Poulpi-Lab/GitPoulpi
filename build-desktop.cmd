@echo off
rem Shortcut for scripts\build-desktop.ps1: the daily build of the desktop
rem window (release profile), with its size. Packaging: build-desktop-opti.
rem Run `build-desktop` from the repo root (PowerShell: `.\build-desktop`).
pwsh -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\build-desktop.ps1" %* || exit /b %ERRORLEVEL%
