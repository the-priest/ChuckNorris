#!/bin/bash
# GTK and what belongs to it, ready made, for both kinds of Mac, into ~/chuck-libs/x86_64 and ~/chuck-libs/arm64. From
# conda-forge: what is there runs on macOS 11 and newer, and can be had for one kind of Mac on the other.
set -euo pipefail
what="gtk4 libadwaita librsvg glib zlib expat pkg-config"
to="$HOME/chuck-libs"; mkdir -p "$to"
case "$(uname -m)" in arm64) here=osx-arm64 ;; *) here=osx-64 ;; esac
[ -x "$to/micromamba" ] || { curl -fsSL --retry 3 -o "$to/micromamba" "https://github.com/mamba-org/micromamba-releases/releases/latest/download/micromamba-$here"; chmod +x "$to/micromamba"; }
export MAMBA_ROOT_PREFIX="$to/root"
for a in x86_64:osx-64 arm64:osx-arm64; do
  p="$to/${a%:*}"
  if [ "$(cat "$p/chuck-has" 2>/dev/null)" != "$what" ]; then
    rm -rf "$p"; "$to/micromamba" create -y -q -p "$p" -c conda-forge --platform "${a#*:}" $what; echo "$what" > "$p/chuck-has"
  fi
done
for a in x86_64 arm64; do
  echo "$a: $(PKG_CONFIG_LIBDIR="$to/$a/lib/pkgconfig:$to/$a/share/pkgconfig" "$to/$(uname -m)/bin/pkg-config" --modversion --print-errors gio-2.0 gtk4 libadwaita-1 cairo-gobject pangocairo | tr '\n' ' ')"
  PKG_CONFIG_LIBDIR="$to/$a/lib/pkgconfig:$to/$a/share/pkgconfig" "$to/$(uname -m)/bin/pkg-config" --exists --print-errors gio-2.0 gtk4 libadwaita-1 cairo-gobject pangocairo gdk-pixbuf-2.0 graphene-gobject-1.0
done
