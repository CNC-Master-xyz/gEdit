. (Join-Path $PSScriptRoot 'win-lib.ps1')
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

exit 0
