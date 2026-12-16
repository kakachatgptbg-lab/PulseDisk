@echo off
setlocal enabledelayedexpansion

echo ========================================================
echo    PulseDisk - Enterprise Windows Build & Packaging
echo ========================================================
echo.

where cargo >nul 2>nul
if %errorlevel% neq 0 (
    if exist "%USERPROFILE%\.cargo\bin\cargo.exe" (
        set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
    ) else (
        echo [ERROR] Cargo / Rust toolchain was not found in your PATH.
        echo Please ensure Rust is installed from https://rustup.rs
        echo and Microsoft C++ Build Tools are present.
        echo.
        pause
        exit /b 1
    )
)

echo [*] Compiling PulseDisk (Release, LTO, Windows Subsystem)...
cargo build --release

if %errorlevel% neq 0 (
    echo [ERROR] Build failed! Check compiler output above.
    pause
    exit /b %errorlevel%
)

echo.
echo [*] Packaging standalone release for non-technical users...
if not exist "dist\PulseDisk-Windows-x64" mkdir "dist\PulseDisk-Windows-x64"

copy /y "target\release\pulsedisk.exe" "dist\PulseDisk-Windows-x64\PulseDisk.exe" >nul
copy /y "rules.json" "dist\PulseDisk-Windows-x64\rules.json" >nul
copy /y "README.md" "dist\PulseDisk-Windows-x64\README.txt" >nul

echo.
echo ========================================================
echo [SUCCESS] PulseDisk has been built successfully!
echo Standalone folder: dist\PulseDisk-Windows-x64\
echo Executable:        dist\PulseDisk-Windows-x64\PulseDisk.exe
echo.
echo You can zip the "PulseDisk-Windows-x64" folder and share
echo it with any Windows user. No installation or runtime required!
echo ========================================================
echo.
pause
