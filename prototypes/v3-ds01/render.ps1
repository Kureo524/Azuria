# Rend la scene DS-01 dans tous ses etats et a plusieurs echelles, puis resume les controles automatiques.
#   powershell -File render.ps1 -Out captures\avant [-Tokens fichier.json]
param([string]$Out = 'captures\courant', [string]$Tokens = '', [string[]]$Scales = @('1', '1.25', '1.5', '3'))
$ErrorActionPreference = 'Stop'
$Scales = $Scales | ForEach-Object { $_ -split ',' }          # « -Scales 1,3 » arrive en un seul texte avec -File
$here = $PSScriptRoot
$exe = Join-Path $here 'out\ds01.exe'
$env:PATH = "C:\Qt\6.10.3\msvc2022_64\bin;$env:PATH"
$env:QT_ENABLE_HIGHDPI_SCALING = '0'                       # l'echelle vient seulement de QT_SCALE_FACTOR
$env:QT_FORCE_STDERR_LOGGING = '1'
$sizes = @{ '1' = '1920x1080'; '1.25' = '1536x864'; '1.5' = '1280x720'; '3' = '1280x720' }   # en DIP
$bad = 0; $total = 0
$watch = [Diagnostics.Stopwatch]::StartNew()
foreach ($s in $Scales) {
    $env:QT_SCALE_FACTOR = $s
    $dir = Join-Path $here "$Out\$($s.Replace('.', '_'))x"
    $arguments = "--render `"$dir`" --size $($sizes[$s])"
    if ($Tokens) { $arguments += " --tokens `"$((Resolve-Path $Tokens).Path)`"" }
    $log = [IO.Path]::GetTempFileName()
    $p = Start-Process $exe $arguments -PassThru -Wait -NoNewWindow -RedirectStandardError $log
    Get-Content $log | Where-Object { $_ } | ForEach-Object { "  qt: $_" }
    Remove-Item $log
    if ($p.ExitCode) { throw "echec du rendu a $s" }
    $checks = Get-Content (Join-Path $dir 'checks.json') -Raw -Encoding UTF8 | ConvertFrom-Json
    foreach ($pose in $checks.PSObject.Properties) {
        foreach ($c in $pose.Value) {
            $total++
            if (-not $c.ok) { $bad++; "KO ${s}x $($pose.Name) : $($c.name) ($($c.detail))" }
        }
    }
}
"$total controles, $bad en echec, $([Math]::Round($watch.Elapsed.TotalSeconds, 1)) s"
exit [int]($bad -gt 0)
