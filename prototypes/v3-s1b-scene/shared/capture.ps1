# Capture d'une implémentation dans un état figé, sur le fond neutre de backdrop.ps1, à l'échelle 1:1 de l'écran
# principal. Exemple :
#   powershell -File capture.ps1 -Exe ..\qt\out\s1b-qt.exe -Arguments '--pose satellite' -Out ..\captures\qt-satellite.png
param([Parameter(Mandatory)][string]$Exe, [string]$Arguments = '', [Parameter(Mandatory)][string]$Out,
      [int]$DelayMs = 3500, [switch]$Light)
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition 'using System.Runtime.InteropServices; public static class Dpi2 { [DllImport("user32")] public static extern bool SetProcessDpiAwarenessContext(System.IntPtr v); }'
[void][Dpi2]::SetProcessDpiAwarenessContext([IntPtr]-4)
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$bdArgs = @('-NoProfile', '-File', (Join-Path $here 'backdrop.ps1'), '-Seconds', '30')
if ($Light) { $bdArgs += '-Light' }
$backdrop = Start-Process powershell -ArgumentList $bdArgs -PassThru -WindowStyle Hidden
Start-Sleep -Milliseconds 1500
$app = if ($Arguments) { Start-Process $Exe -ArgumentList $Arguments -PassThru } else { Start-Process $Exe -PassThru }
Start-Sleep -Milliseconds $DelayMs
$b = New-Object System.Drawing.Bitmap 1920, 1080
$g = [System.Drawing.Graphics]::FromImage($b)
$g.CopyFromScreen(0, 0, 0, 0, $b.Size)
New-Item -ItemType Directory -Force (Split-Path -Parent $Out) | Out-Null
$b.Save($Out)
Stop-Process -Id $app.Id -ErrorAction SilentlyContinue
Stop-Process -Id $backdrop.Id -ErrorAction SilentlyContinue
"capture : $Out"
