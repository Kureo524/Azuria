# Essai de bout en bout, vu de l'exterieur : vrai raccourci global, vraie frappe, arbre UI Automation, vrais clics.
# Envoie de vraies entrees clavier et souris : a lancer sur une machine de test, ou session inoccupee.
#   powershell -File smoke.ps1 -Exe dist\hybrid\s1c-hybrid.exe -Out rapport.json [-Capture image.png]
param([Parameter(Mandatory)][string]$Exe, [Parameter(Mandatory)][string]$Out, [string]$Capture)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms, System.Drawing
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
public static class W {
  [DllImport("user32")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32")] static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32")] static extern void mouse_event(uint f, int x, int y, int d, UIntPtr e);
  [DllImport("user32")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32")] static extern IntPtr WindowFromPoint(POINT p);
  [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32")] static extern IntPtr GetForegroundWindow();
  struct POINT { public int x, y; }
  public static void Keys(params byte[] ks) {
    foreach (var k in ks) keybd_event(k, 0, 0, UIntPtr.Zero);
    for (int i = ks.Length - 1; i >= 0; --i) keybd_event(ks[i], 0, 2, UIntPtr.Zero);
  }
  public static void Click() { mouse_event(2, 0, 0, 0, UIntPtr.Zero); mouse_event(4, 0, 0, 0, UIntPtr.Zero); }
  public static uint PidAt(int x, int y) { uint p; GetWindowThreadProcessId(WindowFromPoint(new POINT { x = x, y = y }), out p); return p; }
  public static uint ForegroundPid() { uint p; GetWindowThreadProcessId(GetForegroundWindow(), out p); return p; }
}
'@
[void][W]::SetProcessDpiAwarenessContext([IntPtr]-4)
$A = [System.Windows.Automation.AutomationElement]
$checks = New-Object System.Collections.ArrayList
function Check($name, $ok, $detail) { [void]$checks.Add([ordered]@{ name = $name; ok = [bool]$ok; detail = "$detail" }) }
function Wait-For([scriptblock]$test, [int]$ms = 5000) {
    $t = [Diagnostics.Stopwatch]::StartNew()
    while ($t.ElapsedMilliseconds -lt $ms) { $v = & $test; if ($v) { return $v }; Start-Sleep -Milliseconds 30 }
    return $null
}
$before = [System.Windows.Forms.Cursor]::Position
$screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$app = Start-Process $Exe -PassThru
try {
    $byPid = New-Object System.Windows.Automation.PropertyCondition $A::ProcessIdProperty, $app.Id
    function Launcher { $A::RootElement.FindAll('Children', $byPid) | Where-Object { $_.Current.Name -match 'launcher' -and -not $_.Current.IsOffscreen } | Select-Object -First 1 }
    function Find-All($root, $type) {
        $c = New-Object System.Windows.Automation.PropertyCondition $A::ControlTypeProperty, ([System.Windows.Automation.ControlType]::$type)
        @($root.FindAll('Descendants', $c))
    }
    $frame = Wait-For { $A::RootElement.FindAll('Children', $byPid) | Where-Object { $_.Current.Name -match 'frame' } | Select-Object -First 1 } 20000
    Check 'demarrage : fenetre du cadre' $frame
    Start-Sleep -Milliseconds 800
    # Le cadre est vraiment dessine : couleur du jeton au bord de l'ecran, autre chose au-dela de la bande.
    $bmp = New-Object Drawing.Bitmap 3, 40; [Drawing.Graphics]::FromImage($bmp).CopyFromScreen([int]($screen.Width / 2), 0, 0, 0, $bmp.Size)
    $edge = $bmp.GetPixel(1, 2)
    Check 'cadre dessine par DirectComposition (#14181E)' ($edge.R -eq 0x14 -and $edge.G -eq 0x18 -and $edge.B -eq 0x1E) $edge
    # Une application de test sous le launcher : elle doit recevoir les clics a cote du panneau, et seulement ceux-la.
    $below = New-Object Windows.Forms.Form -Property @{ FormBorderStyle = 'None'; StartPosition = 'Manual'; ShowInTaskbar = $false; Bounds = (New-Object Drawing.Rectangle 20, ([int]($screen.Height / 2)), ($screen.Width - 40), ([int]($screen.Height / 2) - 20)) }
    $script:clicks = 0
    $below.Add_MouseDown({ $script:clicks++ })
    $below.Show(); $below.TopMost = $true; $below.TopMost = $false       # devant les fenetres de la session, sans rester epinglee
    [Windows.Forms.Application]::DoEvents()
    function Click-At($x, $y) { [void][W]::SetCursorPos($x, $y); Start-Sleep -Milliseconds 60; [W]::Click(); foreach ($n in 1..10) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 15 } }
    [void][W]::SetCursorPos($screen.Width / 2, $screen.Height / 3)
    Check 'launcher ferme : rien ne capte les clics en bas' ([W]::PidAt($screen.Width / 2, $screen.Height - 150) -ne $app.Id)

    [W]::Keys(0x11, 0x12, 0x20)                                  # Ctrl+Alt+Espace
    $win = Wait-For { Launcher }
    Check 'raccourci global : le launcher s''ouvre' $win
    Start-Sleep -Milliseconds 600
    Check 'le launcher prend le clavier' ([W]::ForegroundPid() -eq $app.Id)
    $r = $win.Current.BoundingRectangle
    Check 'place en bas de l''ecran' ([Math]::Abs($r.Bottom - $screen.Bottom) -le 1) "$r"
    Check 'favoris affiches' ((Find-All $win ListItem).Count -eq 4) (Find-All $win ListItem).Count

    # Ouverture et fermeture interrompues : quatre bascules a 70 ms, puis l'etat final doit etre le bon et complet.
    foreach ($n in 1..4) { [W]::Keys(0x11, 0x12, 0x20); Start-Sleep -Milliseconds 70 }
    Start-Sleep -Milliseconds 700
    $win = Launcher
    $h = if ($win) { $win.Current.BoundingRectangle } else { $null }
    Check 'animations interrompues : ouvert, a sa place, 4 favoris' ($win -and "$h" -eq "$r" -and (Find-All $win ListItem).Count -eq 4) "$h"

    [W]::Keys(0x4E); [W]::Keys(0x45)                             # « ne »
    $items = Wait-For { $i = Find-All $win ListItem; if ($i.Count -ge 5 -and $i[0].Current.Name -like 'Ne*') { $i } }
    Check 'saisie et filtrage au clavier' $items ($items | ForEach-Object { $_.Current.Name })
    [W]::Keys(0x28)                                              # fleche bas
    $sel = Wait-For { @(Find-All $win ListItem | Where-Object { $_.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern).Current.IsSelected }) }
    Check 'fleche bas : selection exposee a UI Automation' (@($sel).Count -eq 1 -and $sel[0].Current.Name -eq (Find-All $win ListItem)[1].Current.Name) $sel[0].Current.Name

    $list = (Find-All $win List)[0].Current.BoundingRectangle
    Check 'le panneau capte les clics' ([W]::PidAt($list.X + $list.Width / 2, $list.Y + 20) -eq $app.Id)
    Check 'a cote du panneau, les clics passent' ([W]::PidAt($list.X - 60, $list.Y + 20) -ne $app.Id)

    $n0 = $script:clicks
    Click-At ($list.X + $list.Width / 2) ($list.Y + $list.Height - 8)
    Check 'clic sur le panneau : l''application dessous ne recoit rien' ($script:clicks -eq $n0) ($script:clicks - $n0)
    $dots = Find-All $win Button | Where-Object { $_.Current.Name -like 'Actions pour*' } | Select-Object -Index 1
    $d = $dots.Current.BoundingRectangle
    [void][W]::SetCursorPos($d.X + $d.Width / 2, $d.Y + $d.Height / 2); Start-Sleep -Milliseconds 80; [W]::Click()
    $menu = Wait-For { $m = Find-All $win MenuItem; if ($m.Count -eq 4) { $m } }
    Check 'clic sur les trois points : satellite et ses 4 actions' $menu ($menu | ForEach-Object { $_.Current.Name })
    Start-Sleep -Milliseconds 400
    if ($Capture) {
        $b = New-Object Drawing.Bitmap $screen.Width, $screen.Height
        [Drawing.Graphics]::FromImage($b).CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save($Capture)
    }
    $fav = $menu[3].Current
    $target = $dots.Current.Name -replace '^Actions pour ', ''
    Check 'role favorite lu dans le menu' ($fav.Name -eq 'Ajouter aux favoris') $fav.Name
    $f = $fav.BoundingRectangle
    [void][W]::SetCursorPos($f.X + $f.Width / 2, $f.Y + $f.Height / 2); Start-Sleep -Milliseconds 80; [W]::Click()
    Check 'commande executee : le satellite se ferme' (Wait-For { (Find-All $win MenuItem).Count -eq 0 })
    foreach ($i in 1..2) { [W]::Keys(0x08) }                     # efface la recherche
    $last = Wait-For { $i = Find-All $win ListItem; if ($i.Count -eq 5) { $i[4].Current.Name } }
    Check 'le favori ajoute est le bon' ($last -eq $target) "$last / $target"
    # Un lecteur d'ecran lit les lignes dans cet ordre : il doit suivre l'ordre affiche, de haut en bas.
    $y = @(Find-All $win ListItem | ForEach-Object { $_.Current.BoundingRectangle.Y })
    Check 'ordre de lecture = ordre affiche' ("$y" -eq "$($y | Sort-Object)") "$y"
    [W]::Keys(0x1B)                                              # Echap
    Check 'Echap ferme le launcher' (Wait-For { -not (Launcher) })
    Start-Sleep -Milliseconds 400
    $n0 = $script:clicks
    Click-At ($list.X + $list.Width / 2) ($list.Y + 20)
    Check 'launcher ferme : l''application dessous recoit vraiment le clic' ($script:clicks -eq $n0 + 1) ($script:clicks - $n0)
    $below.Close()
    if ($Exe -match 'hybrid') {
        [W]::Keys(0x11, 0x12, 0x7B)                              # Ctrl+Alt+F12
        Check 'arret propre, code 0' ($app.WaitForExit(5000) -and $app.ExitCode -eq 0) $app.ExitCode
    }
} catch { Check 'scenario complet' $false $_ }
finally {
    if ($below) { $below.Dispose() }
    [System.Windows.Forms.Cursor]::Position = $before
    if (-not $app.HasExited) { Stop-Process -Id $app.Id -Force }
}
$bad = @($checks | Where-Object { -not $_.ok }).Count
$report = [ordered]@{ ok = ($bad -eq 0); exe = (Split-Path $Exe -Leaf); os = [Environment]::OSVersion.VersionString; checks = $checks }
[IO.File]::WriteAllText([IO.Path]::GetFullPath([IO.Path]::Combine($PWD.Path, $Out)), ($report | ConvertTo-Json -Depth 4))
$checks | ForEach-Object { '{0} {1} | {2}' -f $(if ($_.ok) { 'ok' } else { 'KO' }), $_.name, $_.detail }
exit [int]($bad -gt 0)
