#!/bin/sh
# Chuck on Mac: Chuck.app into Applications, and the command `chuck` for the Terminal.
#    curl -fsSL https://raw.githubusercontent.com/the-priest/ChuckNorris/chuck-on-mac/install-mac.sh | sh
# A macOS that is too old for the window gets the Chuck for the Terminal (CHUCK_WINDOW=0 asks for that one). After that
# `chuck update`, or the button in the window, brings the newer ones.
main() {
set -eu
die() { echo "✗ $1" >&2; exit 1; }
[ "$(uname -s)" = "Darwin" ] || die "This one is for a Mac. For Linux and Windows: https://github.com/the-priest/ChuckNorris#get-chuck"
from="${CHUCK_BUILDS:-https://github.com/the-priest/ChuckNorris/releases/download/mac}"
arch="$(uname -m)"
# (a Terminal that runs under Rosetta says it is an Intel)
if [ "$(sysctl -n sysctl.proc_translated 2>/dev/null || true)" = 1 ]; then arch=arm64; fi
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
curl -fsSL --retry 3 -o "$tmp/SHA256SUMS" "$from/SHA256SUMS" || die "there is nothing to download right now: is the internet there?"
get() {
  echo "→ getting $1"
  curl -fL --progress-bar --retry 3 -o "$tmp/$1" "$from/$1" || return 1
  (cd "$tmp" && grep "  $1\$" SHA256SUMS | shasum -a 256 -c - >/dev/null) || die "what came isn't what was published: nothing was installed. Try again in a minute"
  tar -xzf "$tmp/$1" -C "$tmp" && rm -f "$tmp/$1"
}
mkdir -p "$HOME/.local/bin"
app=""
if [ "${CHUCK_WINDOW:-1}" != 0 ] && grep -q "  chuck-app-on-mac-$arch.tar.gz\$" "$tmp/SHA256SUMS" && get "chuck-app-on-mac-$arch.tar.gz"; then
  if "$tmp/Chuck.app/Contents/MacOS/chuck" version >/dev/null 2>&1; then
    dir=/Applications; [ -w "$dir" ] || dir="$HOME/Applications"
    mkdir -p "$dir"
    # (one that is open goes on with its own files until it is closed)
    rm -rf "$dir/.Chuck.old"; [ ! -e "$dir/Chuck.app" ] || mv "$dir/Chuck.app" "$dir/.Chuck.old"
    if mv "$tmp/Chuck.app" "$dir/Chuck.app"; then app="$dir/Chuck.app"; rm -rf "$dir/.Chuck.old"
    else [ ! -e "$dir/.Chuck.old" ] || mv "$dir/.Chuck.old" "$dir/Chuck.app"; die "$dir can't be written to: nothing was changed"; fi
    rm -f "$HOME/.local/bin/chuck"
    printf '#!/bin/sh\nexec "%s/Contents/MacOS/chuck" "$@"\n' "$app" > "$HOME/.local/bin/chuck"; chmod 755 "$HOME/.local/bin/chuck"
  else
    echo "  its window needs a newer macOS than $(sw_vers -productVersion): this is the Chuck for the Terminal"
  fi
fi
if [ -z "$app" ]; then
  get "chuck-on-mac-$arch.tar.gz" || die "it couldn't be downloaded"
  "$tmp/chuck" version >/dev/null || die "it doesn't start on this Mac: nothing was installed"
  mv -f "$tmp/chuck" "$HOME/.local/bin/chuck"
fi
echo "✓ $("$HOME/.local/bin/chuck" version) is installed${app:+: $app}"
case ":$PATH:" in
  *":$HOME/.local/bin:"*) ;;
  *)
    line='export PATH="$HOME/.local/bin:$PATH"'
    grep -qxF "$line" "$HOME/.zprofile" 2>/dev/null || printf '\n%s\n' "$line" >> "$HOME/.zprofile"
    echo "  (for the command chuck, open a new Terminal window)" ;;
esac
# (git and the like come with Apple's tools for programmers. Without them each of those words opens a window of Apple's)
if ! xcode-select -p >/dev/null 2>&1 && ! [ -x /opt/homebrew/bin/git ] && ! [ -x /usr/local/bin/git ]; then
  echo "  He wants git, to be able to take things back. Apple brings it: press Install in the window that opens now."
  xcode-select --install >/dev/null 2>&1 || true
fi
if [ -n "$app" ]; then
  echo "  He is in your Applications. The first time he looks at your screen or uses the mouse, macOS asks you to allow it."
  [ "${CHUCK_START:-1}" = 0 ] || open "$app"
else
  echo "  Next: chuck setup"
fi
}
main "$@"
