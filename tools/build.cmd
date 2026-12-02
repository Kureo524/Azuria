@echo off
rem Compile Azuria (Release), lance les tests, puis déploie l'exe et les DLL Qt dans out\deploy.
rem Prérequis : Visual Studio 2022 Build Tools (C++), Qt 6.10 msvc2022_64 (QT_DIR, par défaut C:\Qt\6.10.3\msvc2022_64).
rem Usage : tools\build.cmd [--sans-tests]
setlocal
if "%QT_DIR%"=="" set "QT_DIR=C:\Qt\6.10.3\msvc2022_64"
call "%ProgramFiles(x86)%\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" >nul || exit /b 1
cd /d "%~dp0.."
cmake -S . -B out\build -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_PREFIX_PATH="%QT_DIR%" || exit /b 1
cmake --build out\build || exit /b 1
if not "%~1"=="--sans-tests" (
    set "PATH=%QT_DIR%\bin;%PATH%"
    ctest --test-dir out\build --output-on-failure || exit /b 1
)
cmake --install out\build --prefix out\deploy || exit /b 1
"%QT_DIR%\bin\windeployqt.exe" --release --no-translations --no-system-d3d-compiler --no-opengl-sw --qmldir src\shell\qml out\deploy\azuria.exe >nul || exit /b 1
echo OK : out\deploy\azuria.exe
