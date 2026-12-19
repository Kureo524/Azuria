# Demonstration S4 avec le VRAI Explorateur de Windows comme source du glisser.
#
#   powershell -ExecutionPolicy Bypass -File demo-explorateur.ps1            a la main : suivre les etapes affichees
#   powershell -ExecutionPolicy Bypass -File demo-explorateur.ps1 -Auto 3    gestes joues 3 fois (session inoccupee)
#
# Une fenetre « cible » accepte les fichiers, une fenetre « cache » la recouvre entierement : sans l'Overview, le depot
# est impossible. Le script ouvre sa propre fenetre de l'Explorateur sur un dossier temporaire, et ferme tout a la fin.
param([int]$Auto = 0, [string]$Out = 'resultats\explorateur.json', [int]$TimeoutSeconds = 120)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$exe = Join-Path $PSScriptRoot 'target\release\s4-overview.exe'
if (-not (Test-Path $exe)) { throw 'compiler d''abord : cargo build --release' }
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, WindowsBase
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices; using System.Threading;
public static class M {
  [DllImport("user32")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32")] static extern void mouse_event(uint f, int x, int y, int d, UIntPtr e);
  [DllImport("user32")] static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32")] public static extern bool GetCursorPos(out P p);
  [DllImport("user32")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int t, bool r);
  [DllImport("user32")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  public struct P { public int X, Y; }
  public static void Down() { mouse_event(2, 0, 0, 0, UIntPtr.Zero); }
  public static void Up() { mouse_event(4, 0, 0, 0, UIntPtr.Zero); }
  public static void Glide(int x, int y) {
    P a; GetCursorPos(out a);
    for (int i = 1; i <= 20; ++i) { SetCursorPos(a.X + (x - a.X) * i / 20, a.Y + (y - a.Y) * i / 20); mouse_event(1, 0, 0, 0, UIntPtr.Zero); Thread.Sleep(12); }
  }
  public static void CtrlAltO() { foreach (var k in new byte[] { 17, 18, 79 }) keybd_event(k, 0, 0, UIntPtr.Zero); foreach (var k in new byte[] { 79, 18, 17 }) keybd_event(k, 0, 2, UIntPtr.Zero); }
}
'@
[void][M]::SetProcessDpiAwarenessContext([IntPtr]-4)
function Wait-For([scriptblock]$test, [int]$ms = 8000) {
    $t = [Diagnostics.Stopwatch]::StartNew()
    while ($t.ElapsedMilliseconds -lt $ms) { $v = & $test; if ($v) { return $v }; Start-Sleep -Milliseconds 30 }
}
function Lines($p) { if (Test-Path $p) { @(Get-Content $p -Encoding UTF8 | ForEach-Object { "$_" }) } else { @() } }   # texte nu : Get-Content y attache des chemins locaux

# Dossier et journaux au nom unique : le nettoyage ne peut effacer que ce que cet essai a cree.
$id = [guid]::NewGuid().ToString('N')
$folder = Join-Path $env:TEMP "Azuria-S4-demo-$id"
$file = 'azuria-s4-fichier.txt'
$shell = New-Object -ComObject Shell.Application
$results = @()
for ($run = 1; $run -le [Math]::Max(1, $Auto); $run++) {
    New-Item -ItemType Directory -Force $folder | Out-Null
    Set-Content (Join-Path $folder $file) 'Azuria S4'
    $ovLog = Join-Path $env:TEMP "azuria-s4-overview-$id.log"; $tLog = Join-Path $env:TEMP "azuria-s4-cible-$id.log"
    Remove-Item $ovLog, $tLog -ErrorAction SilentlyContinue
    $procs = @(); $explorer = $null
    $row = [ordered]@{ run = $run; hand = $(if ($Auto) { 'simulee' } else { 'reelle' }); source = 'explorer.exe' }
    try {
        $procs += Start-Process $exe "--target `"$tLog`" 1000,350,600,450" -PassThru
        Start-Sleep -Milliseconds 500
        $procs += Start-Process $exe '--cover 980,330,640,490' -PassThru
        $procs += Start-Process $exe "--overview `"$ovLog`"" -PassThru
        Start-Process explorer.exe "`"$folder`""
        $explorer = Wait-For { $shell.Windows() | Where-Object { $_.Document.Folder.Self.Path -eq $folder } | Select-Object -First 1 }
        if (-not $explorer) { throw 'fenetre de l''Explorateur introuvable' }
        $h = [IntPtr]$explorer.HWND
        [void][M]::MoveWindow($h, 60, 120, 860, 620, $true); [void][M]::SetForegroundWindow($h)
        if (-not (Wait-For { (Lines $ovLog) -contains 'overview:ready' })) { throw 'l''Overview ne demarre pas' }
        if ($Auto) {
            $cond = New-Object System.Windows.Automation.AndCondition `
                (New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::ControlTypeProperty), ([System.Windows.Automation.ControlType]::ListItem)),
                (New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::ClassNameProperty), 'UIItem')
            $item = Wait-For { [System.Windows.Automation.AutomationElement]::FromHandle($h).FindFirst('Descendants', $cond) }
            if (-not $item) { throw 'fichier introuvable dans l''Explorateur' }
            # La fenetre finit de s'ouvrir : on attend que le fichier ne bouge plus, et qu'il soit bien sous le pointeur.
            # Sinon la main simulee attrape le vide, et le glisser ne commence jamais.
            $script:lastSeen = ''; $script:still = 0
            $steady = Wait-For {
                $b = $item.Current.BoundingRectangle; $now = "$b"
                if ($now -eq $script:lastSeen) { $script:still++ } else { $script:still = 0; $script:lastSeen = $now }
                $at = [System.Windows.Automation.AutomationElement]::FromPoint((New-Object System.Windows.Point ($b.X + [Math]::Min(40, $b.Width / 2)), ($b.Y + $b.Height / 2)))
                $w = [System.Windows.Automation.TreeWalker]::ControlViewWalker
                $on = $false; for ($e = $at; $e -and -not $on; $e = $w.GetParent($e)) { $on = [System.Windows.Automation.Automation]::Compare($e, $item) }
                $script:still -ge 8 -and $on
            }
            if (-not $steady) { throw 'le fichier n''est pas atteignable dans l''Explorateur' }
            $r = $item.Current.BoundingRectangle
            [M+P]$home_ = New-Object M+P; [void][M]::GetCursorPos([ref]$home_)
            try {
                [M]::Glide($r.X + [Math]::Min(40, $r.Width / 2), $r.Y + $r.Height / 2); Start-Sleep -Milliseconds 150
                [M]::Down(); Start-Sleep -Milliseconds 120
                [M]::Glide($r.X + 160, $r.Y + 120); Start-Sleep -Milliseconds 300
                [M]::CtrlAltO()
                $thumb = Wait-For { Lines $ovLog | Where-Object { $_ -like 'thumb *S4 Cible' } | Select-Object -Last 1 } 3000
                $row.overviewDuringDrag = [bool]$thumb
                if ($thumb) {
                    $v = $thumb.Split(' ')[2..5] | ForEach-Object { [int]$_ }
                    [M]::Glide(($v[0] + $v[2]) / 2, ($v[1] + $v[3]) / 2)
                    [void](Wait-For { Lines $ovLog | Where-Object { $_ -like 'overview:foreground_is_target*' } } 3000)
                    Start-Sleep -Milliseconds 250
                    [M]::Glide(1300, 575); Start-Sleep -Milliseconds 300
                }
            } finally { [M]::Up(); Start-Sleep -Milliseconds 400; [void][M]::SetCursorPos($home_.X, $home_.Y) }
        } else {
            ''
            '1. Dans la fenetre de l''Explorateur, attraper azuria-s4-fichier.txt et GARDER le bouton enfonce.'
            '2. Sans relacher, appuyer sur Ctrl+Alt+O : l''Overview s''ouvre.'
            '3. Aller sur la miniature « S4 Cible » et attendre une demi-seconde : la fenetre blanche passe devant.'
            '4. Relacher le fichier sur cette fenetre blanche.'
            "(attente : $TimeoutSeconds s)"
        }
        $drop = Wait-For { Lines $tLog | Where-Object { $_ -like 'target:drop*' } } $(if ($Auto) { 3000 } else { $TimeoutSeconds * 1000 })
        $row.overviewDuringDrag = [bool](Lines $ovLog | Where-Object { $_ -eq 'overview:dragenter' })
        $row.dropped = [bool]($drop -match [regex]::Escape($file))
        $row.fileStillInSource = Test-Path (Join-Path $folder $file)      # copie, jamais deplacement
        $row.overviewLog = @(Lines $ovLog | Where-Object { $_ -notlike 'thumb *' } | ForEach-Object { $_ -replace '(activate ).*( setforeground)', '$1…$2' })
        $row.targetLog = @(Lines $tLog)
    } catch { $row.dropped = $false; $row.error = "$_".Replace($env:USERPROFILE, '~') }
    finally {
        if ($explorer) { try { $explorer.Quit() } catch { } }
        $procs | Where-Object { -not $_.HasExited } | ForEach-Object { Stop-Process -Id $_.Id -Force }
        Remove-Item -Recurse -Force $folder -ErrorAction SilentlyContinue
        Remove-Item $ovLog, $tLog -ErrorAction SilentlyContinue
    }
    $results += $row
    '{0} : {1}' -f $run, $(if ($row.dropped) { 'fichier depose dans la fenetre cachee' } else { "ECHEC $($row.error)" })
}
$ok = -not ($results | Where-Object { -not ($_.dropped -and $_.overviewDuringDrag -and $_.fileStillInSource -and ($_.overviewLog -contains 'overview:foreground_is_target=true')) })
$path = Join-Path $PSScriptRoot $Out
if (-not $Auto) { $path = $path -replace '\.json$', '-main-reelle.json' }
[IO.File]::WriteAllText($path, ([ordered]@{ ok = [bool]$ok; runs = $results } | ConvertTo-Json -Depth 5))
"resultat : $path"
exit [int](-not $ok)
