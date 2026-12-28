#!/usr/bin/env bash
# Probe 5g-11 (f): what the .deb registers. Run again once item 5f-11 is merged.
set -u
deb="$1"
echo "PROBE deb: $(basename "$deb")"
dpkg-deb -f "$deb" Package Version Depends
echo "--- files of the package (without icons)"
dpkg-deb -c "$deb" | awk '{print $6}' | grep -v '/icons/' || true
echo "--- maintainer scripts"
dir="$(mktemp -d)"; dpkg-deb -e "$deb" "$dir"; ls "$dir"
package="$(dpkg-deb -f "$deb" Package)"
desktop_file="$(dpkg -L "$package" | grep '\.desktop$' | head -1)"
echo "--- $desktop_file"
cat "$desktop_file"
echo "PROBE MimeType line: $(grep '^MimeType=' "$desktop_file" || echo none)"
echo "PROBE Exec line: $(grep '^Exec=' "$desktop_file")"
echo "PROBE mime packages shipped: $(dpkg -L "$package" | grep -c '/mime/' )"
echo "--- what this system calls a file of each NC extension, and its default program"
work="$(mktemp -d)"
for ext in nc tap cnc eia ncc ptp min ssb mpf spf; do
  printf '%%\nO0001 (PROBE)\nG90 G54\nM30\n%%\n' >"$work/part.$ext"
  type="$(gio info -a standard::content-type "$work/part.$ext" | awk -F': ' '/content-type/{print $2}')"
  globs="$(grep -E ":\*\.$ext(:|\$)" /usr/share/mime/globs2 | cut -d: -f2 | tr '\n' ' ')"
  echo "PROBE .$ext type=$type shared-mime-info-glob=[${globs}] default=[$(xdg-mime query default "$type" 2>/dev/null)]"
done
echo "--- who claims the type"
echo "PROBE xdg default text/x-nc-program=$(xdg-mime query default text/x-nc-program)"
echo "PROBE gio mime text/x-nc-program: $(gio mime text/x-nc-program | tr '\n' ' ')"
echo "PROBE gio mime text/plain names gEdit: $(gio mime text/plain | grep -ci gedit.desktop)  (the file is $(basename "$desktop_file"))"
printf 'CDF\001\000\000\000\000' >"$work/data.nc"
echo "PROBE a netCDF classic file named data.nc: type=$(gio info -a standard::content-type "$work/data.nc" | awk -F': ' '/content-type/{print $2}')"
bundle="$(cd "$(dirname "$deb")/.." && pwd)"
rpm_file="$(ls "$bundle"/rpm/*.rpm 2>/dev/null | head -1)"
echo "--- rpm ${rpm_file:-none}"
if [ -n "$rpm_file" ]; then
  rpm -qlp "$rpm_file" 2>/dev/null | grep -v '/icons/' || true
  echo "PROBE rpm scripts: $(rpm -qp --scripts "$rpm_file" 2>/dev/null | tr '\n' ' ' | cut -c1-200)"
  x="$(mktemp -d)"; (cd "$x" && rpm2cpio "$rpm_file" | cpio -idm --quiet)
  grep -E '^(Exec|MimeType|Categories)=' "$x"/usr/share/applications/*.desktop | sed 's|.*/|PROBE rpm |'
  echo "PROBE rpm mime file same as the source: $(cmp -s "$x/usr/share/mime/packages/com.pburg.gedit.xml" src-tauri/linux/com.pburg.gedit.xml && echo yes || echo no)"
fi
appimage="$(ls "$bundle"/appimage/*.AppImage 2>/dev/null | head -1)"
echo "--- AppImage ${appimage:-none}"
if [ -n "$appimage" ]; then
  x="$(mktemp -d)"; (cd "$x" && "$appimage" --appimage-extract >/dev/null)
  for f in "$x"/squashfs-root/*.desktop "$x"/squashfs-root/usr/share/applications/*.desktop; do
    [ -e "$f" ] && { echo "PROBE AppImage desktop ${f#"$x"/}"; grep -E '^(Exec|MimeType|Categories)=' "$f" | sed 's/^/PROBE AppImage /'; }
  done
  echo "PROBE AppImage mime file same as the source: $(cmp -s "$x/squashfs-root/usr/share/mime/packages/com.pburg.gedit.xml" src-tauri/linux/com.pburg.gedit.xml && echo yes || echo no)"
fi
exit 0

