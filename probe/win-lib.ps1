# Shared by the Windows probe steps. Every evidence line starts with PROBE.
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

$installDir = Join-Path $env:LOCALAPPDATA 'gEdit'
$exe = Join-Path $installDir 'gedit.exe'

function Install-Gedit {
# --- install -------------------------------------------------------------------------------
$setup = Get-ChildItem (Join-Path $env:GITHUB_WORKSPACE 'src-tauri\target\release\bundle\nsis\*.exe') | Select-Object -First 1
"PROBE installer: $($setup.Name)"
$p = Start-Process $setup.FullName -ArgumentList '/S' -PassThru -Wait
"PROBE silent install exit=$($p.ExitCode)"
$uninstall = Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*', 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*' -ErrorAction SilentlyContinue | Where-Object DisplayName -eq 'gEdit'
$script:installDir = ($uninstall.InstallLocation | Select-Object -First 1).Trim('"')
$script:exe = Join-Path $installDir 'gedit.exe'
"PROBE installed: $exe present=$(Test-Path $exe) hive=$($uninstall.PSPath -replace '.*::','')"

"--- registry"
foreach ($ext in 'nc', 'tap', 'cnc', 'eia', 'ncc', 'ptp', 'min', 'ssb', 'mpf', 'spf', 'txt', 'h') {
  $cu = (Get-ItemProperty "Registry::HKEY_CURRENT_USER\Software\Classes\.$ext" -ErrorAction SilentlyContinue).'(default)'
  $lm = (Get-ItemProperty "Registry::HKEY_LOCAL_MACHINE\Software\Classes\.$ext" -ErrorAction SilentlyContinue).'(default)'
  "PROBE assoc .$ext HKCU=[$cu] HKLM=[$lm]"
}
"PROBE open command of 'NC program': $((Get-ItemProperty 'Registry::HKEY_CURRENT_USER\Software\Classes\NC program\shell\open\command' -ErrorAction SilentlyContinue).'(default)')"

}

# --- helpers -------------------------------------------------------------------------------
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=9222 --remote-allow-origins=*'
Remove-Item Env:GEDIT_PYTHON -ErrorAction SilentlyContinue
$policy = 'HKCU:\Software\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments'
New-Item -Path $policy -Force | Out-Null
Set-ItemProperty -Path $policy -Name 'gedit.exe' -Value $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS

function Get-Gedit { @(Get-Process gedit -ErrorAction SilentlyContinue) }
function Get-GeditWindows {
  $ids = [int[]]@(Get-Gedit | ForEach-Object Id)
  if ($ids.Count -eq 0) { return @() }
  # The single-instance plugin's own message window has no size; it is not a window to a user.
  @([Win]::Windows($ids) | Where-Object { $_.Width -gt 0 -and $_.Height -gt 0 -and $_.Class -notlike '*-sic' })
}
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$script:devtools = $null
function Read-UiaState {
  $everything = [System.Windows.Automation.Condition]::TrueCondition
  foreach ($w in Get-GeditWindows) {
    try {
      $el = [System.Windows.Automation.AutomationElement]::FromHandle($w.Handle)
      $ready = '0'; $tabs = @(); $notes = @(); $machine = $null
      foreach ($e in $el.FindAll([System.Windows.Automation.TreeScope]::Descendants, $everything)) {
        $c = $e.Current
        $type = $c.ControlType.ProgrammaticName -replace '^ControlType\.', ''
        if ($type -eq 'TabItem') {
          $ready = '1'
          if ($c.Name -like '* Close') {
            $mark = ''
            try { if ($e.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern).Current.IsSelected) { $mark = '*' } } catch {}
            $shown = if ($c.HelpText) { $c.HelpText } else { $c.Name -replace ' Close$', '' }
            $tabs += "$mark$shown"
          }
        } elseif ($c.Name -match 'system asked|was skipped|were skipped|not opened|Python|^Opened ') {
          $notes += $c.Name
        }
        if ($type -eq 'Button' -and ($c.HelpText -match 'achine' -or $c.Name -match '^Folder written')) {
          $folderLine = (($c.HelpText -split "`n") | Where-Object { $_ -match 'folder' }) -join ' / '
          $machine = @{ text = $c.Name; folderLine = $folderLine }
        }
      }
      @{ ready = $ready; tabs = $tabs; machine = $machine; notes = @($notes | Select-Object -Unique -First 4) } | ConvertTo-Json -Compress -Depth 4
    } catch { "uia failed: $($_.Exception.Message)" }
  }
}
function Read-State {
  if ($script:devtools -ne $false) {
    $lines = @(node (Join-Path $PSScriptRoot 'cdp.mjs') state)
    if (($lines -join '') -notmatch '^cdp:|no page target') { $script:devtools = $true; return $lines }
    # Once the window is up and DevTools still does not answer, stop asking it.
    if ($script:devtools -eq $null -and @(Get-GeditWindows).Count -gt 0) {
      $script:misses++
      if ($script:misses -ge 6) { $script:devtools = $false; 'PROBE DevTools port does not answer; reading the windows with UI Automation' | Write-Host }
    }
  }
  @(Read-UiaState)
}
$script:misses = 0
function Wait-Settled([int]$max = 60) {
  # Until the app is ready and two reads in a row agree (processes and tabs).
  $last = ''; $same = 0; $mute = 0
  for ($i = 0; $i -lt $max; $i++) {
    Start-Sleep -Milliseconds 1500
    $state = (Read-State) -join ' || '
    if (@(Get-Gedit).Count -eq 0) { $mute++ } else { $mute = 0 }
    if ($mute -ge 8) { "PROBE (no gEdit process after $mute tries)"; return }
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
  "PROBE [$label] $(Read-Session)"
}
function Stop-App {
  Get-Gedit | Stop-Process -Force
  for ($i = 0; $i -lt 40 -and @(Get-Gedit).Count -gt 0; $i++) { Start-Sleep -Milliseconds 250 }
  Start-Sleep -Milliseconds 750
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


# Tabs from two more places, so that no single way of looking decides an answer:
# the session list gEdit writes (%APPDATA%) and the UI Automation tree of each window.
function Read-Session {
  try {
    $s = (Get-Content (Join-Path $appConfig 'state.json') -Raw -Encoding utf8 -ErrorAction Stop | ConvertFrom-Json).session
    "session=[$($s.paths -join ' | ')] active=$($s.active)"
  } catch { 'session=none' }
}
$work = Join-Path $root 'work'
$a = Join-Path $work 'a.nc'; $b = Join-Path $work 'b.nc'; $c = Join-Path $work 'c.tap'; $d = Join-Path $work 'd.mpf'
$odd = Join-Path $root "M$([char]0x00FC)hle 1 (alt) & [neu] 100%\$([char]0x00D8) teil;2.nc"
foreach ($f in $a, $b, $c, $d, $odd) { New-Program $f }
$five = 1..5 | ForEach-Object { Join-Path $work "m$_.nc" }
$five | ForEach-Object { New-Program $_ }

