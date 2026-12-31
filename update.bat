@echo off
rem Builds FrostTask on this PC and replaces the installed copy.
cd /d "%~dp0"
cargo build --release || (pause & exit /b 1)
taskkill /f /im frosttask.exe >nul 2>&1
timeout /t 1 /nobreak >nul
set "DEST=%LOCALAPPDATA%\Programs\FrostTask"
if not exist "%DEST%" mkdir "%DEST%"
copy /y target\release\frosttask.exe "%DEST%" >nul || (pause & exit /b 1)
start "" "%DEST%\frosttask.exe"
