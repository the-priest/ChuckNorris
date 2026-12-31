#!/bin/bash
# tools/windows/build.sh OUT: the window with all it needs, in the folder OUT (in MSYS2's UCRT64: see windows.yml).
#   OUT/bin     chuckw.exe, the libraries, and the two programs GLib starts
#   OUT/share, OUT/lib     GTK's own: signs, settings, what reads pictures
# (GTK looks for its things beside the folder `bin` its library is in, wherever that is.)
set -euo pipefail
out="$1"; P="${MINGW_PREFIX:?only in MSYS2}"
rm -rf "$out"; mkdir -p "$out/bin" "$out/lib" "$out/share/glib-2.0" "$out/share/icons"
# (-mwindows: Windows opens no terminal for it)
cargo rustc --release --locked -p chuck --bin chuck -- -C link-arg=-mwindows
cp target/release/chuck.exe "$out/bin/chuckw.exe"
cp "$P"/bin/gspawn-win64-helper.exe "$P"/bin/gspawn-win64-helper-console.exe "$P"/bin/gdbus.exe "$out/bin/"
cp -r "$P/lib/gdk-pixbuf-2.0" "$out/lib/"; find "$out/lib" -name '*.a' -delete
# what they need, and what that needs: MSYS2's own only, the rest is Windows'
need() { ntldd -R "$@" 2>/dev/null | tr '\\' '/' | sed -n 's/.*=> \(.*\) (0x.*/\1/p' | grep -i '/ucrt64/bin/' | sort -u; }
need "$out"/bin/*.exe "$out"/lib/gdk-pixbuf-2.0/*/loaders/*.dll | while read -r f; do cp -n "$(cygpath -u "$f")" "$out/bin/"; done
strip --strip-unneeded "$out"/bin/*.dll 2>/dev/null || true
# settings, and the signs on the buttons
cp -r "$P/share/glib-2.0/schemas" "$out/share/glib-2.0/"; find "$out/share/glib-2.0/schemas" -type f ! -name gschemas.compiled -delete
mkdir -p "$out/share/icons/Adwaita"; cp "$P/share/icons/Adwaita/index.theme" "$out/share/icons/Adwaita/"
cp -r "$P/share/icons/Adwaita/symbolic" "$out/share/icons/Adwaita/"
[ -d "$P/share/icons/Adwaita/scalable" ] && cp -r "$P/share/icons/Adwaita/scalable" "$out/share/icons/Adwaita/"
[ -d "$P/share/icons/hicolor" ] && { mkdir -p "$out/share/icons/hicolor"; cp "$P/share/icons/hicolor/index.theme" "$out/share/icons/hicolor/"; }
# (whose work it all is)
mkdir -p "$out/licenses"; for f in "$out"/bin/*.dll; do pacman -Qqo "$P/bin/$(basename "$f")" 2>/dev/null || true; done | sort -u | tee "$out/licenses/packages.txt" | while read -r p; do
  d="$P/share/licenses/${p#mingw-w64-ucrt-x86_64-}"; [ -d "$d" ] && cp -r "$d" "$out/licenses/" || true; done
echo "$(ls "$out"/bin/*.dll | wc -l) libraries, $(du -sh "$out" | cut -f1)"
