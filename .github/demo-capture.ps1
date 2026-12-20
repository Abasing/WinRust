# Captures the screen as JPEG frames at about 25 fps for ~18 s.
#   pwsh -File demo-capture.ps1 <output directory> <file tag>
$ErrorActionPreference = 'Continue'
Add-Type -TypeDefinition 'using System.Runtime.InteropServices; public class Dpi { [DllImport("user32.dll")] public static extern bool SetProcessDPIAware(); }'
$null = [Dpi]::SetProcessDPIAware()
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms

$dir = $args[0]
$tag = if ($args[1]) { $args[1] } else { 'run' }
$codec = [System.Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq 'image/jpeg' }
$ep = New-Object System.Drawing.Imaging.EncoderParameters(1)
$ep.Param[0] = New-Object System.Drawing.Imaging.EncoderParameter([System.Drawing.Imaging.Encoder]::Quality, [long]58)

$sw = [System.Diagnostics.Stopwatch]::StartNew()
$i = 0
$dark = 0
while ($sw.Elapsed.TotalSeconds -lt 18) {
  try {
    $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $bmp = New-Object System.Drawing.Bitmap($b.Width, $b.Height)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($b.X, $b.Y, 0, 0, $bmp.Size) | Out-Null
    $g.Dispose()
    $bmp.Save((Join-Path $dir ('{0}_{1:d4}.jpg' -f $tag, $i)), $codec, $ep)
    if ($i % 10 -eq 0) {
      $t = ($bmp.GetPixel(8, 8).R + $bmp.GetPixel(($bmp.Width - 8), 8).G + $bmp.GetPixel(8, ($bmp.Height - 8)).B) / 3
      if ($t -lt 4) { $dark++ }
    }
    $bmp.Dispose()
  } catch { }
  $i++
  Start-Sleep -Milliseconds 15
}
if ($dark -ge 2) { Set-Content -Path (Join-Path $dir 'BLACK_FRAMES.txt') -Value "all-black samples: $dark (the session was probably disconnected)" }
