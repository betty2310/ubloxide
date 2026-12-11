# Proof only. Updates an older ubloxide.exe to a newer one through the
# title bar, as a user does, and captures the screen after each step.
#   update-proof-windows.ps1 OLD_ZIP NEW_ZIP OUT_DIR
param([string]$OldZip, [string]$NewZip, [string]$Out)
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force -Path $Out | Out-Null

Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms, System.Drawing
Add-Type -Name Native -Namespace Proof -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, System.UIntPtr e);
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(System.IntPtr h);
'@
[Proof.Native]::SetProcessDPIAware() | Out-Null

function Shot([string]$name) {
  $b = [System.Windows.Forms.SystemInformation]::VirtualScreen
  $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen($b.Left, $b.Top, 0, 0, $bmp.Size)
  $bmp.Save((Join-Path $Out "$name.png"), [System.Drawing.Imaging.ImageFormat]::Png)
  $g.Dispose(); $bmp.Dispose()
}

function Find-Named([string]$name, [int]$seconds) {
  $root = [System.Windows.Automation.AutomationElement]::RootElement
  $cond = New-Object System.Windows.Automation.PropertyCondition(
    [System.Windows.Automation.AutomationElement]::NameProperty, $name)
  $end = (Get-Date).AddSeconds($seconds)
  while ((Get-Date) -lt $end) {
    $el = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $cond)
    if ($el) { return $el }
    Start-Sleep -Milliseconds 500
  }
  throw "No element named '$name' after $seconds s"
}

function Click-Named([string]$name, [int]$seconds = 30) {
  $el = Find-Named $name $seconds
  $r = $el.Current.BoundingRectangle
  $x = [int]($r.X + $r.Width / 2); $y = [int]($r.Y + $r.Height / 2)
  Write-Host "Click '$name' at $x,$y"
  [Proof.Native]::SetCursorPos($x, $y) | Out-Null
  Start-Sleep -Milliseconds 200
  [Proof.Native]::mouse_event(0x2, 0, 0, 0, [UIntPtr]::Zero)
  Start-Sleep -Milliseconds 80
  [Proof.Native]::mouse_event(0x4, 0, 0, 0, [UIntPtr]::Zero)
}

# The old app, unzipped as a user does.
$install = 'C:\ubx-proof\app'
Expand-Archive -Force $OldZip $install
$exe = (Get-ChildItem -Recurse $install -Filter ubloxide.exe).FullName
$before = (Get-FileHash $exe).Hash
Write-Host "Old exe $exe $before"

# The feed: the newer zip and a latest.json with its SHA-256.
$serve = 'C:\ubx-proof\serve'
New-Item -ItemType Directory -Force -Path $serve | Out-Null
Copy-Item $NewZip $serve
$zipName = Split-Path $NewZip -Leaf
$version = ($zipName -replace '^ubloxide-', '') -replace '-windows-x86_64\.zip$', ''
$sha = (Get-FileHash (Join-Path $serve $zipName)).Hash.ToLower()
@{ version = $version; notes_url = 'https://github.com/betty2310/ubloxide/releases';
   assets = @{ 'windows-x86_64' = @{ url = "http://127.0.0.1:8765/$zipName"; sha256 = $sha } } } |
  ConvertTo-Json -Depth 4 | Set-Content -Encoding ascii (Join-Path $serve 'latest.json')
Get-Content (Join-Path $serve 'latest.json')
Start-Process python -ArgumentList '-m', 'http.server', '8765', '--bind', '127.0.0.1', '--directory', $serve -WindowStyle Hidden

$env:UBLOXIDE_UPDATE_URL = 'http://127.0.0.1:8765/latest.json'
$old = Start-Process $exe -PassThru
Start-Sleep 3
[Proof.Native]::SetForegroundWindow($old.MainWindowHandle) | Out-Null

Click-Named "$version available" 40
Start-Sleep 1; Shot '1-menu'
Click-Named 'Install update'
Start-Sleep -Milliseconds 300; Shot '2-installing'
Find-Named 'Restart to update' 120 | Out-Null
Shot '3-restart'
Click-Named 'Restart to update'
Start-Sleep 5
$after = (Get-FileHash $exe).Hash
Expand-Archive -Force $NewZip 'C:\ubx-proof\check'
$expected = (Get-FileHash (Get-ChildItem -Recurse 'C:\ubx-proof\check' -Filter ubloxide.exe).FullName).Hash
Write-Host "Exe in the new zip $expected"
Write-Host "Exe after $after"
$running = Get-Process ubloxide -ErrorAction SilentlyContinue
$running | ForEach-Object { Write-Host "Running pid $($_.Id) $($_.Path) started $($_.StartTime)" }
if ($running | Where-Object Id -eq $old.Id) { throw 'The old process still runs' }
if (-not $running) { throw 'No ubloxide runs after the restart' }
if ($after -ne $expected) { throw 'The exe is not the one from the new zip' }
if (($running | Select-Object -First 1).Path -ne $exe) { throw 'The new process runs from another path' }
Get-ChildItem (Split-Path $exe) | Format-Table Name, Length

# The gear menu names the version that runs now.
$running | Select-Object -First 1 | ForEach-Object { [Proof.Native]::SetForegroundWindow($_.MainWindowHandle) | Out-Null }
Start-Sleep 2
Shot '4-after-restart'
try {
  Click-Named 'Theme, font, and updates' 15
  Start-Sleep 1; Shot '5-gear-after-restart'
} catch { Write-Host "Gear menu not found by name: $_" }
Write-Host "PASS: the app updated itself to $version and restarted into it"
