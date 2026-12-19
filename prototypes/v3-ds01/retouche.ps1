# Retouche artistique chronometree (M0, point 4). Demande jouee : « plus doux et plus aere ».
#   1. sept jetons changent, la scene ouverte se met a jour en direct : on mesure le delai jusqu'a l'ecran ;
#   2. un composant change (Separator) : on mesure la recompilation ;
#   3. tous les etats sont rendus a 4 echelles et controles.
# A rejouer sur le commit 4521bc3 : les valeurs de depart ont change depuis (retouche 2, d'apres la revue artistique).
# Le temps de reflexion et de saisie n'est pas mesure : seul le temps impose par l'outillage l'est.
#   powershell -File retouche.ps1            (laisse les fichiers modifies ; « git checkout » pour revenir)
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot; $tokens = Join-Path $here 'DESIGN_TOKENS.json'; $separator = Join-Path $here 'qml\Separator.qml'
$env:PATH = "C:\Qt\6.10.3\msvc2022_64\bin;$env:PATH"
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
public static class Px {
  [DllImport("user32")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32")] static extern IntPtr GetDC(IntPtr h);
  [DllImport("gdi32")] static extern uint GetPixel(IntPtr dc, int x, int y);
  static IntPtr dc = GetDC(IntPtr.Zero);
  public static uint At(int x, int y) { return GetPixel(dc, x, y); }
}
'@
[void][Px]::SetProcessDpiAwarenessContext([IntPtr]-4)
function Replace-In($path, $pairs) {
    $s = [IO.File]::ReadAllText($path)
    foreach ($k in $pairs.Keys) { if (-not $s.Contains($k)) { throw "introuvable : $k" }; $s = $s.Replace($k, $pairs[$k]) }
    [IO.File]::WriteAllText($path, $s)
}
$result = [ordered]@{ demande = 'plus doux et plus aere' }

# 1. Jetons, en direct. La scene lit ce fichier-ci (compilation de developpement).
$app = Start-Process (Join-Path $here 'out\ds01.exe') -PassThru
try {
    Start-Sleep -Milliseconds 3000
    # Juste a l'exterieur de l'ancien conge gauche, sur la bande du fond : le nouveau conge, plus grand, le recouvre.
    Add-Type -AssemblyName System.Windows.Forms
    $scale = 1.25; $w = [Windows.Forms.Screen]::PrimaryScreen.Bounds.Width; $h = [Windows.Forms.Screen]::PrimaryScreen.Bounds.Height
    $x = [int]($w / 2 - 280 * $scale - 16 * $scale); $y = [int]($h - 6 * $scale - 9 * $scale)
    $points = @(); foreach ($dx in -6, -3, 0, 3, 6, 9) { foreach ($dy in -6, -3, 0, 3) { $points += , @(($x + $dx), ($y + $dy)) } }
    $before = $points | ForEach-Object { [Px]::At($_[0], $_[1]) }
    $t = [Diagnostics.Stopwatch]::StartNew()
    Replace-In $tokens ([ordered]@{ '"panel": 12, "window": 16, "fillet": 28' = '"panel": 16, "window": 18, "fillet": 36'; '"searchHeight": 56' = '"searchHeight": 60'
        '"satelliteGap": 20' = '"satelliteGap": 24'; '"opacity": 0.32, "blur": 28' = '"opacity": 0.26, "blur": 34' })
    $seen = $false
    while (-not $seen -and $t.ElapsedMilliseconds -lt 5000) {
        for ($i = 0; $i -lt $points.Count; $i++) { if ([Px]::At($points[$i][0], $points[$i][1]) -ne $before[$i]) { $seen = $true; break } }
    }
    $result.jetons_modifies = 7; $result.fichiers_jetons = 1
    $result.jetons_visibles_ms = if ($seen) { [int]$t.ElapsedMilliseconds } else { $null }
} finally { Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue; $app.WaitForExit() }

# 2. Composant : tous les filets de toute l'interface changent d'un coup.
Replace-In $separator @{ 'Qt.alpha(Theme.stroke.hairline, 0.7)' = 'Qt.alpha(Theme.stroke.hairline, 0.5)' }
$t = [Diagnostics.Stopwatch]::StartNew()
& cmd /c "`"$here\build.cmd`" >nul 2>nul"
if ($LASTEXITCODE) { throw 'compilation' }
$result.composant_recompile_s = [Math]::Round($t.Elapsed.TotalSeconds, 1)

# 3. Tous les etats, toutes les echelles, tous les controles.
$t.Restart()
$lines = @(& powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $here 'render.ps1') -Out captures\apres)
$result.rendu_et_controles_s = [Math]::Round($t.Elapsed.TotalSeconds, 1)
$result.controles = $lines[-1]
$result.regressions = @($lines | Where-Object { $_ -like 'KO*' })
[IO.File]::WriteAllText((Join-Path $here 'captures\retouche.json'), ($result | ConvertTo-Json))
$result | ConvertTo-Json
