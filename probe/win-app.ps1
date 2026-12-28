# Probe 5g-10 (c), 5g-11 (d) and (e), and the app's own answer for 5g-10 (b), on the installed gEdit.
# Every evidence line starts with PROBE.
$ErrorActionPreference = 'Continue'
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$os = Get-CimInstance Win32_OperatingSystem
"PROBE OS: $($os.Caption) version $($os.Version) build $($os.BuildNumber) producttype=$($os.ProductType) image=$env:ImageOS $env:ImageVersion session=$((Get-Process -Id $PID).SessionId) interactive=$([Environment]::UserInteractive)"
"PROBE explorer.exe running: $(@(Get-Process explorer -ErrorAction SilentlyContinue).Count)"

Add-Type -TypeDefinition @"
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
public static class Win {
  delegate bool EnumProc(IntPtr h, IntPtr l);
  [StructLayout(LayoutKind.Sequential)] struct RECT { public int L, T, R, B; }
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc p, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint msg, IntPtr w, IntPtr l);
  public class Info { public IntPtr Handle; public uint Pid; public string Title; public string Class; public bool Iconic; public int Width, Height; }
  public static List<Info> Windows(int[] pids) {
    var list = new List<Info>();
    EnumWindows((h, l) => {
      uint pid; GetWindowThreadProcessId(h, out pid);
      if (Array.IndexOf(pids, (int)pid) < 0 || !IsWindowVisible(h)) return true;
      var title = new StringBuilder(512); GetWindowTextW(h, title, 512);
      var cls = new StringBuilder(256); GetClassNameW(h, cls, 256);
      RECT r; GetWindowRect(h, out r);
      list.Add(new Info { Handle = h, Pid = pid, Title = title.ToString(), Class = cls.ToString(), Iconic = IsIconic(h), Width = r.R - r.L, Height = r.B - r.T });
      return true;
    }, IntPtr.Zero);
    return list;
  }
  static void Open(string file) {
    // What a double-click does: the shell's default verb, in the file's folder.
    var info = new ProcessStartInfo(file) { UseShellExecute = true, WorkingDirectory = Path.GetDirectoryName(file) };
    Process.Start(info);
  }
  public static void DoubleClick(string file) { Open(file); }
  public static void Together(string[] files) {
    var barrier = new Barrier(files.Length);
    var threads = new List<Thread>();
    foreach (var f in files) {
      var file = f;
      var t = new Thread(() => { barrier.SignalAndWait(); Open(file); });
      t.SetApartmentState(ApartmentState.STA);
      threads.Add(t); t.Start();
    }
    foreach (var t in threads) t.Join();
  }
}
"@

$root = 'C:\gedit-probe'
$appConfig = Join-Path $env:APPDATA 'com.pburg.gedit'
$appLocal = Join-Path $env:LOCALAPPDATA 'com.pburg.gedit'
$program = "%`r`nO0001 (PROBE)`r`nG90 G54 G17`r`nT1 M6`r`nG0 X0 Y0`r`nG43 H1 Z5.`r`nM30`r`n%`r`n"
function New-Program($path) {
  New-Item -ItemType Directory -Force (Split-Path $path) | Out-Null
  [System.IO.File]::WriteAllText($path, $program)
}

# --- install -------------------------------------------------------------------------------
$setup = Get-ChildItem (Join-Path $env:GITHUB_WORKSPACE 'src-tauri\target\release\bundle\nsis\*.exe') | Select-Object -First 1
"PROBE installer: $($setup.Name)"
$p = Start-Process $setup.FullName -ArgumentList '/S' -PassThru -Wait
"PROBE silent install exit=$($p.ExitCode)"
$uninstall = Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*', 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*' -ErrorAction SilentlyContinue | Where-Object DisplayName -eq 'gEdit'
$installDir = ($uninstall.InstallLocation | Select-Object -First 1).Trim('"')
$exe = Join-Path $installDir 'gedit-nc.exe'
"PROBE installed: $exe present=$(Test-Path $exe) hive=$($uninstall.PSPath -replace '.*::','')"

"--- registry"
foreach ($ext in 'nc', 'tap', 'cnc', 'eia', 'ncc', 'ptp', 'min', 'ssb', 'mpf', 'spf', 'txt', 'h') {
  $cu = (Get-ItemProperty "Registry::HKEY_CURRENT_USER\Software\Classes\.$ext" -ErrorAction SilentlyContinue).'(default)'
  $lm = (Get-ItemProperty "Registry::HKEY_LOCAL_MACHINE\Software\Classes\.$ext" -ErrorAction SilentlyContinue).'(default)'
  "PROBE assoc .$ext HKCU=[$cu] HKLM=[$lm]"
}
"PROBE open command of 'NC program': $((Get-ItemProperty 'Registry::HKEY_CURRENT_USER\Software\Classes\NC program\shell\open\command' -ErrorAction SilentlyContinue).'(default)')"

# --- helpers -------------------------------------------------------------------------------
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=9222 --remote-allow-origins=*'
Remove-Item Env:GEDIT_PYTHON -ErrorAction SilentlyContinue

function Get-Gedit { @(Get-Process gedit-nc -ErrorAction SilentlyContinue) }
function Get-GeditWindows {
  $ids = [int[]]@(Get-Gedit | ForEach-Object Id)
  if ($ids.Count -eq 0) { return @() }
  # The single-instance plugin's own message window has no size; it is not a window to a user.
  @([Win]::Windows($ids) | Where-Object { $_.Width -gt 0 -and $_.Height -gt 0 -and $_.Class -notlike '*-sic' })
}
function Read-State { @(node (Join-Path $PSScriptRoot 'cdp.mjs') state) }
function Wait-Settled([int]$max = 60) {
  # Until the app is ready and two reads in a row agree (processes and tabs).
  $last = ''; $same = 0
  for ($i = 0; $i -lt $max; $i++) {
    Start-Sleep -Milliseconds 1500
    $state = (Read-State) -join ' || '
    $now = "$(@(Get-Gedit).Count) $state"
    if ($state -match '"ready":"1"' -and $now -eq $last) { $same++ } else { $same = 0 }
    if ($same -ge 2) { return }
    $last = $now
  }
  "PROBE (did not settle: $last)"
}
function Show($label) {
  $procs = @(Get-Gedit)
  $wins = @(Get-GeditWindows)
  $fg = [Win]::GetForegroundWindow()
  $desc = ($wins | ForEach-Object { "'$($_.Title)' minimised=$($_.Iconic) foreground=$($_.Handle -eq $fg)" }) -join '; '
  "PROBE [$label] processes=$($procs.Count) windows=$($wins.Count) {$desc}"
  foreach ($line in Read-State) { "PROBE [$label] page: $line" }
}
function Stop-App {
  Get-Gedit | Stop-Process -Force
  for ($i = 0; $i -lt 40 -and (@(Get-Gedit).Count -gt 0 -or @(Get-Process msedgewebview2 -ErrorAction SilentlyContinue | Where-Object { $_.Path }).Count -gt 0); $i++) { Start-Sleep -Milliseconds 250 }
}
function Reset-App {
  Stop-App
  for ($i = 0; $i -lt 10; $i++) {
    Remove-Item -Recurse -Force $appConfig, $appLocal -ErrorAction SilentlyContinue
    if (-not (Test-Path $appConfig) -and -not (Test-Path $appLocal)) { break }
    Start-Sleep -Milliseconds 500
  }
}
function Close-App {
  # The user's own close (WM_CLOSE on the window), so the session is written.
  foreach ($w in Get-GeditWindows) { [Win]::PostMessageW($w.Handle, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null }
  for ($i = 0; $i -lt 40 -and @(Get-Gedit).Count -gt 0; $i++) { Start-Sleep -Milliseconds 250 }
  "PROBE after WM_CLOSE processes=$(@(Get-Gedit).Count)"
}

$work = Join-Path $root 'work'
$a = Join-Path $work 'a.nc'; $b = Join-Path $work 'b.nc'; $c = Join-Path $work 'c.tap'; $d = Join-Path $work 'd.mpf'
$odd = Join-Path $root "M$([char]0x00FC)hle 1 (alt) & [neu] 100%\$([char]0x00D8) teil;2.nc"
foreach ($f in $a, $b, $c, $d, $odd) { New-Program $f }
$five = 1..5 | ForEach-Object { Join-Path $work "m$_.nc" }
$five | ForEach-Object { New-Program $_ }

# --- (c), (d): one double-click after the other --------------------------------------------
Reset-App
[Win]::DoubleClick($a); Wait-Settled; Show 'S1 closed, double-click a.nc'
"PROBE process command line: $((Get-CimInstance Win32_Process -Filter "Name='gedit-nc.exe'").CommandLine)"
[Win]::DoubleClick($b); Wait-Settled; Show 'S2 open, double-click b.nc'
[Win]::DoubleClick($a); Wait-Settled; Show 'S3 open, double-click a.nc again'
[Win]::DoubleClick($odd); Wait-Settled; Show 'S4 open, a path with umlaut, spaces, brackets, & % ;'

# another window in front, gEdit minimised: does a double-click bring gEdit back?
$other = Start-Process cmd.exe -ArgumentList '/k', 'title other-window' -PassThru
Start-Sleep 3
foreach ($w in Get-GeditWindows) { [Win]::ShowWindow($w.Handle, 6) | Out-Null }
Start-Sleep 2
Show 'S5 before: minimised, another window started'
[Win]::DoubleClick($c); Wait-Settled; Show 'S5 open and minimised, double-click c.tap'
[Win]::DoubleClick($exe); Start-Sleep 5; Show 'S6 open, gEdit started again with no file'
Stop-Process -Id $other.Id -Force -ErrorAction SilentlyContinue

Close-App
[Win]::DoubleClick($d); Wait-Settled; Show 'S7 closed after a normal quit, double-click d.mpf'

# --- several files at once -----------------------------------------------------------------
Reset-App
[Win]::DoubleClick($a); Wait-Settled
foreach ($f in $five) { [Win]::DoubleClick($f) }
Wait-Settled; Show 'M1 open, five double-clicks without a pause'
Reset-App
[Win]::DoubleClick($a); Wait-Settled
[Win]::Together($five); Wait-Settled; Show 'M2 open, five starts at the same moment'

# Explorer's own multi-selection: the shell's "open" verb on every item of a folder.
$multi = Join-Path $root 'multi'
1..5 | ForEach-Object { New-Program (Join-Path $multi "s$_.nc") }
$script = "`$s = New-Object -ComObject Shell.Application; `$items = `$s.NameSpace('$multi').Items(); 'items=' + `$items.Count; `$items.InvokeVerbEx('open'); Start-Sleep 15"
Reset-App
"PROBE shell multi-selection (closed): $(powershell.exe -NoProfile -STA -Command $script)"
Wait-Settled; Show 'M3 closed, shell open verb on five selected files'
Reset-App
[Win]::DoubleClick($a); Wait-Settled
"PROBE shell multi-selection (open): $(powershell.exe -NoProfile -STA -Command $script)"
Wait-Settled; Show 'M4 open, shell open verb on five selected files'

# Closed app, several starts at once, many times: how often is there a second window, or a lost file?
foreach ($mode in 'together', 'sequence') {
  foreach ($trial in 1..15) {
    Reset-App
    if ($mode -eq 'together') { [Win]::Together($five) } else { foreach ($f in $five) { [Win]::DoubleClick($f) } }
    Wait-Settled
    Start-Sleep 2
    $states = @(Read-State)
    $counts = ($states | ForEach-Object { ([regex]::Matches($_, '\\\\m\d\.nc')).Count }) -join '+'
    $untitled = ($states | ForEach-Object { ([regex]::Matches($_, '\(untitled\)')).Count }) -join '+'
    $status = ($states | ForEach-Object { if ($_ -match '"status":"([^"]*)"') { $Matches[1] } }) -join ' / '
    "PROBE race $mode trial=$trial processes=$(@(Get-Gedit).Count) windows=$(@(Get-GeditWindows).Count) m-tabs=$counts untitled=$untitled status=[$status]"
  }
}
# The same with twenty files at once (a multi-selection of a job folder).
$twenty = 1..20 | ForEach-Object { Join-Path $root "twenty\t$_.nc" }
$twenty | ForEach-Object { New-Program $_ }
foreach ($trial in 1..5) {
  Reset-App
  [Win]::Together($twenty); Wait-Settled; Start-Sleep 5
  $states = @(Read-State)
  $counts = ($states | ForEach-Object { ([regex]::Matches($_, '\\\\t\d+\.nc')).Count }) -join '+'
  "PROBE race twenty trial=$trial processes=$(@(Get-Gedit).Count) windows=$(@(Get-GeditWindows).Count) t-tabs=$counts"
}

# --- (e): subst and mapped drives as machine folders ----------------------------------------
Reset-App
$share = Join-Path $root 'share'; $net = Join-Path $root 'netshare'
$real = @{
  'subst-a' = "$share\drive-a\p1.nc"; 'subst-sub' = "$share\drive-a\sub\p5.nc"; 'real-b' = "$share\real-b\p2.nc"
  'map-c'   = "$net\map-c\p3.nc"; 'unc-d' = "$net\unc-d\p4.nc"
}
$real.Values | ForEach-Object { New-Program $_ }
subst S: $share
New-SmbShare -Name dnc -Path $net -FullAccess "$env:USERDOMAIN\$env:USERNAME" | Out-Null
net use Z: \\localhost\dnc
"PROBE subst: $(subst)"
"PROBE net use: $((net use) -join ' | ')"

$machines = @{
  '$version' = 1
  defaults   = @{}
  machines   = @(
    @{ id = 'by-subst'; name = 'Folder written S drive-a'; profile = 'fanuc-gcode'; params = @{}; folders = @(@{ path = 'S:\drive-a' }) },
    @{ id = 'by-real'; name = 'Folder written C real-b'; profile = 'fanuc-gcode'; params = @{}; folders = @(@{ path = "$share\real-b" }) },
    @{ id = 'by-mapped'; name = 'Folder written Z map-c'; profile = 'fanuc-gcode'; params = @{}; folders = @(@{ path = 'Z:\map-c' }) },
    @{ id = 'by-unc'; name = 'Folder written UNC unc-d'; profile = 'fanuc-gcode'; params = @{}; folders = @(@{ path = '\\localhost\dnc\unc-d' }) }
  )
} | ConvertTo-Json -Depth 6
function Reset-WithMachines {
  Reset-App
  New-Item -ItemType Directory -Force $appConfig | Out-Null
  [System.IO.File]::WriteAllText((Join-Path $appConfig 'machines.json'), $machines)
}
$opens = @(
  'S:\drive-a\p1.nc', "$share\drive-a\p1.nc", 's:\DRIVE-A\P1.NC', 'S:\drive-a\sub\p5.nc',
  "$share\real-b\p2.nc", 'S:\real-b\p2.nc',
  'Z:\map-c\p3.nc', '\\localhost\dnc\map-c\p3.nc', "$net\map-c\p3.nc",
  '\\localhost\dnc\unc-d\p4.nc', 'Z:\unc-d\p4.nc'
)
foreach ($path in $opens) {
  Reset-WithMachines
  [Win]::DoubleClick($path); Wait-Settled
  foreach ($line in Read-State) { "PROBE folder open=$path => $line" }
}
"--- one file by two spellings: one tab or two?"
foreach ($pair in @(
    @('S:\drive-a\p1.nc', "$share\drive-a\p1.nc"), @("$share\drive-a\p1.nc", 'S:\drive-a\p1.nc'),
    @('Z:\map-c\p3.nc', '\\localhost\dnc\map-c\p3.nc'), @('\\localhost\dnc\map-c\p3.nc', 'Z:\map-c\p3.nc'),
    @('Z:\map-c\p3.nc', "$net\map-c\p3.nc"))) {
  Reset-WithMachines
  [Win]::DoubleClick($pair[0]); Wait-Settled
  [Win]::DoubleClick($pair[1]); Wait-Settled
  foreach ($line in Read-State) { "PROBE twin first=$($pair[0]) second=$($pair[1]) => $line" }
}
Stop-App
net use Z: /delete /y
Remove-SmbShare -Name dnc -Force
subst S: /d

# --- (b), the app's own answer: no Python installed, only the Store alias on PATH ------------
Reset-App
$wa = Join-Path $env:LOCALAPPDATA 'Microsoft\WindowsApps'
if (-not (Test-Path (Join-Path $wa 'python.exe'))) {
  try { Add-AppxPackage -RegisterByFamilyName -MainPackage Microsoft.DesktopAppInstaller_8wekyb3d8bbwe -ErrorAction Stop } catch { "PROBE register App Installer failed: $($_.Exception.Message)" }
  Start-Sleep 5
}
"PROBE python alias present=$(Test-Path (Join-Path $wa 'python.exe'))"
$launcher = Join-Path $env:SystemRoot 'py.exe'
if (Test-Path $launcher) { Rename-Item $launcher 'py.exe.probe'; "PROBE py launcher moved aside" }
$saved = $env:PATH
$env:PATH = "$wa;$env:SystemRoot\System32;$env:SystemRoot"
[Win]::DoubleClick($exe)
$env:PATH = $saved
Wait-Settled
"PROBE gEdit python_check with no Python: $(node (Join-Path $PSScriptRoot 'cdp.mjs') python)"
Stop-App
exit 0
