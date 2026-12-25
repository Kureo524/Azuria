# Construit Azuria en Release et assemble un dossier autonome : exécutable, Qt (windeployqt), runtime MSVC, licences.
# Le dossier tourne sur un Windows sans Rust, sans Qt et sans Visual Studio.
#   powershell -ExecutionPolicy Bypass -File package.ps1 [-QtRoot C:\Qt\6.10.3\msvc2022_64]     ->  dist\azuria
param([string]$QtRoot = $env:QT_ROOT)
$ErrorActionPreference = 'Stop'
if (-not $QtRoot) { $QtRoot = & "$PSScriptRoot\..\tools\env.ps1" }
$env:QT_ROOT = $QtRoot
$here = $PSScriptRoot
$dist = Join-Path $here 'dist\azuria'

& cmd /c "`"$here\build.cmd`" --release"
if ($LASTEXITCODE) { throw 'échec de la compilation' }
$exe = 'azuria.exe', 'azuria-recovery.exe' | ForEach-Object { Join-Path $here "target\release\$_" }

if (Test-Path $dist) { Remove-Item -Recurse -Force $dist }
New-Item -ItemType Directory -Force $dist | Out-Null
Copy-Item $exe $dist
# Sans les plugins de débogage QML (qmltooling) : inutiles dans un paquet Release.
& "$QtRoot\bin\windeployqt.exe" --release --no-translations --no-system-d3d-compiler --no-opengl-sw --no-compiler-runtime `
    --skip-plugin-types qmltooling `
    --qmldir (Join-Path $here 'ui\qml') (Join-Path $dist 'azuria.exe') | Out-Null
if ($LASTEXITCODE) { throw 'échec de windeployqt' }
# windeployqt copie l'ICU du système ; Windows 11 la fournit déjà, on ne la redistribue pas.
Remove-Item (Join-Path $dist 'icuuc.dll') -ErrorAction SilentlyContinue
# Runtime MSVC à côté de l'exécutable : rien à installer sur la machine cible.
$vs = & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -version '[17.0,18.0)' -property installationPath
$crt = Get-ChildItem "$vs\VC\Redist\MSVC\14.44.*\x64\Microsoft.VC143.CRT" | Select-Object -Last 1
if (-not $crt) { throw 'runtime MSVC 14.44 introuvable' }
'msvcp140.dll', 'msvcp140_1.dll', 'msvcp140_2.dll', 'vcruntime140.dll', 'vcruntime140_1.dll' |
    ForEach-Object { Copy-Item (Join-Path $crt.FullName $_) $dist }
Copy-Item (Join-Path $here 'target\versions.txt') $dist
Copy-Item (Join-Path $here 'ui\fonts\Inter-LICENSE.txt') $dist     # police intégrée à l'exécutable (OFL)

# Inventaire des licences, à partir de Cargo.lock et du dossier livré. Une licence ou un module inconnu arrête tout.
# Le script écrit lui-même LICENCES.md en UTF-8 : rien ne passe par la page de code de la console.
Push-Location $here
try {
    & python (Join-Path $here 'licences.py') $dist --crt $crt.FullName --out (Join-Path $dist 'LICENCES.md')
    if ($LASTEXITCODE) { throw 'inventaire des licences en échec' }
} finally { Pop-Location }

$files = Get-ChildItem -Recurse -File $dist
'{0} : {1:N1} Mio, {2} fichiers' -f $dist, (($files | Measure-Object Length -Sum).Sum / 1MB), $files.Count
