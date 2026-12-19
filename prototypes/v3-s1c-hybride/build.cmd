@echo off
rem Compile le spike hybride. Prerequis : VS 2022 Build Tools (C++), Rust (rust-toolchain.toml), Qt 6.10.3 msvc2022_64.
rem   build.cmd [--release] [--features selftest] ...
if "%QT_ROOT%"=="" set QT_ROOT=C:\Qt\6.10.3\msvc2022_64
set QMAKE=%QT_ROOT%\bin\qmake.exe
set PATH=%QT_ROOT%\bin;%PATH%
cargo build --locked --manifest-path "%~dp0Cargo.toml" -p s1c-app %* || exit /b 1
