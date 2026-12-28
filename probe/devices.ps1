# Probe 5g-10 (a): are COM0 and LPT0 devices? cmd, ntdll's own test, GetFullPathNameW, Rust std.
$ErrorActionPreference = 'Continue'
$os = Get-CimInstance Win32_OperatingSystem
"OS: $($os.Caption) version $($os.Version) build $($os.BuildNumber) producttype=$($os.ProductType) image=$env:ImageOS $env:ImageVersion"

Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class Dev {
  [DllImport("ntdll.dll", CharSet=CharSet.Unicode)] public static extern uint RtlIsDosDeviceName_U(string name);
}
"@

$names = @('NUL', 'CON', 'AUX', 'PRN', 'COM0', 'COM1', 'COM9', 'COM10', 'LPT0', 'LPT1', 'LPT9', 'CTRLOK')
$root = Join-Path $env:RUNNER_TEMP 'dev'
New-Item -ItemType Directory -Force $root | Out-Null

"--- ntdll RtlIsDosDeviceName_U (0 = not a DOS device name) and GetFullPathNameW"
foreach ($n in $names) {
  foreach ($ext in '', '.txt', '.nc') {
    $name = "$n$ext"
    $rtl = [Dev]::RtlIsDosDeviceName_U($name)
    Push-Location $root
    [Environment]::CurrentDirectory = $root
    $full = [System.IO.Path]::GetFullPath($name)
    Pop-Location
    "NTDLL {0,-12} RtlIsDosDeviceName_U={1,-8} fullpath={2}" -f $name, $rtl, $full
  }
}

"--- cmd: echo hi>NAME in an empty folder"
$i = 0
foreach ($n in $names) {
  foreach ($ext in '', '.txt', '.nc') {
    $name = "$n$ext"
    $i++
    $dir = Join-Path $root "c$i"
    New-Item -ItemType Directory -Force $dir | Out-Null
    $bat = Join-Path $root "c$i.cmd"
    Set-Content -Path $bat -Encoding ascii -Value @("@echo off", "cd /d `"$dir`"", "echo hi>$name", "echo errorlevel=%errorlevel%")
    $out = Join-Path $root "c$i.out"; $err = Join-Path $root "c$i.err"
    $p = Start-Process cmd.exe -ArgumentList '/d', '/c', "`"$bat`"" -PassThru -NoNewWindow -RedirectStandardOutput $out -RedirectStandardError $err
    if (-not $p.WaitForExit(10000)) { $p.Kill(); $status = 'BLOCKED (killed after 10 s)' } else { $status = 'exited' }
    $listed = [System.IO.Directory]::GetFileSystemEntries("\\?\$dir") | ForEach-Object { Split-Path $_ -Leaf }
    $text = ((Get-Content $out, $err -ErrorAction SilentlyContinue) -join ' | ')
    "CMD  {0,-12} {1} output=[{2}] folder_now=[{3}]" -f $name, $status, $text, ($listed -join ',')
  }
}

"--- Rust std"
rustc --version
$exe = Join-Path $root 'devices.exe'
rustc --edition 2021 -o $exe (Join-Path $PSScriptRoot 'devices.rs')
foreach ($n in $names) {
  foreach ($ext in '', '.txt', '.nc') {
    foreach ($kind in 'relative', 'absolute') {
      $name = "$n$ext"
      $i++
      $dir = Join-Path $root "r$i"
      New-Item -ItemType Directory -Force $dir | Out-Null
      $out = Join-Path $root "r$i.out"; $err = Join-Path $root "r$i.err"
      $p = Start-Process $exe -ArgumentList "`"$dir`"", $name, $kind -PassThru -NoNewWindow -RedirectStandardOutput $out -RedirectStandardError $err
      if (-not $p.WaitForExit(10000)) { $p.Kill(); "RUST $kind $name BLOCKED (killed after 10 s)" }
      Get-Content $out, $err -ErrorAction SilentlyContinue
    }
  }
}
exit 0
