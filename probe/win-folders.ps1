. (Join-Path $PSScriptRoot 'win-lib.ps1')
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
  "PROBE folder open=$path => $(Read-Session)"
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
  "PROBE twin first=$($pair[0]) second=$($pair[1]) => $(Read-Session)"
}
Stop-App
net use Z: /delete /y
Remove-SmbShare -Name dnc -Force
subst S: /d

exit 0
