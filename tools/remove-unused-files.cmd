@echo off
rem Double-click: lists the files AbleCraft's build no longer uses, then asks before deleting them.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0remove-unused-files.ps1" -Apply
pause
