# Probe 5g-10, for 5f-10: which entries of a searched folder Find in Folder reads, on real Windows.
$ErrorActionPreference = 'Stop'
$base = 'C:\gedit-probe-reparse'   # RUNNER_TEMP is on D:, which cannot compress
$searched = Join-Path $base 'searched'; $outside = Join-Path $base 'outside'
New-Item -ItemType Directory -Force $searched, "$searched\sub", $outside | Out-Null
Set-Content "$searched\plain.nc" 'G0 (PLAIN)'
Set-Content "$searched\sub\below.nc" 'G0 (BELOW)'
Set-Content "$outside\outside.nc" 'G0 (OUTSIDE)'
cmd /c mklink /J "$searched\junction" "$outside"
cmd /c mklink /D "$searched\dirlink" "$outside"
cmd /c mklink "$searched\filelink.nc" "$outside\outside.nc"
cmd /c mklink /J "$searched\sub\loop" "$searched"
# compressed by the system (IO_REPARSE_TAG_WOF, a reparse point that is no link)
Set-Content "$searched\wof.nc" (('G1 X10.000 Y20.000 F100 (WOF)') * 4000)
compact /c /exe:xpress4k "$searched\wof.nc"
# marked as not on this computer
Set-Content "$searched\offline.nc" 'G0 (OFFLINE)'
attrib +O "$searched\offline.nc"
foreach ($f in 'junction', 'dirlink', 'filelink.nc', 'wof.nc', 'offline.nc') {
  $item = Get-Item -Force "$searched\$f"
  Write-Host "PROBE $f attributes=$($item.Attributes) linktype=$($item.LinkType)"
  $query = (fsutil reparsepoint query "$searched\$f" 2>&1 | Select-Object -First 2) -join ' | '
  Write-Host "PROBE $f reparse query: $query"
}
Write-Host "PROBE compact says: $((compact /exe "$searched\wof.nc" | Select-String 'wof.nc|compressed') -join ' | ')"
$global:LASTEXITCODE = 0
New-Item -ItemType Directory -Force build | Out-Null
Set-Content build/index.html '<!doctype html>'
$env:GEDIT_PROBE_DIR = $searched
Set-Location src-tauri
cargo test --locked probe_reparse -- --nocapture
exit $LASTEXITCODE
