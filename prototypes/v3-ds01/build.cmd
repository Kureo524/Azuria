@echo off
rem Compile la scene DS-01 (Release). Prerequis : VS 2022 Build Tools (C++), Qt 6.10.3 msvc2022_64 dans C:\Qt.
call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\Common7\Tools\VsDevCmd.bat" -arch=x64 -host_arch=x64 >nul || exit /b 1
cmake -S "%~dp0." -B "%~dp0out" -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_PREFIX_PATH=C:/Qt/6.10.3/msvc2022_64 || exit /b 1
cmake --build "%~dp0out" || exit /b 1
