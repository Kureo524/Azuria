@echo off
rem Compile Azuria avec des versions imposees : MSVC 14.44, SDK Windows 10.0.26100, Qt 6.10.3 ; Rust et crates par
rem rust-toolchain.toml et Cargo.lock. Une version absente est une erreur, jamais un repli silencieux.
rem   build.cmd [arguments de cargo build, par exemple --release]
setlocal
call "%~dp0..\tools\env.cmd" || exit /b 1
call "%VSROOT%\Common7\Tools\VsDevCmd.bat" -arch=x64 -host_arch=x64 -vcvars_ver=14.44 -winsdk=10.0.26100.0 >nul || (echo MSVC 14.44 ou SDK 10.0.26100 absent & exit /b 1)
set "QMAKE=%QT_ROOT%\bin\qmake.exe"
set "QTV="
for /f %%v in ('"%QMAKE%" -query QT_VERSION') do set "QTV=%%v"
if not "%QTV%"=="6.10.3" (echo Qt 6.10.3 attendu, "%QTV%" trouve & exit /b 1)
set "PATH=%QT_ROOT%\bin;%PATH%"
rem Depuis ce dossier : .cargo\config.toml (drapeau /utf-8) et rust-toolchain.toml ne sont lus que la.
cd /d "%~dp0"
cargo build --locked -p azuria-app -p azuria-recovery %* || exit /b 1
if not exist "%~dp0target" mkdir "%~dp0target"
rem WindowsSDKVersion finit par une barre oblique inverse : on la retire.
> "%~dp0target\versions.txt" echo MSVC %VCToolsVersion%, SDK %WindowsSDKVersion:~0,-1%, Qt %QTV%
rustc --version >> "%~dp0target\versions.txt"
