@echo off
rem Compile le spike hybride avec des versions fixees : MSVC 14.44, SDK Windows 10.0.26100, Qt 6.10.3, Rust et crates par
rem rust-toolchain.toml et Cargo.lock. Une version absente est une erreur, jamais un repli silencieux.
rem   build.cmd [--release] [--features selftest] ...
setlocal
if "%QT_ROOT%"=="" set QT_ROOT=C:\Qt\6.10.3\msvc2022_64
set VSWHERE="%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
for /f "usebackq delims=" %%i in (`%VSWHERE% -latest -products * -version [17.0^,18.0^) -property installationPath`) do set VSROOT=%%i
if not defined VSROOT (echo Visual Studio 2022 introuvable & exit /b 1)
call "%VSROOT%\Common7\Tools\VsDevCmd.bat" -arch=x64 -host_arch=x64 -vcvars_ver=14.44 -winsdk=10.0.26100.0 >nul || (echo MSVC 14.44 ou SDK 10.0.26100 absent & exit /b 1)
set QMAKE=%QT_ROOT%\bin\qmake.exe
for /f %%v in ('%QMAKE% -query QT_VERSION') do if not "%%v"=="6.10.3" (echo Qt 6.10.3 attendu, %%v trouve & exit /b 1)
set PATH=%QT_ROOT%\bin;%PATH%
rem Depuis ce dossier : .cargo\config.toml (drapeau /utf-8) n'est lu que la.
cd /d "%~dp0"
cargo build --locked -p s1c-app %* || exit /b 1
echo MSVC %VCToolsVersion%, SDK %WindowsSDKVersion%, Qt 6.10.3 > "%~dp0target\versions.txt"
rustc --version >> "%~dp0target\versions.txt"
