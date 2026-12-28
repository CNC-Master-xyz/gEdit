. (Join-Path $PSScriptRoot 'win-lib.ps1')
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

exit 0
