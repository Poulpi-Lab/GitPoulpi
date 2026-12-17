@echo off
rem Shortcut for scripts\build-desktop-custom.ps1: the interactive custom build
rem of the desktop window (pick languages, themes, logo colors and features).
rem Run `build-desktop-custom` from the repo root (PowerShell: `.\build-desktop-custom`).
pwsh -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\build-desktop-custom.ps1" %* || exit /b %ERRORLEVEL%
