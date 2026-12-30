#!/bin/sh
# Chuck on Mac: the Chuck for a Mac's Terminal, into ~/.local/bin/chuck.
#    curl -fsSL https://raw.githubusercontent.com/the-priest/ChuckNorris/chuck-on-mac/install-mac.sh | sh
# After that `chuck update` brings the newer ones.
main() {
set -eu
die() { echo "✗ $1" >&2; exit 1; }
[ "$(uname -s)" = "Darwin" ] || die "This one is for a Mac. For Linux: https://github.com/the-priest/ChuckNorris#get-chuck"
from="https://github.com/the-priest/ChuckNorris/releases/download/mac"
arch="$(uname -m)"
# (a Terminal that runs under Rosetta says it is an Intel)
if [ "$(sysctl -n sysctl.proc_translated 2>/dev/null || true)" = 1 ]; then arch=arm64; fi
name="chuck-on-mac-$arch.tar.gz"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
echo "→ getting $name"
curl -fsSL --retry 3 -o "$tmp/$name" "$from/$name" || die "$name couldn't be downloaded"
curl -fsSL --retry 3 -o "$tmp/SHA256SUMS" "$from/SHA256SUMS" || die "its checksum couldn't be downloaded"
(cd "$tmp" && grep "  $name\$" SHA256SUMS | shasum -a 256 -c - >/dev/null) || die "what came isn't what was published: nothing was installed. Try again in a minute"
tar -xzf "$tmp/$name" -C "$tmp" chuck
"$tmp/chuck" version >/dev/null || die "it doesn't start on this Mac: nothing was installed"
mkdir -p "$HOME/.local/bin"
mv -f "$tmp/chuck" "$HOME/.local/bin/chuck"
echo "✓ $("$HOME/.local/bin/chuck" version) is in ~/.local/bin"
case ":$PATH:" in
  *":$HOME/.local/bin:"*) ;;
  *)
    line='export PATH="$HOME/.local/bin:$PATH"'
    grep -qxF "$line" "$HOME/.zprofile" 2>/dev/null || printf '\n%s\n' "$line" >> "$HOME/.zprofile"
    echo "  (~/.zprofile says now that programs are there, too: open a new Terminal window)" ;;
esac
git --version >/dev/null 2>&1 || echo "  He wants git: xcode-select --install"
echo "  Next: chuck setup"
}
main "$@"
