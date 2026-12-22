# E4 : arret complet de l'application pendant une recherche de 10 s, launcher ouvert, sur le binaire livre.
# Le code 0 prouve deux choses (app/src/main.rs) : la boucle de Qt s'est terminee, et tous les fils comptes ont fini dans
# les 2 s qui suivent la destruction des objets ; un fil restant donnerait le code 3. Une duree tres inferieure a 10 s
# prouve que la tache a ete coupee, pas attendue.
param([string]$Exe = 'dist\hybrid\s1c-hybrid.exe', [string]$Out = 'resultats\arret-pendant-tache.json', [int]$Runs = 10)
$ErrorActionPreference = 'Stop'
$rows = @()
for ($i = 1; $i -le $Runs; $i++) {
    $t = [Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process $Exe '--quit-during-task' -PassThru
    $null = $p.Handle
    $ended = $p.WaitForExit(9000)          # moins que les 10 s de la tache
    $ms = [int]$t.ElapsedMilliseconds
    if (-not $ended) { $p.Kill(); $p.WaitForExit() }
    $rows += [ordered]@{ run = $i; ended_before_task = $ended; exit_code = $p.ExitCode; ms = $ms }
}
$ok = -not ($rows | Where-Object { -not $_.ended_before_task -or $_.exit_code -ne 0 })
$json = [ordered]@{ ok = [bool]$ok; task_ms = 10000; exe = (Split-Path $Exe -Leaf); runs = $rows } | ConvertTo-Json -Depth 3
[IO.File]::WriteAllText([IO.Path]::GetFullPath([IO.Path]::Combine($PWD.Path, $Out)), $json)
$json
exit [int](-not $ok)
