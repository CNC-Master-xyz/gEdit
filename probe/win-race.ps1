. (Join-Path $PSScriptRoot 'win-lib.ps1')
Reset-App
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
    $kept = ([regex]::Matches((Read-Session), '\\m\d\.nc')).Count
    "PROBE race $mode trial=$trial processes=$(@(Get-Gedit).Count) windows=$(@(Get-GeditWindows).Count) m-tabs=$counts session-m=$kept untitled=$untitled status=[$status]"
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

exit 0
