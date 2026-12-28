. (Join-Path $PSScriptRoot 'win-lib.ps1')
# --- (b), the app's own answer: no Python installed, only the Store alias on PATH ------------
Reset-App
$wa = Join-Path $env:LOCALAPPDATA 'Microsoft\WindowsApps'
if (-not (Test-Path (Join-Path $wa 'python.exe'))) {
  try { Add-AppxPackage -RegisterByFamilyName -MainPackage Microsoft.DesktopAppInstaller_8wekyb3d8bbwe -ErrorAction Stop } catch { "PROBE register App Installer failed: $($_.Exception.Message)" }
  Start-Sleep 5
}
"PROBE python alias present=$(Test-Path (Join-Path $wa 'python.exe'))"

function Invoke-Named($name) {
  foreach ($w in Get-GeditWindows) {
    $el = [System.Windows.Automation.AutomationElement]::FromHandle($w.Handle)
    $is = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, $name)
    $found = $el.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $is)
    if (-not $found) { "PROBE no element named $name"; continue }
    $patterns = $found.GetSupportedPatterns() | ForEach-Object { $_.ProgrammaticName }
    try { $found.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern).Select() }
    catch { try { $found.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke() } catch { "PROBE cannot press $name ($patterns)" } }
  }
}
function Read-PythonLines {
  foreach ($w in Get-GeditWindows) {
    $el = [System.Windows.Automation.AutomationElement]::FromHandle($w.Handle)
    $el.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition) |
      Where-Object { $_.Current.Name -match 'Python' -or $_.Current.HelpText -match 'Python' } |
      ForEach-Object { "name=[$($_.Current.Name)] tooltip=[$($_.Current.HelpText)]" }
  }
}
function Show-ScriptsRibbon($label) {
  [Win]::DoubleClick($exe); Wait-Settled; Start-Sleep 8
  Invoke-Named 'SCRIPTS'; Start-Sleep 4
  $lines = @(Read-PythonLines | Select-Object -Unique)
  "PROBE [$label] lines that name Python on the Scripts tab: $($lines.Count)"
  $lines | ForEach-Object { "PROBE [$label] $_" }
}
# control: the runner's own Python on PATH
Show-ScriptsRibbon 'with Python installed'
Reset-App
$launcher = Join-Path $env:SystemRoot 'py.exe'
if (Test-Path $launcher) { Rename-Item $launcher 'py.exe.probe'; "PROBE py launcher moved aside" }
$saved = $env:PATH
$env:PATH = "$wa;$env:SystemRoot\System32;$env:SystemRoot"
Show-ScriptsRibbon 'no Python, only the Store alias'
$env:PATH = $saved
Stop-App
exit 0
