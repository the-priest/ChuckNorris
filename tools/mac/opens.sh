#!/bin/bash
# tools/mac/opens.sh <chuck-app-on-mac-….tar.gz>: is that an app that opens on this Mac, with a window that says something?
# What is seen of it goes to seen/.
set -euo pipefail
mkdir -p seen; dir="$(mktemp -d)"; tar -xzf "$1" -C "$dir"
c="$dir/Chuck.app/Contents/MacOS/chuck"
export HOME="$dir/home"; mkdir -p "$HOME"
codesign --verify --deep "$dir/Chuck.app"
"$c" version
"$c" > seen/said.txt 2>&1 & p=$!
for i in $(seq 1 40); do
  sleep 1
  kill -0 $p 2>/dev/null || { echo "it ended by itself:"; cat seen/said.txt; exit 1; }
  n="$("$c" mac-windows 2>/dev/null | grep -c "Chuck" || true)"
  [ "$n" -gt 0 ] && break
done
sleep 4
screencapture -x seen/desktop.png || true
"$c" mac-windows | tee seen/windows.txt
kill $p; wait $p 2>/dev/null || true
# (and into the log, for whoever can't get at the pictures)
sips -Z "${WIDE:-1100}" -s format jpeg -s formatOptions 55 seen/desktop.png --out seen/desktop.jpg >/dev/null 2>&1 && { echo "PICTURE desktop"; base64 -b 180 -i seen/desktop.jpg; echo "PICTURE END"; } || true
cat seen/said.txt
[ "$n" -gt 0 ] || { echo "no window of Chuck's came"; exit 1; }
if grep -E "CRITICAL|Library not loaded|couldn't|panicked" seen/said.txt; then echo "it complains"; exit 1; fi
echo "Chuck's window is open on $(sw_vers -productName) $(sw_vers -productVersion), $(uname -m)"
