@echo off
setlocal
if exist "%~dp0repodeck-tray.exe" (
    start "" "%~dp0repodeck-tray.exe"
    exit /b 0
)
set "EXE=%~dp0target\release\repodeck-tray.exe"
if not exist "%EXE%" (
    echo Building RepoDeck...
    pushd "%~dp0"
    cargo build --release
    if errorlevel 1 (
        echo Failed to build RepoDeck.
        pause
        exit /b 1
    )
    popd
)
start "" "%EXE%"
