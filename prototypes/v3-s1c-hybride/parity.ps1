# E9 : memes poses, hybride et C++, comparees pixel par pixel. Les images restent locales ; le rapport est versionne.
param([string]$Out = 'resultats\parite-images.json')
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System; using System.Drawing; using System.Drawing.Imaging; using System.Runtime.InteropServices;
public static class Cmp {
  public static int Different(string a, string b) {
    using (var x = new Bitmap(a)) using (var y = new Bitmap(b)) {
      var r = new Rectangle(0, 0, x.Width, x.Height);
      var p = x.LockBits(r, ImageLockMode.ReadOnly, PixelFormat.Format32bppRgb); var q = y.LockBits(r, ImageLockMode.ReadOnly, PixelFormat.Format32bppRgb);
      var m = new int[r.Width * r.Height]; var n = new int[m.Length];
      Marshal.Copy(p.Scan0, m, 0, m.Length); Marshal.Copy(q.Scan0, n, 0, n.Length);
      int d = 0; for (int i = 0; i < m.Length; ++i) if ((m[i] & 0xFFFFFF) != (n[i] & 0xFFFFFF)) ++d;
      return d;
    }
  }
}
'@
$here = $PSScriptRoot; $tmp = Join-Path $here 'target\parite'; $rows = @()
foreach ($pose in 'favorites', 'search', 'commands', 'satellite') {
    foreach ($light in $false, $true) {
        $files = @{}
        foreach ($c in @{ hybrid = 'dist\hybrid\s1c-hybrid.exe'; cpp = 'dist\cpp\s1b-qt.exe' }.GetEnumerator()) {
            $files[$c.Key] = Join-Path $tmp "$pose-$light-$($c.Key).png"
            & (Join-Path $here '..\v3-s1b-scene\shared\capture.ps1') -Exe (Join-Path $here $c.Value) -Arguments "--pose $pose" -Out $files[$c.Key] -Light:$light | Out-Null
        }
        $rows += [ordered]@{ pose = $pose; fondClair = $light; pixelsDifferents = [Cmp]::Different($files.hybrid, $files.cpp) }
        "$pose clair=$light : $($rows[-1].pixelsDifferents) pixel(s) different(s)"
    }
}
$ok = -not ($rows | Where-Object { $_.pixelsDifferents })
[IO.File]::WriteAllText((Join-Path $here $Out), ([ordered]@{ ok = $ok; captures = $rows } | ConvertTo-Json -Depth 3))
exit [int](-not $ok)
