#!/usr/bin/env bash
# One ready-made build as install.sh wants it:
#   tools/package.sh window|terminal BINARY COMMIT OUTDIR
# -> OUTDIR/chuck-<kind>-<arch>-<commit>.tar.gz and, beside it, its line for `latest`.
set -euo pipefail
kind="$1"; bin="$2"; commit="$3"; out="$4"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
name="chuck-${kind}-$(uname -m)-${commit:0:12}.tar.gz"
d="$(mktemp -d)"
trap 'rm -rf "$d"' EXIT
install -m 755 "$bin" "$d/chuck"
"$d/chuck" version
cp "$root/LICENSE" "$d/" 2>/dev/null || true
if [ "$kind" = "window" ]; then
  mkdir "$d/assets"
  cp "$root"/assets/chucknorris-icon*.png "$d/assets/"
fi
mkdir -p "$out"
# (the same files give the same archive)
tar --sort=name --owner=0 --group=0 --numeric-owner --mtime='2020-01-01' -C "$d" -cf - . | gzip -9n > "$out/$name"
(cd "$out" && sha256sum "$name" > "$name.line")
ls -la "$out/$name"
