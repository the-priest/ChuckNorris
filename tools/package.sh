#!/usr/bin/env bash
# One ready-made build as install.sh wants it:
#   tools/package.sh window|terminal|portable BINARY COMMIT OUTDIR
# -> OUTDIR/chuck-<kind>-<arch>-<commit>.tar.gz and, beside it, its line for `latest`.
# `portable` is the window that brings its own GTK. That is an archive of its own, chuck-gtk-<arch>-<its checksum>,
# so whoever has it doesn't fetch it again with every version.
set -Eeuo pipefail
trap 'echo "tools/package.sh, line $LINENO: $BASH_COMMAND: exit $?" >&2' ERR
kind="$1"; bin="$2"; commit="$3"; out="$4"; arch="${ARCH:-$(uname -m)}"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
d="$(mktemp -d)"
trap 'rm -rf "$d"' EXIT
mkdir -p "$out"
# pack <folder> <name of the archive>: the same files give the same archive
pack() {
  tar --sort=name --owner=0 --group=0 --numeric-owner --mtime='2020-01-01' -C "$1" -cf - . | gzip -9n > "$out/$2"
  (cd "$out" && sha256sum "$2" > "$2.line")
  ls -la "$out/$2"
}

mkdir "$d/chuck"
if [ "$kind" = "portable" ]; then
  "$root/tools/portable.sh" "$bin" "$d/portable"
  # (named after its checksum: the same libraries are the same archive, whichever Chuck they came with)
  pack "$d/portable/lib" gtk.tar.gz
  gtk="$(sha256sum "$out/gtk.tar.gz" | cut -c1-12)"
  rm "$out/gtk.tar.gz.line"
  mv "$out/gtk.tar.gz" "$out/chuck-gtk-$arch-$gtk.tar.gz"
  (cd "$out" && sha256sum "chuck-gtk-$arch-$gtk.tar.gz" > "chuck-gtk-$arch-$gtk.tar.gz.line")
  mv "$d/portable/chuck" "$d/chuck/chuck"
  echo "$gtk" > "$d/chuck/gtk"
  # it starts: from where the installer would put it
  "$d"/portable/lib/ld-linux* --library-path "$d/portable/lib" "$d/chuck/chuck" settle "$d/chuck/chuck" "$d/portable/lib" "$d/try"
  v="$("$d/try" version)"; echo "$v"
  case "$v" in *"(portable)"*) ;; *) echo "it doesn't say that it is the portable one" >&2; exit 1 ;; esac
else
  install -m 755 "$bin" "$d/chuck/chuck"
  if [ "$arch" = "$(uname -m)" ]; then "$d/chuck/chuck" version; fi
fi
cp "$root/LICENSE" "$d/chuck/"
if [ "$kind" != "terminal" ]; then
  mkdir "$d/chuck/assets"
  cp "$root"/assets/chucknorris-icon*.png "$d/chuck/assets/"
fi
pack "$d/chuck" "chuck-$kind-$arch-${commit:0:12}.tar.gz"
