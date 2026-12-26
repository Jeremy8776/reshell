@echo off
rem Gives the Windows taskbar back. Uses only parts of Windows, so it works without reshell.exe.
rem Switches off "Automatically hide the taskbar", the same as in Windows Settings.
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy RemoteSigned -File "%~dp0tools\restore-taskbar.ps1"
if errorlevel 1 (
  echo.
  echo That did not work. Open Windows Settings, Personalisation, Taskbar, Taskbar behaviours,
  echo and untick "Automatically hide the taskbar".
  start "" ms-settings:taskbar
)
if not "%~1"=="/quiet" pause
