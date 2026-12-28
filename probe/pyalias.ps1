# Probe 5g-10 (b): the Microsoft Store `python` alias: exit code 9009 and "Python was not found"?
$ErrorActionPreference = 'Continue'
$os = Get-CimInstance Win32_OperatingSystem
"OS: $($os.Caption) version $($os.Version) build $($os.BuildNumber) producttype=$($os.ProductType) image=$env:ImageOS $env:ImageVersion"
$wa = Join-Path $env:LOCALAPPDATA 'Microsoft\WindowsApps'

function Show-Aliases {
  "--- $wa"
  Get-ChildItem $wa -Force -ErrorAction SilentlyContinue | ForEach-Object { "ALIASDIR {0,-40} length={1} attributes={2}" -f $_.Name, $_.Length, $_.Attributes }
}

"--- where python / python3 / py (as the runner is)"
where.exe python python3 py 2>&1
"--- App Installer package"
Get-AppxPackage -Name Microsoft.DesktopAppInstaller | ForEach-Object { "APPX $($_.PackageFullName) at $($_.InstallLocation)" }
Show-Aliases

function Run-Alias($label) {
  foreach ($exe in 'python.exe', 'python3.exe') {
    $alias = Join-Path $wa $exe
    if (-not (Test-Path $alias)) { "ALIAS[$label] $exe not present"; continue }
    fsutil reparsepoint query $alias 2>&1 | Select-Object -First 4 | ForEach-Object { "ALIAS[$label] $exe reparse: $_" }
  }
  # As a Command Prompt would: the alias folder and System32 only on PATH (no real Python).
  foreach ($line in 'python --version', 'python -c "print(1)"', 'python3 --version') {
    $bat = Join-Path $env:RUNNER_TEMP 'py.cmd'
    Set-Content -Path $bat -Encoding ascii -Value @("@echo off", "set `"PATH=$wa;%SystemRoot%\System32;%SystemRoot%`"", $line, "echo errorlevel=%errorlevel%")
    $out = Join-Path $env:RUNNER_TEMP 'py.out'; $err = Join-Path $env:RUNNER_TEMP 'py.err'
    $p = Start-Process cmd.exe -ArgumentList '/d', '/c', "`"$bat`"" -PassThru -NoNewWindow -RedirectStandardOutput $out -RedirectStandardError $err
    if (-not $p.WaitForExit(30000)) { $p.Kill(); "ALIAS[$label] $line BLOCKED" }
    "ALIAS[$label] cmd `"$line`" stdout=[{0}] stderr=[{1}]" -f ((Get-Content $out -ErrorAction SilentlyContinue) -join ' | '), ((Get-Content $err -ErrorAction SilentlyContinue) -join ' | ')
  }
}

Run-Alias 'as-is'

if (-not (Test-Path (Join-Path $wa 'python.exe'))) {
  "--- no alias for this user: registering the App Installer package for the user"
  try { Add-AppxPackage -RegisterByFamilyName -MainPackage Microsoft.DesktopAppInstaller_8wekyb3d8bbwe -ErrorAction Stop; "registered" } catch { "register failed: $($_.Exception.Message)" }
  Start-Sleep 5
  Show-Aliases
  Run-Alias 'after-register'
}

"--- the redirector run by its package path, if it is there"
Get-AppxPackage -Name Microsoft.DesktopAppInstaller | ForEach-Object {
  $r = Join-Path $_.InstallLocation 'AppInstallerPythonRedirector.exe'
  "REDIRECTOR $r present=$(Test-Path $r)"
  if (Test-Path $r) {
    try {
      $out = Join-Path $env:RUNNER_TEMP 'r.out'; $err = Join-Path $env:RUNNER_TEMP 'r.err'
      $p = Start-Process $r -ArgumentList '--version' -PassThru -NoNewWindow -RedirectStandardOutput $out -RedirectStandardError $err -ErrorAction Stop
      $null = $p.Handle
      if (-not $p.WaitForExit(30000)) { $p.Kill(); "REDIRECTOR blocked" }
      "REDIRECTOR exit=$($p.ExitCode) stdout=[$((Get-Content $out) -join ' | ')] stderr=[$((Get-Content $err) -join ' | ')]"
    } catch { "REDIRECTOR could not be started: $($_.Exception.Message)" }
  }
}

"--- Rust std: Command::new(`"python`") with only the alias folder and System32 (gEdit's fallback name)"
$exe = Join-Path $env:RUNNER_TEMP 'pyrun.exe'
rustc --edition 2021 -o $exe (Join-Path $PSScriptRoot 'pyrun.rs')
$saved = $env:PATH
$env:PATH = "$wa;$env:SystemRoot\System32;$env:SystemRoot"
& $exe (Join-Path $wa 'python.exe')
$env:PATH = $saved
"py launcher: C:\Windows\py.exe present=$(Test-Path $env:SystemRoot\py.exe)"
exit 0
