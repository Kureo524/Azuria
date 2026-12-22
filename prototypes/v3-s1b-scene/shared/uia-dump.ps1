# Arbre UI Automation d'une implémentation, vu comme un lecteur d'écran : type, nom, patterns pris en charge, et
# état de sélection. Exemple :
#   powershell -File uia-dump.ps1 -Exe ..\native\target\release\s1b-native.exe -Arguments '--pose satellite'
param([Parameter(Mandatory)][string]$Exe, [string]$Arguments = '--pose satellite', [int]$DelayMs = 3000, [int]$MaxDepth = 6)
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$app = Start-Process $Exe -ArgumentList $Arguments -PassThru
Start-Sleep -Milliseconds $DelayMs
$root = [System.Windows.Automation.AutomationElement]::RootElement
$cond = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::ProcessIdProperty), $app.Id
$walker = [System.Windows.Automation.TreeWalker]::ControlViewWalker
function Show-Node($el, $depth) {
    if ($depth -gt $MaxDepth) { return }
    $c = $el.Current
    $patterns = ($el.GetSupportedPatterns() | ForEach-Object { $_.ProgrammaticName -replace 'PatternIdentifiers.Pattern', '' }) -join ','
    $sel = ''
    try {
        $p = $el.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern)
        if ($p.Current.IsSelected) { $sel = ' [selected]' }
    } catch {}
    $type = $c.ControlType.ProgrammaticName -replace 'ControlType\.', ''
    '{0}{1} "{2}" {{{3}}}{4}' -f ('  ' * $depth), $type, $c.Name, $patterns, $sel
    $child = $walker.GetFirstChild($el)
    $n = 0
    while ($child -ne $null -and $n -lt 12) {
        Show-Node $child ($depth + 1)
        $child = $walker.GetNextSibling($child)
        $n++
    }
}
foreach ($w in $root.FindAll([System.Windows.Automation.TreeScope]::Children, $cond)) {
    if ($w.Current.Name -match 'launcher') { Show-Node $w 0 }
}
Stop-Process -Id $app.Id -ErrorAction SilentlyContinue
