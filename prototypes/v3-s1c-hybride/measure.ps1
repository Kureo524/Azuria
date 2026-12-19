# M7 (recompilation) et M8 (demarrage a chaud), hybride contre C++. Rien d'autre ne doit tourner pendant ce temps.
#   powershell -File measure.ps1 -Out resultats\m7-m8.json
param([string]$Out = 'resultats\m7-m8.json', [int]$Builds = 5, [int]$Starts = 10)
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot; $scene = (Resolve-Path "$here\..\v3-s1b-scene").Path
$env:QT_ROOT = & "$here\..\..\tools\env.ps1"; $env:PATH = "$env:QT_ROOT\bin;$env:PATH"
Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; public static class F { [DllImport("user32", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t); [DllImport("user32")] public static extern bool IsWindowVisible(IntPtr h); }'
function Build($which) {
    $cmd = if ($which -eq 'hybrid') { "`"$here\build.cmd`" --release" } else { "`"$scene\qt\build.cmd`"" }
    $t = [Diagnostics.Stopwatch]::StartNew()
    & cmd /c "$cmd >nul 2>nul"
    if ($LASTEXITCODE) { throw "compilation $which" }
    $t.Elapsed.TotalSeconds
}
function Edit($path, $template, $n) {   # une vraie modification, differente a chaque essai
    $text = [IO.File]::ReadAllText($path)
    [IO.File]::WriteAllText($path, ($template.Replace('#AT#', $text).Replace('#N#', "$n")))
    $text
}
$qml = "$scene\qt\qml\Satellite.qml"
$cases = @(
    @{ name = 'core'; which = 'hybrid'; path = "$here\core\src\catalog.rs"; template = "#AT#`npub const BUILD_PROBE: u32 = #N#;`n" },
    @{ name = 'core'; which = 'cpp'; path = "$scene\qt\catalog.cpp"; template = "#AT#`nint buildProbe() { return #N#; }`n" },
    @{ name = 'qml'; which = 'hybrid'; path = $qml; template = '' },
    @{ name = 'qml'; which = 'cpp'; path = $qml; template = '' })
$rebuild = @{}
foreach ($w in 'hybrid', 'cpp') { [void](Build $w) }
for ($i = 1; $i -le $Builds; $i++) {
    foreach ($c in $cases) {
        $original = [IO.File]::ReadAllText($c.path)
        try {
            if ($c.template) { [void](Edit $c.path $c.template $i) }
            else { [IO.File]::WriteAllText($c.path, $original.Replace('property real progress: 0', "property int probe$($i): $i`n    property real progress: 0")) }
            $s = Build $c.which
        } finally { [IO.File]::WriteAllText($c.path, $original) }
        [void](Build $c.which)   # retour a l'etat d'origine, non compte
        $key = "$($c.name)-$($c.which)"
        if (-not $rebuild[$key]) { $rebuild[$key] = @() }
        $rebuild[$key] += [Math]::Round($s, 2)
    }
}
$exes = @{ hybrid = "$here\dist\hybrid\s1c-hybrid.exe"; cpp = "$here\dist\cpp\s1b-qt.exe" }
$start = @{ hybrid = @(); cpp = @() }
for ($i = 0; $i -le $Starts; $i++) {     # le premier passage chauffe le cache, il n'est pas compte
    foreach ($w in $(if ($i % 2) { 'hybrid', 'cpp' } else { 'cpp', 'hybrid' })) {
        $t = [Diagnostics.Stopwatch]::StartNew()
        $p = Start-Process $exes[$w] '--pose favorites' -PassThru
        while ($t.ElapsedMilliseconds -lt 15000) {
            $h = [F]::FindWindow([NullString]::Value, 'Azuria S1-b launcher (Qt Quick)')
            if ($h -ne [IntPtr]::Zero -and [F]::IsWindowVisible($h)) { break }
            Start-Sleep -Milliseconds 1
        }
        if ($i) { $start[$w] += [Math]::Round($t.Elapsed.TotalMilliseconds) }
        Stop-Process -Id $p.Id -Force; $p.WaitForExit(); Start-Sleep -Milliseconds 300
    }
}
function Median($v) { $s = @($v | Sort-Object); $n = $s.Count; if ($n % 2) { $s[($n - 1) / 2] } else { ($s[$n / 2 - 1] + $s[$n / 2]) / 2 } }
$report = [ordered]@{
    note = 'secondes pour les recompilations ; millisecondes du lancement au launcher visible, dont 400 ms de delai fixe commun'
    rebuild_s = $rebuild; warm_start_ms = $start
    median = [ordered]@{}
}
foreach ($k in $rebuild.Keys | Sort-Object) { $report.median["rebuild-$k"] = Median $rebuild[$k] }
foreach ($k in 'hybrid', 'cpp') { $report.median["start-$k"] = Median $start[$k] }
[IO.File]::WriteAllText((Join-Path $here $Out), ($report | ConvertTo-Json -Depth 4))
$report.median | ConvertTo-Json
