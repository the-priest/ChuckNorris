#!/bin/bash
# tools/mac/pictures.sh <the example `shot`> <what…>: his window with something in it, as macOS shows it, into the log.
shot="$1"; shift
for what in "$@"; do
  CHUCK_SHOT_MS=90000 GSK_RENDERER=cairo "$shot" "$what" /tmp/none.png > said 2>&1 & p=$!
  sleep "${WAIT:-16}"
  # (in front, as somebody has it who uses it)
  osascript -e "tell application \"System Events\" to set frontmost of (first process whose unix id is $p) to true" 2>/dev/null || true
  sleep 2
  id="$(python3 - $p <<'P'
import ctypes, sys
from ctypes import c_void_p, c_uint32, c_long, c_char_p, c_double, c_int
cf = ctypes.CDLL("/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation"); cg = ctypes.CDLL("/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics")
for f, r, a in (("CFArrayGetCount", c_long, [c_void_p]), ("CFArrayGetValueAtIndex", c_void_p, [c_void_p, c_long]), ("CFDictionaryGetValue", c_void_p, [c_void_p, c_void_p]), ("CFStringCreateWithCString", c_void_p, [c_void_p, c_char_p, c_uint32]), ("CFNumberGetValue", c_int, [c_void_p, c_long, c_void_p])):
    getattr(cf, f).restype = r; getattr(cf, f).argtypes = a
cg.CGWindowListCopyWindowInfo.restype = c_void_p; cg.CGWindowListCopyWindowInfo.argtypes = [c_uint32, c_uint32]
def num(d, k):
    v = cf.CFDictionaryGetValue(d, cf.CFStringCreateWithCString(None, k, 0x08000100)); n = c_double()
    cf.CFNumberGetValue(v, 13, ctypes.byref(n)); return n.value
w = cg.CGWindowListCopyWindowInfo(1 | 16, 0)
for i in range(cf.CFArrayGetCount(w)):
    d = cf.CFArrayGetValueAtIndex(w, i)
    if num(d, b"kCGWindowOwnerPID") == int(sys.argv[1]) and num(d, b"kCGWindowLayer") == 0: print(int(num(d, b"kCGWindowNumber"))); break
P
)"
  screencapture -x -o -l"$id" w.png && { echo "PICTURE $what"; base64 -b 180 -i w.png; echo "PICTURE END"; }
  tail -n 3 said; kill $p; wait $p 2>/dev/null
done
exit 0
