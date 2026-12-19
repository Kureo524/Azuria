# Fond neutre pour les captures des trois implémentations : un paysage schématique (montagnes, lune), plein écran sur
# l'écran principal, sous les fenêtres de la scène. Il évite de publier le contenu de la session de travail.
#   powershell -File backdrop.ps1 [-Light] [-Seconds 20]
param([switch]$Light, [int]$Seconds = 20)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -TypeDefinition 'using System.Runtime.InteropServices; public static class Dpi { [DllImport("user32")] public static extern bool SetProcessDpiAwarenessContext(System.IntPtr v); }'
[void][Dpi]::SetProcessDpiAwarenessContext([IntPtr]-4)
$screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$form = New-Object System.Windows.Forms.Form
$form.FormBorderStyle = 'None'; $form.StartPosition = 'Manual'; $form.Bounds = $screen; $form.ShowInTaskbar = $false; $form.TopMost = $true
$c = if ($Light) { '#c9d3de', '#aebccb', '#93a3b4', '#e9eef3' } else { '#46535f', '#53606c', '#3b4955', '#929ba5' }
$form.BackColor = [System.Drawing.ColorTranslator]::FromHtml($c[0])
$form.Add_Paint({
    param($s, $e)
    $g = $e.Graphics; $g.SmoothingMode = 'AntiAlias'
    $w = $screen.Width; $h = $screen.Height
    $pt = { param($x, $y) New-Object System.Drawing.PointF ([float]($x * $w)), ([float]($y * $h)) }
    $far = [System.Drawing.PointF[]]@((& $pt 0 .65), (& $pt .17 .37), (& $pt .26 .51), (& $pt .43 .24), (& $pt .6 .54), (& $pt .75 .31), (& $pt 1 .53), (& $pt 1 1), (& $pt 0 1))
    $near = [System.Drawing.PointF[]]@((& $pt 0 .76), (& $pt .16 .61), (& $pt .34 .71), (& $pt .54 .53), (& $pt .75 .71), (& $pt 1 .56), (& $pt 1 1), (& $pt 0 1))
    $g.FillPolygon((New-Object System.Drawing.SolidBrush ([System.Drawing.ColorTranslator]::FromHtml($c[1]))), $far)
    $g.FillPolygon((New-Object System.Drawing.SolidBrush ([System.Drawing.ColorTranslator]::FromHtml($c[2]))), $near)
    $g.FillEllipse((New-Object System.Drawing.SolidBrush ([System.Drawing.ColorTranslator]::FromHtml($c[3]))), [float](.757 * $w), [float](.145 * $h), [float](.058 * $w), [float](.058 * $w))
})
$timer = New-Object System.Windows.Forms.Timer; $timer.Interval = $Seconds * 1000; $timer.Add_Tick({ $form.Close() }); $timer.Start()
[System.Windows.Forms.Application]::Run($form)
