@echo off
setlocal EnableExtensions

set "ROOT=%~dp0"
set "VERSION=0.5.1"

if "%~1"=="-h" goto :help
if "%~1"=="--help" goto :help
if "%~1"=="help" goto :help
if "%~1"=="-v" goto :version
if "%~1"=="--version" goto :version
if "%~1"=="version" goto :version

if "%~1"=="new" goto :cli
if "%~1"=="check" goto :cli
if "%~1"=="run" goto :cli
if "%~1"=="build" goto :cli

set "IDE_BIN=%ROOT%wb-ide.exe"
if not exist "%IDE_BIN%" set "IDE_BIN=%ROOT%target\release\wb-ide.exe"
if not exist "%IDE_BIN%" (
    if exist "%ROOT%Cargo.toml" (
        echo Building Wolf Basic release binaries... 1>&2
        cargo build --release --manifest-path "%ROOT%Cargo.toml" -p wb-ide -p wb-cli -p wb-stub
        if errorlevel 1 exit /b %errorlevel%
        set "IDE_BIN=%ROOT%target\release\wb-ide.exe"
    ) else (
        echo Error: Could not find wb-ide.exe in "%ROOT%". 1>&2
        exit /b 1
    )
)
"%IDE_BIN%" %*
exit /b %errorlevel%

:cli
set "CLI_BIN=%ROOT%wb.exe"
if not exist "%CLI_BIN%" set "CLI_BIN=%ROOT%target\release\wb.exe"
if not exist "%CLI_BIN%" (
    if exist "%ROOT%Cargo.toml" (
        echo Building Wolf Basic release binaries... 1>&2
        cargo build --release --manifest-path "%ROOT%Cargo.toml" -p wb-ide -p wb-cli -p wb-stub
        if errorlevel 1 exit /b %errorlevel%
        set "CLI_BIN=%ROOT%target\release\wb.exe"
    ) else (
        echo Error: Could not find wb.exe in "%ROOT%". 1>&2
        exit /b 1
    )
)
"%CLI_BIN%" %*
exit /b %errorlevel%

:help
echo Wolf Basic Studio ^& CLI %VERSION%
echo Copyright (c) 2026 IntelligentWolf Ltd, Oak House, Reeds Crescent, Watford WD24 4QP
echo.
echo Usage:
echo   wolfbasic.cmd [project.vbp]            Launch Wolf Basic Studio IDE
echo   wolfbasic.cmd new ^<Name^> [--console^|--gui] [-o ^<dir^>]
echo                                          Scaffold a new Console or Windowed project
echo   wolfbasic.cmd check ^<file.vbp^|.bas^>    Validate syntax and compile project/module
echo   wolfbasic.cmd run ^<file.vbp^|.bas^> [--headless] [-- ^<args...^>]
echo                                          Run project or module natively, in console, or headlessly
echo   wolfbasic.cmd build ^<file.vbp^|.bas^> [-o ^<output.exe^>]
echo                                          Pack standalone Windows executable
echo   wolfbasic.cmd --version                Display version and copyright notice
echo   wolfbasic.cmd --help                   Display this help message
exit /b 0

:version
echo Wolf Basic %VERSION%
echo Copyright (c) 2026 IntelligentWolf Ltd
echo Oak House, Reeds Crescent, Watford WD24 4QP
echo License: GPL-3.0-or-later (IDE/CLI) ^| MIT OR Apache-2.0 (Runtime/Stub)
exit /b 0
