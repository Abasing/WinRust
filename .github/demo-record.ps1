# Drives the real bar through fullscreen transitions while a separate process captures frames.
#   .github\demo-record.ps1 bar   - the WinRust bar, its own style
#   .github\demo-record.ps1 dock  - the macOS dock style (WINRUST_STYLE=oxid)
$ErrorActionPreference = 'Continue'
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms

# The capture sees only a composed desktop: if the runner's session came in over RDP, move it onto the
# console once so the screen keeps being drawn (a disconnected RDP session captures black frames).
try {
  $quser = quser 2>$null
  $line = $quser | Select-String 'rdp-tcp' | Select-Object -First 1
  if ($line) {
    $sid = [int]($line.ToString() -replace '^.*?\s(\d+)\s+Active.*$', '$1')
    if ($sid -gt 0) { & "$env:SystemRoot\System32\tscon.exe" $sid /dest:console 2>$null | Out-Null }
  }
} catch { }

$root = Split-Path -Parent $PSScriptRoot
New-Item -ItemType Directory -Force -Path (Join-Path $root 'demo') | Out-Null
$dir = (Resolve-Path (Join-Path $root 'demo')).Path
$bar = (Resolve-Path 'target\release\topbar.exe').Path
$run = $args[0]
if (-not $run) { $run = 'bar' }

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public class FG {
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint a, uint b, bool attach);
  [DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();
}
'@

function Pump([double]$seconds) {
  $sw = [System.Diagnostics.Stopwatch]::StartNew()
  while ($sw.Elapsed.TotalSeconds -lt $seconds) {
    [System.Windows.Forms.Application]::DoEvents()
    Start-Sleep -Milliseconds 40
  }
}

# The "game": a borderless form covering the whole monitor, foreground while it is up.
$bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$form = New-Object System.Windows.Forms.Form
$form.FormBorderStyle = [System.Windows.Forms.FormBorderStyle]::None
$form.StartPosition = 'Manual'
$form.Bounds = $bounds
$form.TopMost = $true
$form.ShowInTaskbar = $false
$form.BackColor = [System.Drawing.Color]::FromArgb(24, 26, 38)

function Focus-Form {
  $null = $form.Show()
  $h = $form.Handle
  $fg = [FG]::GetForegroundWindow()
  $fgPid = [uint32]0
  $fgThread = [FG]::GetWindowThreadProcessId($fg, [ref]$fgPid)
  $my = [FG]::GetCurrentThreadId()
  if ($fgThread -ne 0 -and $fgThread -ne $my) { $null = [FG]::AttachThreadInput($fgThread, $my, $true) }
  $null = [FG]::BringWindowToTop($h)
  $null = [FG]::SetForegroundWindow($h)
  if ($fgThread -ne 0 -and $fgThread -ne $my) { $null = [FG]::AttachThreadInput($fgThread, $my, $false) }
  $form.Activate()
}

# The recorder lives in its own process so the frame loop never waits on the choreography.
$rec = Join-Path $PSScriptRoot 'demo-capture.ps1'
Start-Process pwsh -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass','-File',$rec,$dir,"run$run" -WindowStyle Hidden
Start-Sleep -Milliseconds 600

if ($run -eq 'dock') { $env:WINRUST_STYLE = 'oxid' }
Start-Process $bar

Pump 3.5          # the bar slides in on its own at startup
Focus-Form        # a fullscreen window covers the screen: the bar slides out
Pump 2.5
$form.Hide()      # and back: the bar slides in again
Pump 2.5
Focus-Form        # once more, both directions on tape
Pump 2.5
$form.Hide()
Pump 3

Stop-Process -Name topbar -Force -ErrorAction SilentlyContinue
Remove-Item Env:WINRUST_STYLE -ErrorAction SilentlyContinue
$form.Dispose()
Pump 1.5
