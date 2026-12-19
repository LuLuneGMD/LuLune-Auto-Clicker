# Starts a packaged Windows build on a test machine: checks the size of every
# page, that a tall page stays on the screen and gives the window its place
# back, presses the hotkey, and quits. The other systems use smoke.sh.
#
#   scripts/smoke.ps1 <portable zip> <output folder>
#
# It sends real input, so it only runs on CI machines.
param([Parameter(Mandatory)][string]$Zip, [Parameter(Mandatory)][string]$Out)
$ErrorActionPreference = "Stop"
if (-not $env:CI) { throw "This sends real input: it only runs on CI machines." }

$name = (Get-Content brand.json -Raw | ConvertFrom-Json).name
New-Item -ItemType Directory -Force $Out | Out-Null
$dir = Join-Path ([IO.Path]::GetTempPath()) "smoke-$name"
Expand-Archive $Zip $dir
New-Item -ItemType Directory -Force "$dir\Data" | Out-Null
# The test presses the hotkey with synthetic input, which is ignored by default.
[IO.File]::WriteAllText("$dir\Data\settings.json", '{"version":1,"hotkeys":{"ignoreSynthetic":false},"behavior":{"onboardingDone":true}}')

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Win {
  public struct Rect { public int Left, Top, Right, Bottom; }
  public struct Point { public int X, Y; }
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr window, out Rect rect);
  [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr window, ref Point point);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr window, IntPtr after, int x, int y, int w, int h, uint flags);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
}
"@
[void][Win]::SetProcessDPIAware()
$exe = "$dir\$name.exe"
$area = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
Write-Host "work area: $($area.Width)x$($area.Height)"

function Read-Log { (Get-ChildItem $dir -Recurse -Filter *.log | Get-Content) -join "`n" }
function Save-Screen($file) {
  $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $image = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
  [System.Drawing.Graphics]::FromImage($image).CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
  $image.Save((Join-Path (Resolve-Path $Out) "$file.png"))
}
function Get-Window {
  $app.Refresh()
  $rect = New-Object Win+Rect
  $at = New-Object Win+Point
  [void][Win]::GetClientRect($app.MainWindowHandle, [ref]$rect)
  [void][Win]::ClientToScreen($app.MainWindowHandle, [ref]$at)
  [pscustomobject]@{ X = $at.X; Y = $at.Y; Width = $rect.Right; Height = $rect.Bottom }
}
function Show-Page($page) {
  Start-Process $exe "--page", $page -Wait
  Start-Sleep 2
  $w = Get-Window
  Write-Host "$page page: $($w.Width)x$($w.Height) at $($w.X),$($w.Y)"
  if ($w.X -lt $area.X -or $w.Y -lt $area.Y -or $w.X + $w.Width -gt $area.Right -or $w.Y + $w.Height -gt $area.Bottom) { throw "the $page page goes off the screen" }
  $w
}
function Assert-Size($w, $width, $least, $most) {
  $width = [Math]::Min($width, $area.Width)
  if ($w.Width -ne $width -or $w.Height -lt $least -or $w.Height -gt $most) { throw "expected $width by $least to $most" }
}
function Send-Hotkey {
  # Control and Y, with the scan codes a real keyboard sends.
  foreach ($step in @(0x11, 0x1D, 0), @(0x59, 0x15, 0), @(0x59, 0x15, 2), @(0x11, 0x1D, 2)) {
    [Win]::keybd_event($step[0], $step[1], $step[2], [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 50
  }
}

$app = Start-Process $exe "--page", "advanced" -PassThru
try {
  for ($i = 0; $i -lt 60 -and (Read-Log) -notmatch "interface ready"; $i++) { Start-Sleep 1 }
  if ((Read-Log) -notmatch "interface ready") { throw "the interface did not load" }
  Start-Sleep 3
  Assert-Size (Show-Page "advanced") 1100 600 700
  Save-Screen "1-advanced"
  Assert-Size (Show-Page "zones") 940 280 350
  Save-Screen "2-zones"
  Assert-Size (Show-Page "points") 940 340 420
  Save-Screen "3-points"
  Assert-Size (Show-Page "settings") 940 560 660
  Save-Screen "4-settings"
  Assert-Size (Show-Page "simple") 940 150 200
  Save-Screen "5-simple"

  # Near the bottom of the screen: up for a tall page, then back.
  [void][Win]::SetWindowPos($app.MainWindowHandle, [IntPtr]::Zero, 20, $area.Bottom - 220, 0, 0, 0x15)
  Start-Sleep 1
  $before = Get-Window
  $tall = Show-Page "settings"
  if ($tall.Y -ge $before.Y) { throw "the window did not make room" }
  $after = Show-Page "simple"
  if ($after.X -ne $before.X -or $after.Y -ne $before.Y) { throw "the window did not go back to $($before.X),$($before.Y)" }

  # The app's own window is in front, where its hotkey once went unheard.
  [void][Win]::SetCursorPos(400, 200)
  Send-Hotkey
  Start-Sleep 3
  Save-Screen "6-clicking"
  Send-Hotkey
  Start-Sleep 1
  if ((Read-Log) -notmatch "run ended after ([\d.]+)s, (\d+) clicks") { throw "the hotkey did not start the clicks" }
  $rate = [double]$Matches[2] / [double]$Matches[1]
  Write-Host "$($Matches[2]) clicks in $($Matches[1]) s"
  if ($rate -lt 23 -or $rate -gt 27) { throw "wrong click rate" }

  Start-Process $exe "--quit" -Wait
  if (-not $app.WaitForExit(10000)) { throw "the app did not quit when asked" }
  Write-Host "SMOKE TEST OK"
} finally {
  if (-not $app.HasExited) { Stop-Process -Id $app.Id -Force }
  Write-Host "--- app log"
  Read-Log | Tee-Object "$Out\app.log"
}
