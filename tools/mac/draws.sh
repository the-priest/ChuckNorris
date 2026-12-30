#!/bin/bash
# tools/mac/draws.sh <Chuck.app>: how his window looks with each way GTK has to draw it, as small pictures in the log.
c="$1/Contents/MacOS/chuck"; export HOME="$(mktemp -d)"
sysctl -n machdep.cpu.brand_string; system_profiler SPDisplaysDataType | grep -E "Chipset|Metal|Vendor" || true
for r in default cairo gl vulkan; do
  [ $r = default ] && unset GSK_RENDERER || export GSK_RENDERER=$r
  GDK_DEBUG=opengl GSK_DEBUG=renderer "$c" > said 2>&1 & p=$!
  sleep 12
  id="$("$c" mac-windows | awk '/Chuck/ {print $1; exit}')"
  osascript -e "tell application \"System Events\" to set frontmost of (first process whose unix id is $id) to true" 2>/dev/null || true
  sleep 2; screencapture -x d.png; sips -Z 900 -s format jpeg -s formatOptions 45 d.png --out d.jpg >/dev/null 2>&1
  echo "HOW $r"; head -c 1800 said; echo; echo "PICTURE $r"; base64 -b 180 -i d.jpg; echo "PICTURE END"
  kill $p; wait $p 2>/dev/null
done
exit 0
