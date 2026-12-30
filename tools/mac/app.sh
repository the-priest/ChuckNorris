#!/bin/bash
# Chuck.app: the window, with every library it needs inside, so that nothing has to be installed beside it.
#   tools/mac/app.sh <the program chuck, with its window> <folder to put Chuck.app into>
# The libraries come from CHUCK_LIBS (see tools/mac/libs.sh), or from Homebrew's gtk4 and libadwaita. What has to be run for it comes
# from CHUCK_TOOLS: that can be another kind of Mac's.
set -euo pipefail
here="$(cd "$(dirname "$0")/../.." && pwd)"
bin="$1"; out="$2/Chuck.app"; brew="${CHUCK_LIBS:-$(brew --prefix)}"; tools="${CHUCK_TOOLS:-$brew}"
v="$(grep -m1 '^version = ' "$here/Cargo.toml" | cut -d'"' -f2)"
rm -rf "$out"; mkdir -p "$out/Contents/MacOS" "$out/Contents/lib/loaders" "$out/Contents/lib/schemas" "$out/Contents/Resources/share"
lib="$out/Contents/lib"
cp "$bin" "$out/Contents/MacOS/chuck"; chmod 755 "$out/Contents/MacOS/chuck"

# ── the libraries, and those that they need in turn ──
named() { otool -D "$1" | tail -n +2; } # (what a library calls itself stands among what it needs)
needs() { local me; me="$(named "$1")"; otool -L "$1" | tail -n +2 | awk '{print $1}' | grep -v '^/usr/lib/\|^/System/' | grep -vxF "${me:-(nothing)}" || true; }
real() { # a name as it stands in a library -> the file
  case "$1" in
    @rpath/* | @loader_path/*) local n; n="$(basename "$1")"; { ls "$brew/lib/$n" "$(dirname "$2")/$n" 2>/dev/null; ls "$brew"/opt/*/lib/"$n" 2>/dev/null; } | head -n 1 || true ;;
    *) echo "$1" ;;
  esac
}
take() {
  local f n
  for n in $(needs "$1"); do
    f="$(real "$n" "${2:-$1}")"
    [ -n "$f" ] && [ -f "$f" ] || { [ "$(basename "$n")" = "$(basename "$1")" ] && continue; echo "$1 needs $n, and that is nowhere" >&2; exit 1; }
    [ -e "$lib/$(basename "$n")" ] && continue
    cp -L "$f" "$lib/$(basename "$n")"; chmod 644 "$lib/$(basename "$n")"
    take "$lib/$(basename "$n")" "$f"
  done
}
take "$out/Contents/MacOS/chuck"
# (pictures in other formats, SVG among them)
for f in "$brew"/lib/gdk-pixbuf-2.0/2.10.0/loaders/*.so "$brew"/lib/gdk-pixbuf-2.0/2.10.0/loaders/*.dylib; do
  [ -f "$f" ] || continue
  cp -L "$f" "$lib/loaders/"; chmod 644 "$lib/loaders/$(basename "$f")"; take "$lib/loaders/$(basename "$f")" "$f"
done
for f in "$out/Contents/MacOS/chuck" "$lib"/*.dylib "$lib"/loaders/*; do
  [ -f "$f" ] || continue
  args=()
  [ -z "$(named "$f")" ] || args+=(-id "@executable_path/../lib/$(basename "$f")")
  for n in $(needs "$f"); do args+=(-change "$n" "@executable_path/../lib/$(basename "$n")"); done
  [ ${#args[@]} = 0 ] || install_name_tool "${args[@]}" "$f" 2>/dev/null
done

# ── what GTK reads beside its libraries ──
q="$(ls "$tools"/bin/gdk-pixbuf-query-loaders "$tools"/opt/gdk-pixbuf/bin/gdk-pixbuf-query-loaders 2>/dev/null | head -n 1 || true)"
"$q" "$tools"/lib/gdk-pixbuf-2.0/2.10.0/loaders/* 2>/dev/null | sed "s|\"$tools[^\"]*/loaders/|\"@LIB@/loaders/|" > "$lib/loaders.cache" || : > "$lib/loaders.cache"
cp -L "$brew"/share/glib-2.0/schemas/*.xml "$lib/schemas/"; rm -f "$lib"/schemas/*Demo*; PATH="$tools/bin:$PATH" glib-compile-schemas "$lib/schemas"; rm -f "$lib"/schemas/*.xml
mkdir -p "$out/Contents/Resources/share/icons"
for i in Adwaita hicolor; do for b in "$brew" "$tools"; do [ -d "$b/share/icons/$i" ] && [ ! -d "$out/Contents/Resources/share/icons/$i" ] && cp -RL "$b/share/icons/$i" "$out/Contents/Resources/share/icons/"; done; done || true
[ ! -d "$tools/share/mime" ] || cp -RL "$tools/share/mime" "$out/Contents/Resources/share/"
# (gtksourceview and the like bring share folders of their own)
for d in gtksourceview-5 gtk-4.0; do [ ! -d "$brew/share/$d" ] || cp -RL "$brew/share/$d" "$out/Contents/Resources/share/"; done

cat > "$lib/fonts.conf" <<'F'
<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "fonts.dtd">
<fontconfig><dir>/System/Library/Fonts</dir><dir>/Library/Fonts</dir><dir>~/Library/Fonts</dir><cachedir prefix="xdg">chuck/fonts</cachedir></fontconfig>
F

# ── what macOS wants to know of it ──
set="$(mktemp -d)/Chuck.iconset"; mkdir "$set"
for s in 16 32 128 256 512; do
  sips -z $s $s "$here/assets/chucknorris-icon.png" --out "$set/icon_${s}x${s}.png" >/dev/null
  sips -z $((s * 2)) $((s * 2)) "$here/assets/chucknorris-icon.png" --out "$set/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns -o "$out/Contents/Resources/Chuck.icns" "$set"
# (the oldest macOS that all of it runs on: the newest that one of its libraries asks for)
min="$(for f in "$out/Contents/MacOS/chuck" "$lib"/*.dylib; do otool -l "$f" | awk '/minos/ {print $2}'; done | sort -V | tail -n 1)"
cat > "$out/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Chuck</string>
  <key>CFBundleDisplayName</key><string>Chuck</string>
  <key>CFBundleIdentifier</key><string>org.thepriest.chucknorris</string>
  <key>CFBundleExecutable</key><string>chuck</string>
  <key>CFBundleIconFile</key><string>Chuck</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$v</string>
  <key>CFBundleVersion</key><string>$v</string>
  <key>LSMinimumSystemVersion</key><string>${min:-15.0}</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSMicrophoneUsageDescription</key><string>So that you can talk with Chuck. What you say is written down on this Mac.</string>
  <key>NSAppleEventsUsageDescription</key><string>So that Chuck can use other programs for you.</string>
</dict></plist>
P
plutil -lint "$out/Contents/Info.plist"
# (signed by nobody, but whole: a Mac with an Apple processor starts nothing else)
for f in "$lib"/*.dylib "$lib"/loaders/*; do [ -f "$f" ] && codesign --force -s - "$f" 2>/dev/null; done
codesign --force -s - "$out"
# (nothing in it may look into Homebrew any more)
bad="$(for f in "$out/Contents/MacOS/chuck" "$lib"/*.dylib "$lib"/loaders/*; do [ -f "$f" ] && needs "$f" | grep -v '^@executable_path/\.\./lib/' || true; done)"
[ -z "$bad" ] || { echo "it still needs: $bad" >&2; exit 1; }
echo "$out: Chuck $v, $(ls "$lib"/*.dylib | wc -l | tr -d ' ') libraries, $(du -sh "$out" | cut -f1), macOS ${min:-?} or newer"
