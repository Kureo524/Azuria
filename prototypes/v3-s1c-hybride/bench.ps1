# Serie comparative hybride / C++ (CRITERES.md, partie 3) : meme scenario que S1-b, ordre alterne ABBA.
#   powershell -File bench.ps1 [-Runs 10]
# Note pour chaque execution l'inactivite du clavier et de la souris, l'alimentation et les processus charges : une
# execution perturbee reste dans les resultats, avec sa raison.
param([int]$Runs = 10, [string]$Out = 'resultats\bench')
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot; $dir = Join-Path $here $Out
New-Item -ItemType Directory -Force $dir | Out-Null
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
public static class Idle {
  [StructLayout(LayoutKind.Sequential)] struct L { public uint s; public uint t; }
  [DllImport("user32")] static extern bool GetLastInputInfo(ref L l);
  public static double Seconds() { var l = new L(); l.s = 8; GetLastInputInfo(ref l); return unchecked((uint)Environment.TickCount - l.t) / 1000.0; }
}
'@
$exes = @{ hybrid = "$here\dist\hybrid\s1c-hybrid.exe"; cpp = "$here\dist\cpp\s1b-qt.exe" }
$log = @()
for ($i = 1; $i -le $Runs; $i++) {
    foreach ($w in $(if ($i % 2) { 'hybrid', 'cpp' } else { 'cpp', 'hybrid' })) {
        $file = Join-Path $dir "$w-$i.json"
        if (Test-Path $file) { continue }              # reprise apres interruption
        $t0 = Get-Date
        $cpu0 = @{}; Get-Process | ForEach-Object { if ($_.CPU) { $cpu0[$_.Id] = $_.CPU } }
        $p = Start-Process $exes[$w] "--bench `"$file`"" -PassThru
        $null = $p.Handle
        if (-not $p.WaitForExit(420000)) { $p.Kill(); throw "$w-$i : delai depasse" }
        $secs = ((Get-Date) - $t0).TotalSeconds
        $busy = Get-Process | Where-Object { $_.CPU -and $cpu0[$_.Id] -and $_.Id -ne $p.Id } |
            ForEach-Object { [pscustomobject]@{ n = $_.ProcessName; c = [Math]::Round(($_.CPU - $cpu0[$_.Id]) / $secs * 100, 1) } } |
            Where-Object c -gt 3 | Sort-Object c -Descending | Select-Object -First 5
        $log += [ordered]@{
            run = "$w-$i"; start = $t0.ToString('s'); seconds = [Math]::Round($secs); exit = $p.ExitCode
            userActive = ([Idle]::Seconds() -lt $secs)
            power = [string](Get-CimInstance Win32_Battery).BatteryStatus
            otherCpuPercentOfCore = @($busy | ForEach-Object { "$($_.n) $($_.c)" })
        }
        ConvertTo-Json @($log) -Depth 4 | Set-Content -Encoding utf8 (Join-Path $here 'resultats\bench-conditions.json')
        "$w-$i exit $($p.ExitCode) $([Math]::Round($secs)) s"
        Start-Sleep -Seconds 3
    }
}
