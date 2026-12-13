@echo off
rem Builds and runs DeskPilot in portable mode.
rem The .NET SDK is portable (lives in .dotnet), so DOTNET_ROOT must be set here.

setlocal
set "ROOT=%~dp0.."
set "DOTNET_ROOT=%ROOT%\.dotnet"
set "DOTNET_CLI_TELEMETRY_OPTOUT=1"
set "DOTNET_NOLOGO=1"

if not exist "%DOTNET_ROOT%\dotnet.exe" (
  echo [ERROR] .NET SDK not found at "%DOTNET_ROOT%".
  exit /b 1
)

if "%1"=="build" (
  "%DOTNET_ROOT%\dotnet.exe" build "%ROOT%\DeskPilot.sln" -c Release
  exit /b %ERRORLEVEL%
)

if "%1"=="test" (
  "%DOTNET_ROOT%\dotnet.exe" test "%ROOT%\DeskPilot.sln" -c Release
  exit /b %ERRORLEVEL%
)

"%DOTNET_ROOT%\dotnet.exe" run --project "%ROOT%\src\DeskPilot.App" -c Release -- --portable
exit /b %ERRORLEVEL%
