# What can this runner see of the running app? Install, open one file, print everything once.
. (Join-Path $PSScriptRoot 'win-lib.ps1')
Install-Gedit
$a = Join-Path $root 'work\a.nc'; New-Program $a
[Win]::DoubleClick($a)
Start-Sleep 25
"PROBE processes named gedit*: $((Get-Process gedit* -ErrorAction SilentlyContinue | ForEach-Object { "$($_.Name)#$($_.Id)" }) -join ' ')"
Get-CimInstance Win32_Process -Filter "Name='gedit.exe' or Name='msedgewebview2.exe'" | ForEach-Object {
  $line = [string]$_.CommandLine
  if ($_.Name -eq 'gedit.exe' -or $line -notmatch '--type=') { "PROBE cmdline pid=$($_.ProcessId) parent=$($_.ParentProcessId): $line" }
}
"PROBE listening on 9222: $((netstat -ano | Select-String ':9222') -join ' | ')"
"PROBE curl json/list: $((curl.exe -s -m 5 http://127.0.0.1:9222/json/list) -join ' ')"
"PROBE curl localhost: $((curl.exe -s -m 5 http://localhost:9222/json/version) -join ' ')"
foreach ($w in Get-GeditWindows) { "PROBE window '$($w.Title)' class=$($w.Class) $($w.Width)x$($w.Height)" }
"PROBE page: $((Read-State) -join ' || ')"
"PROBE uia: $((Read-UiaState) -join ' || ')"
"PROBE $(Read-Session)"
Stop-App
exit 0
