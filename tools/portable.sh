#!/usr/bin/env bash
# Chuck's window with everything it needs beside it: GTK, libadwaita, what these need, and the C library they were
# made for. It runs where there is no GTK, too old a one, or another C library (musl).
#   tools/portable.sh BINARY OUTDIR
# -> OUTDIR/chuck and OUTDIR/lib. It doesn't start as it is: `chuck settle` writes into the program where its libraries
# are (crates/chuck/src/settle.rs), so it stays one program, and nothing is set for what it starts.
set -Eeuo pipefail
# (never a failure without a word)
trap 'echo "tools/portable.sh, line $LINENO: $BASH_COMMAND: exit $?" >&2' ERR
bin="$1"; out="$2"
command -v patchelf >/dev/null || { echo "patchelf is missing" >&2; exit 1; }
mkdir -p "$out/lib"
libdir="$(dirname "$(ldconfig -p | sed -n 's/.*libgtk-4\.so\.1 .*=> //p' | head -n 1)")"

needs() { # every library a file loads, however far down
  ldd "$1" | sed -n 's/.*=> \(\/[^ ]*\) (.*/\1/p; s/^\s*\(\/[^ ]*ld-linux[^ ]*\) (.*/\1/p'
}
bring() { # a file's libraries, each once
  needs "$1" | while read -r l; do [ -e "$out/lib/$(basename "$l")" ] || cp -L "$l" "$out/lib/"; done
}
bring "$bin"
# pictures GTK can't read by itself
mkdir -p "$out/lib/loaders"
for k in svg gif bmp ico webp; do
  for f in "$libdir"/gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader-$k.so; do
    [ -f "$f" ] || { echo "no loader for $k" >&2; exit 1; }
    cp -L "$f" "$out/lib/loaders/"; bring "$f"
  done
done
GDK_PIXBUF_MODULEDIR="$out/lib/loaders" "$libdir/gdk-pixbuf-2.0/gdk-pixbuf-query-loaders" "$out"/lib/loaders/*.so \
  | sed "s|\"[^\"]*/lib/loaders/|\"@LIB@/loaders/|; /^#/d" > "$out/lib/loaders.cache.in"
# typing in Chinese, Japanese, Korean…
mkdir -p "$out/lib/gtk/4.0.0/immodules"
for f in "$libdir"/gtk-4.0/4.0.0/immodules/*.so; do
  [ -f "$f" ] || { echo "no input methods" >&2; exit 1; }
  cp -L "$f" "$out/lib/gtk/4.0.0/immodules/"; bring "$f"
done
"$libdir/glib-2.0/gio-querymodules" "$out/lib/gtk/4.0.0/immodules" 2>/dev/null || true
# what GTK looks up about itself
mkdir -p "$out/lib/schemas" "$out/lib/none"
for f in /usr/share/glib-2.0/schemas/org.gtk.gtk4.*.xml /usr/share/glib-2.0/schemas/org.gnome.desktop.{enums,interface,wm.preferences,a11y,privacy,sound,input-sources}*.xml; do
  if [ -f "$f" ]; then cp "$f" "$out/lib/schemas/"; else echo "(there is no $f)" >&2; fi
done
"$(command -v glib-compile-schemas || echo "$libdir/glib-2.0/glib-compile-schemas")" "$out/lib/schemas"; rm "$out"/lib/schemas/*.xml
# what kind of picture a file is
mkdir -p "$out/lib/mime"; cp /usr/share/mime/mime.cache "$out/lib/mime/"
# (a language for where the C library has none it can read)
mkdir -p "$out/lib/locale"; cp -rL /usr/lib/locale/C.utf8 "$out/lib/locale/"
# (for a computer without any settings for its fonts)
cat > "$out/lib/fonts.conf" <<'X'
<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd">
<fontconfig>
  <dir>/usr/share/fonts</dir><dir>/usr/local/share/fonts</dir><dir>/run/current-system/sw/share/X11/fonts</dir><dir prefix="xdg">fonts</dir><dir>~/.fonts</dir>
  <cachedir prefix="xdg">fontconfig</cachedir>
</fontconfig>
X
# whose work this is
mkdir -p "$out/lib/licenses"
for f in "$out"/lib/*.so* "$out"/lib/loaders/*.so "$out"/lib/gtk/4.0.0/immodules/*.so; do
  p="$(dpkg -S "*/$(basename "$f")" 2>/dev/null | head -n 1 | cut -d: -f1)" || true
  [ -n "$p" ] && cp -L "/usr/share/doc/$p/copyright" "$out/lib/licenses/$p" 2>/dev/null || true
done
printf 'These libraries are Ubuntu %s'"'"'s, unchanged: https://packages.ubuntu.com has the source of each. Their licences are here.\n' "$(. /etc/os-release; echo "$VERSION_ID")" > "$out/lib/licenses/README"

chmod 755 "$out"/lib/*.so*
# where they are, `chuck settle` writes in here: room for a long path
room() { printf '/CHUCK-%s/' "$1"; head -c 1000 /dev/zero | tr '\0' '_'; }
install -m 755 "$bin" "$out/chuck"
patchelf --force-rpath --set-rpath "$(room LIBRARIES)" "$out/chuck"
patchelf --set-interpreter "$(room LOADER)" "$out/chuck"
du -sh "$out" "$out/lib" | tr '\n' ' '; echo
