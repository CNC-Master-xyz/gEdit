. (Join-Path $PSScriptRoot 'win-lib.ps1')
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
