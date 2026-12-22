@echo off
rem Compile la scene Qt (Release). Prerequis : VS 2022 Build Tools (C++), Qt 6.10.3 msvc2022_64 (QT_ROOT, voir local.env.example).
setlocal
call "%~dp0..\..\..\tools\env.cmd" || exit /b 1
call "%VSROOT%\Common7\Tools\VsDevCmd.bat" -arch=x64 -host_arch=x64 >nul || exit /b 1
cmake -S "%~dp0." -B "%~dp0out" -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_PREFIX_PATH="%QT_ROOT%" || exit /b 1
cmake --build "%~dp0out" || exit /b 1
