@echo off
rem DeskPilot — build, run and package.
rem The .NET SDK is portable (lives in .dotnet), so DOTNET_ROOT must be set here.
rem Usage:
rem   run.cmd            run the app in portable mode
rem   run.cmd build      build the solution
rem   run.cmd test       run the tests
rem   run.cmd publish    publish the single-file self-contained build
rem   run.cmd package    publish + portable folder + zip archive
rem   run.cmd setup      publish and build the Inno Setup installer (needs ISCC)

setlocal
cd /d "%~dp0..\.."
set "ROOT=%CD%"
set "DOTNET_ROOT=%ROOT%\.dotnet"
set "DOTNET_CLI_HOME=%ROOT%\.tools\clihome"
set "DOTNET_CLI_TELEMETRY_OPTOUT=1"
set "DOTNET_NOLOGO=1"

if not exist "%DOTNET_ROOT%\dotnet.exe" (
  echo [ERROR] .NET SDK not found at "%DOTNET_ROOT%".
  exit /b 1
)

set "PUB=%ROOT%\src\DeskPilot.App\bin\Release\net8.0-windows\win-x64\publish"
set "PKG=%ROOT%\artifacts\portable\DeskPilot"
set "ZIP=%ROOT%\artifacts\DeskPilot-1.2.0-win-x64-portable.zip"

if "%1"=="build" (
  "%DOTNET_ROOT%\dotnet.exe" build "%ROOT%\DeskPilot.sln" -c Release
  exit /b %ERRORLEVEL%
)

if "%1"=="test" (
  "%DOTNET_ROOT%\dotnet.exe" test "%ROOT%\DeskPilot.sln" -c Release
  exit /b %ERRORLEVEL%
)

if "%1"=="publish" (
  call :publish
  exit /b %ERRORLEVEL%
)

if "%1"=="package" (
  call :publish || exit /b 1
  call :package
  exit /b %ERRORLEVEL%
)

if "%1"=="setup" (
  call :publish || exit /b 1
  call :setup
  exit /b %ERRORLEVEL%
)

"%DOTNET_ROOT%\dotnet.exe" run --project "%ROOT%\src\DeskPilot.App" -c Release -- --portable
exit /b %ERRORLEVEL%

:setup
echo === inno setup installer ===
set "ISCC="
set "PF86=%ProgramFiles(x86)%"
if exist "%PF86%\Inno Setup 6\ISCC.exe" set "ISCC=%PF86%\Inno Setup 6\ISCC.exe"
if exist "%ProgramFiles%\Inno Setup 6\ISCC.exe" set "ISCC=%ProgramFiles%\Inno Setup 6\ISCC.exe"
if defined ISCC goto run_iscc
echo [ERROR] ISCC.exe (Inno Setup 6) not found.
echo Install Inno Setup 6, then run:
echo   "%PF86%\Inno Setup 6\ISCC.exe" "%ROOT%\tools\scripts\DeskPilot.iss"
exit /b 1
:run_iscc
"%ISCC%" "%ROOT%\tools\scripts\DeskPilot.iss"
exit /b %ERRORLEVEL%

:publish
echo === publish ===
"%DOTNET_ROOT%\dotnet.exe" publish "%ROOT%\src\DeskPilot.App\DeskPilot.App.csproj" -c Release -r win-x64 --self-contained true /p:PublishSingleFile=true /p:EnableCompressionInSingleFile=true /p:IncludeNativeLibrariesForSelfExtract=true /p:DebugType=none
exit /b %ERRORLEVEL%

:package
echo === portable package ===
if exist "%PKG%" rmdir /s /q "%PKG%"
mkdir "%PKG%"
xcopy /y /q "%PUB%\*" "%PKG%\" >nul
type nul > "%PKG%\portable.flag"
if exist "%ZIP%" del /q "%ZIP%"
powershell -NoProfile -Command "Compress-Archive -Path '%PKG%' -DestinationPath '%ZIP%'"
echo Portable package: %ZIP%
exit /b %ERRORLEVEL%
