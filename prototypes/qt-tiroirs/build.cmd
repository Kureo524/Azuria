@echo off
rem Compile le banc d'essai en Release et le déploie dans out\deploy (exe + DLL Qt).
rem Prérequis : Visual Studio 2022 Build Tools (C++), Qt 6.8+ msvc2022_64. QT_DIR par défaut : C:\Qt\6.10.3\msvc2022_64.
setlocal
if "%QT_DIR%"=="" set "QT_DIR=C:\Qt\6.10.3\msvc2022_64"
call "%ProgramFiles(x86)%\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" >nul || exit /b 1
cd /d "%~dp0"
cmake -S . -B out\build -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_PREFIX_PATH="%QT_DIR%" || exit /b 1
cmake --build out\build || exit /b 1
cmake --install out\build --prefix out\deploy || exit /b 1
"%QT_DIR%\bin\windeployqt.exe" --release --no-translations --qmldir qml out\deploy\qt-tiroirs.exe >nul || exit /b 1
echo OK : out\deploy\qt-tiroirs.exe
