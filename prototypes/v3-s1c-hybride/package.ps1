# Construit et assemble un dossier autonome : exe, Qt (windeployqt), runtime MSVC, ressources.
#   powershell -File package.ps1                     hybride livré          -> dist\hybrid
#   powershell -File package.ps1 -SelfTest           hybride avec autotest  -> dist\hybrid-selftest
#   powershell -File package.ps1 -Cpp                scène C++ de S1-b      -> dist\cpp   (même périmètre, pour M6)
param([switch]$SelfTest, [switch]$Cpp, [string]$QtRoot = $env:QT_ROOT)
$ErrorActionPreference = 'Stop'
if (-not $QtRoot) { $QtRoot = & "$PSScriptRoot\..\..\tools\env.ps1" }
$env:QT_ROOT = $QtRoot
$here = $PSScriptRoot
$scene = Join-Path $here '..\v3-s1b-scene'
$name = if ($Cpp) { 'cpp' } elseif ($SelfTest) { 'hybrid-selftest' } else { 'hybrid' }
$dist = Join-Path $here "dist\$name"

if ($Cpp) {
    & cmd /c "`"$scene\qt\build.cmd`""
    $exe = Join-Path $scene 'qt\out\s1b-qt.exe'
} elseif ($SelfTest) {
    & cmd /c "`"$here\build.cmd`" --release --features selftest --target-dir `"$here\target\selftest`""
    $exe = Join-Path $here 'target\selftest\release\s1c-hybrid.exe'
} else {
    & cmd /c "`"$here\build.cmd`" --release"
    $exe = Join-Path $here 'target\release\s1c-hybrid.exe'
}
if ($LASTEXITCODE) { throw 'echec de la compilation' }

if (Test-Path $dist) { Remove-Item -Recurse -Force $dist }
New-Item -ItemType Directory -Force $dist | Out-Null
Copy-Item $exe $dist
& "$QtRoot\bin\windeployqt.exe" --release --no-translations --no-system-d3d-compiler --no-opengl-sw --no-compiler-runtime `
    --qmldir "$scene\qt\qml" (Join-Path $dist (Split-Path $exe -Leaf)) | Out-Null
if ($LASTEXITCODE) { throw 'echec de windeployqt' }
# windeployqt copie l'ICU du systeme ; Windows 11 la fournit deja, on ne la redistribue pas.
Remove-Item (Join-Path $dist 'icuuc.dll') -ErrorAction SilentlyContinue
# Runtime MSVC a cote de l'exe : rien a installer sur la machine cible.
$vs = & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -version '[17.0,18.0)' -property installationPath
$crt = Get-ChildItem "$vs\VC\Redist\MSVC\14.44.*\x64\Microsoft.VC143.CRT" | Select-Object -Last 1
if (-not $crt) { throw 'runtime MSVC 14.44 introuvable' }
'msvcp140.dll', 'msvcp140_1.dll', 'msvcp140_2.dll', 'vcruntime140.dll', 'vcruntime140_1.dll' |
    ForEach-Object { Copy-Item (Join-Path $crt.FullName $_) $dist }
Copy-Item -Recurse (Join-Path $scene 'shared') $dist
Get-ChildItem (Join-Path $dist 'shared') -Include *.ps1, *.py, *.sh -Recurse | Remove-Item
if (-not $Cpp) { Copy-Item (Join-Path $here 'target\versions.txt') $dist; Copy-Item (Join-Path $here 'LICENCES.md') $dist }
$size = (Get-ChildItem -Recurse -File $dist | Measure-Object Length -Sum).Sum
'{0} : {1:N1} Mio, {2} fichiers' -f $dist, ($size / 1MB), (Get-ChildItem -Recurse -File $dist).Count
if (-not $SelfTest) { @{ mib = [Math]::Round($size / 1MB, 2); fichiers = (Get-ChildItem -Recurse -File $dist).Count } | ConvertTo-Json | Set-Content -Encoding utf8 (Join-Path $here "resultats\taille-$name.json") }
