#!/bin/bash
# GTK and what belongs to it, ready made, for both kinds of Mac, into ~/chuck-libs/x86_64 and ~/chuck-libs/arm64. From
# conda-forge: what is there runs on macOS 11 and newer, and can be had for one kind of Mac on the other.
set -euo pipefail
to="$HOME/chuck-libs"; mkdir -p "$to"
case "$(uname -m)" in arm64) here=osx-arm64 ;; *) here=osx-64 ;; esac
[ -x "$to/micromamba" ] || { curl -fsSL --retry 3 -o "$to/micromamba" "https://github.com/mamba-org/micromamba-releases/releases/latest/download/micromamba-$here"; chmod +x "$to/micromamba"; }
export MAMBA_ROOT_PREFIX="$to/root"
for a in x86_64:osx-64 arm64:osx-arm64; do
  p="$to/${a%:*}"
  [ -e "$p/lib/libadwaita-1.dylib" ] || "$to/micromamba" create -y -q -p "$p" -c conda-forge --platform "${a#*:}" gtk4 libadwaita librsvg pkg-config
  PKG_CONFIG_LIBDIR="$p/lib/pkgconfig:$p/share/pkgconfig" "$to/$(uname -m | sed s/aarch64/arm64/)/bin/pkg-config" --modversion gtk4 libadwaita-1
done
