#!/usr/bin/env bash
# Probe 5g-11 (d) on Linux: open requests with gEdit closed and open. Runs inside
# `xvfb-run dbus-run-session`. Every evidence line starts with PROBE.
set -u
here="$(cd "$(dirname "$0")" && pwd)"
export NO_AT_BRIDGE=0 GTK_MODULES=gail:atk-bridge LIBGL_ALWAYS_SOFTWARE=1 LANG=C.UTF-8
openbox >/dev/null 2>&1 &
/usr/libexec/at-spi-bus-launcher --launch-immediately >/dev/null 2>&1 &
sleep 2
gsettings set org.gnome.desktop.interface toolkit-accessibility true 2>/dev/null || true

desktop_file="$(dpkg -L "$PACKAGE" | grep '\.desktop$' | head -1)"
desktop_id="$(basename "$desktop_file" .desktop)"
work="$HOME/gedit-probe"; log="$work/app.log"
data="$HOME/.local/share/com.pburg.gedit"; config="$HOME/.config/com.pburg.gedit"
mkdir -p "$work"; : >"$log"
program=$'%\nO0001 (PROBE)\nG90 G54 G17\nT1 M6\nG0 X0 Y0\nG43 H1 Z5.\nM30\n%\n'
new() { mkdir -p "$(dirname "$1")"; printf '%s' "$program" >"$1"; }
odd="$work/Mühle 1 (alt) & [neu] 100%/Ø teil;2 #3.nc"
for f in "$work"/{a.nc,b.nc,c.tap,d.mpf,e.nc,f.nc,g.nc} "$odd" "$work"/m{1..5}.nc "$work"/t{1..20}.nc; do new "$f"; done

pids() { pgrep -x gedit-nc | tr '\n' ' '; }
windows() {
  local list=""
  for pid in $(pids); do list+="$(wmctrl -lp 2>/dev/null | awk -v p="$pid" '$3 == p' | sed 's/^/ /')"$'\n'; done
  printf '%s' "$list" | grep -v '^$'
}
page() { python3 "$here/atspi_tabs.py" 2>&1 | tail -1; }
session_tabs() {
  python3 - "$data/state.json" <<'EOF'
import json, sys
try:
    s = json.load(open(sys.argv[1], encoding="utf-8")).get("session", {})
    print("session paths=%s active=%s" % ([p.replace(__import__("os").path.expanduser("~"), "~") for p in s.get("paths", [])], s.get("active")))
except Exception as error:
    print("no session list (%s)" % type(error).__name__)
EOF
}
settle() { sleep "${1:-6}"; }
show() {
  local active; active="$(xdotool getactivewindow 2>/dev/null)"
  echo "PROBE [$1] processes=$(pgrep -cx gedit-nc) windows=$(windows | grep -c .) title='$(windows | head -1 | cut -c30- )' active_window_is_gedit=$([ -n "$active" ] && [ "$(pgrep -x gedit-nc | grep -cx "$(xdotool getwindowpid "$active" 2>/dev/null)")" -gt 0 ] && echo yes || echo no) state=$([ -n "$active" ] && xprop -id "$active" _NET_WM_STATE | sed 's/.*= *//')"
  echo "PROBE [$1] page: $(page)"
  echo "PROBE [$1] $(session_tabs)"
}
stop_app() { pkill -x gedit-nc; for _ in $(seq 40); do pgrep -x gedit-nc >/dev/null || break; sleep 0.25; done; pkill -9 -x gedit-nc; sleep 0.5; }
reset_app() { stop_app; rm -rf "$data" "$config" "$HOME/.cache/com.pburg.gedit"; }
close_app() {
  for id in $(windows | awk '{print $1}'); do wmctrl -ic "$id"; done
  for _ in $(seq 40); do pgrep -x gedit-nc >/dev/null || break; sleep 0.25; done
  echo "PROBE after a window close processes=$(pgrep -cx gedit-nc)"
}
open() { gio launch "$desktop_file" "$@" >>"$log" 2>&1 & }

echo "PROBE desktop file $desktop_file (id $desktop_id)"
echo "PROBE session bus: ${DBUS_SESSION_BUS_ADDRESS:-none}"

echo "--- xdg-open inside a desktop session (XDG_CURRENT_DESKTOP=GNOME: it hands the file to gio)"
reset_app
XDG_CURRENT_DESKTOP=GNOME xdg-open "$work/a.nc" >>"$log" 2>&1 & settle 14; show "G1 closed, GNOME xdg-open a.nc"
XDG_CURRENT_DESKTOP=GNOME xdg-open "$work/c.tap" >>"$log" 2>&1 & settle; show "G2 open, GNOME xdg-open c.tap"
XDG_CURRENT_DESKTOP=GNOME xdg-open "$odd" >>"$log" 2>&1 & settle; show "G3 open, GNOME xdg-open, the odd path"
echo "PROBE without a desktop: xdg-mime says $(xdg-mime query filetype "$work/a.nc"), file says $(file --brief --mime-type "$work/a.nc"), default of text/plain=$(xdg-mime query default text/plain)"

reset_app; open "$work/a.nc"; settle 12; show "L1 closed, gio launch of the .desktop file with a.nc"
echo "PROBE command line: $(tr '\0' ' ' </proc/$(pgrep -x gedit-nc | head -1)/cmdline)"
open "$work/b.nc"; settle; show "L2 open, gio launch b.nc"
open "$work/b.nc"; settle; show "L3 open, b.nc again"
gtk-launch "$desktop_id" "$odd" >>"$log" 2>&1 & settle; show "L4 open, gtk-launch, path with umlaut, spaces, brackets, & % ; #"
xterm -T other-window >/dev/null 2>&1 & other=$!; sleep 2
for id in $(windows | awk '{print $1}'); do xdotool windowminimize "$id"; done; sleep 2
show "L5 before: minimised, another window started"
open "$work/c.tap"; settle; show "L5 open and minimised, gio launch c.tap"
(cd "$work" && gedit-nc d.mpf >>"$log" 2>&1 &) ; settle; show "L6 open, terminal: gedit-nc d.mpf (relative name)"
gedit-nc >>"$log" 2>&1 & settle; show "L7 open, started again with no file"
gedit-nc "file://$work/e.nc" >>"$log" 2>&1 & settle; show "L8 open, gedit-nc file:// URI of e.nc"
kill $other 2>/dev/null

close_app
open "$work/f.nc"; settle 12; show "L9 closed after a normal close, gio launch f.nc"

echo "--- the association the package registers"
reset_app
echo "PROBE type of a.nc: xdg-mime=$(xdg-mime query filetype "$work/a.nc") gio=$(gio info -a standard::content-type "$work/a.nc" | awk -F': ' '/content-type/{print $2}') default=$(xdg-mime query default text/x-nc-program)"
xdg-open "$work/a.nc" >>"$log" 2>&1 & settle 12; show "S1 closed, xdg-open a.nc"
gio open "$work/b.nc" >>"$log" 2>&1 & settle; show "S2 open, gio open b.nc"
xdg-open "$work/c.tap" >>"$log" 2>&1 & settle; show "S3 open, xdg-open c.tap"
gio open "$work/d.mpf" >>"$log" 2>&1 & settle; show "S4 open, gio open d.mpf"
gio open "$odd" >>"$log" 2>&1 & settle; show "S5 open, gio open, path with umlaut, spaces, brackets, & % ; #"
reset_app
gio open "$work/e.nc" >>"$log" 2>&1 & settle 12; show "S6 closed, gio open e.nc"
reset_app
xdg-open "$odd" >>"$log" 2>&1 & settle 12; show "S7 closed, xdg-open, the odd path"

echo "--- several files"
reset_app; open "$work/a.nc"; settle 12
open "$work"/m{1..5}.nc; settle 8; show "M1 open, one gio launch with five files"
reset_app; open "$work"/m{1..5}.nc; settle 14; show "M2 closed, one gio launch with five files"

for trial in $(seq 1 15); do
  reset_app
  for i in 1 2 3 4 5; do gedit-nc "$work/m$i.nc" >>"$log" 2>&1 & done
  settle 12
  echo "PROBE race trial=$trial processes=$(pgrep -cx gedit-nc) windows=$(windows | grep -c .) m-tabs=$(page | grep -o 'm[0-9]\.nc' | wc -l) $(session_tabs)"
done
for trial in $(seq 1 5); do
  reset_app
  for i in $(seq 1 20); do gedit-nc "$work/t$i.nc" >>"$log" 2>&1 & done
  settle 20
  echo "PROBE race twenty trial=$trial processes=$(pgrep -cx gedit-nc) windows=$(windows | grep -c .) t-tabs=$(page | grep -oE 't[0-9]+\.nc' | wc -l)"
done

echo "--- without a session bus"
reset_app
env -u DBUS_SESSION_BUS_ADDRESS XDG_RUNTIME_DIR=/nonexistent gedit-nc "$work/a.nc" >>"$log" 2>&1 & settle 12
env -u DBUS_SESSION_BUS_ADDRESS XDG_RUNTIME_DIR=/nonexistent gedit-nc "$work/b.nc" >>"$log" 2>&1 & settle 10
echo "PROBE no session bus, two starts: processes=$(pgrep -cx gedit-nc) windows=$(windows | grep -c .)"
stop_app

echo "--- the app's own output"
grep -v -E 'Gtk-WARNING|dbind-WARNING|^$' "$log" | sort | uniq -c | sort -rn | head -40
echo "PROBE panics in the app output: $(grep -c -i panic "$log")"
exit 0
