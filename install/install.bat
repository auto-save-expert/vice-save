@echo off
rem ViceSave installer. READ THIS FILE AND install.ps1 BEFORE YOU RUN IT.
rem This file only starts install.ps1 (next to it). install.ps1 does the work: open it in Notepad to see
rem exactly what it does. No admin rights, no internet, and it asks before changing anything.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0install.ps1" %*
echo.
pause
