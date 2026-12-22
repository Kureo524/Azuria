@echo off
rem Trouve les outils de cette machine, sans chemin ecrit en dur. A appeler avec CALL.
rem QT_ROOT vient de l'environnement, sinon de local.env (copie de local.env.example, ignoree par Git).
rem QT_DIR : ancien nom de la variable, encore accepte.
if "%QT_ROOT%"=="" if not "%QT_DIR%"=="" set "QT_ROOT=%QT_DIR%"
if "%QT_ROOT%"=="" if exist "%~dp0..\local.env" for /f "usebackq eol=# tokens=1,* delims==" %%a in ("%~dp0..\local.env") do if /i "%%a"=="QT_ROOT" set "QT_ROOT=%%b"
if "%QT_ROOT%"=="" (echo QT_ROOT absent : copier local.env.example en local.env et y mettre le dossier de Qt & exit /b 1)
if not exist "%QT_ROOT%\bin\qmake.exe" (echo Qt introuvable dans QT_ROOT & exit /b 1)
set "VSROOT="
for /f "usebackq delims=" %%i in (`"%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -version [17.0^,18.0^) -property installationPath`) do set "VSROOT=%%i"
if not defined VSROOT (echo Visual Studio 2022 Build Tools introuvable & exit /b 1)
exit /b 0
