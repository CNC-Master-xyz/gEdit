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
