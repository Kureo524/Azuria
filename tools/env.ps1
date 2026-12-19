# Rend le dossier de Qt : variable QT_ROOT, sinon local.env (copie de local.env.example, ignoree par Git).
#   $env:QT_ROOT = & "$PSScriptRoot\..\..\tools\env.ps1"
$root = $env:QT_ROOT; $file = Join-Path $PSScriptRoot '..\local.env'
if (-not $root -and (Test-Path $file)) {
    foreach ($line in [IO.File]::ReadAllLines($file)) { if ($line -match '^QT_ROOT=(.+)$') { $root = $Matches[1].Trim() } }
}
if (-not $root) { throw 'QT_ROOT absent : copier local.env.example en local.env et y mettre le dossier de Qt' }
if (-not (Test-Path -LiteralPath (Join-Path $root 'bin\qmake.exe'))) { throw 'Qt introuvable dans QT_ROOT' }
$root
