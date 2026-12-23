#!/usr/bin/env bash
# ============================================================================
#  Chuck installer: an AI agent for your computer, and the ones around it
#  (Arch / CachyOS first; Debian, Ubuntu, Fedora, openSUSE and any other Linux too)
#
#  One line:
#    curl -fsSL https://raw.githubusercontent.com/the-priest/ChuckNorris/main/install.sh | bash
#
#  Seconds, not minutes: GitHub builds and tests every version, and the newest
#  one that passed is put into ~/.local/bin/chuck. Where there is none for this
#  computer it is built from the source here. The menu entry and the
#  `chucknorris` command open it, replacing whatever Chuck was there before.
#
#  A computer with GTK 4.14+ gets the window. An older one, or a server, gets
#  the Chuck for the terminal: one file that needs nothing installed.
#
#  Then the extras, while you can already use it: a natural voice, and a
#  browser for pages that turn bots away.
#
#    CHUCK_WINDOW=0|1   the terminal Chuck · the window, whatever this finds
#    CHUCK_SOURCE=1     build it here, from the source
#    CHUCK_DEPS=0       no system packages · CHUCK_VOICE=0, CHUCK_CAMOUFOX=0: not those
#
#  It thinks with the AI service you give it a key for (SiliconFlow first), or
#  a model on this machine. It works on its own; what nothing could bring back
#  (a disk wipe, a script piped into a shell) waits for your yes.
# ============================================================================
set -euo pipefail

REPO="${CHUCK_REPO:-the-priest/ChuckNorris}"
BRANCH="${CHUCK_BRANCH:-main}"
# the Rust rewrite lived on its own branch until it became main: installs
# made from it (their launcher says so) now follow main
[ "$BRANCH" = "rust-rewrite" ] && BRANCH="main"
DATA_DIR="${HOME}/.local/share/chucknorris"
APP_DIR="${DATA_DIR}/app"
ASSET_DIR="${DATA_DIR}/assets"
LAUNCH="${HOME}/.local/bin/chucknorris"
DESKTOP="${HOME}/.local/share/applications/org.thepriest.chucknorris.desktop"

# colours only on a terminal, and never with NO_COLOR set (the in-app updater reads this output)
if [ -t 1 ] && [ -z "${NO_COLOR:-}" ]; then
  c1=$'\033[38;5;178m'; c2=$'\033[38;5;42m'; cd=$'\033[38;5;245m'; cr=$'\033[38;5;196m'; c0=$'\033[0m'
else
  c1=""; c2=""; cd=""; cr=""; c0=""
fi
step(){ printf '%s▸ %s%s\n' "$c1" "$1" "$c0"; }
ok(){   printf '%s✓ %s%s\n' "$c2" "$1" "$c0"; }
info(){ printf '%s  %s%s\n' "$cd" "$1" "$c0"; }
die(){  printf '%s✗ %s%s\n' "$cr" "$1" "$c0" >&2; exit 1; }

mkdir -p "$ASSET_DIR" "${HOME}/.local/bin" "${HOME}/.local/share/applications" "${DATA_DIR}/voices"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
SUDO=""
[ "$(id -u)" = "0" ] || SUDO="sudo"

# ── a window, or a terminal? ────────────────────────────────────────────────
SESS="${XDG_SESSION_TYPE:-}"; DE="${XDG_CURRENT_DESKTOP:-}"
WINDOW="${CHUCK_WINDOW:-}"
if [ -z "$WINDOW" ]; then
  if [ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}${DE}" ] || ls /usr/share/xsessions/*.desktop /usr/share/wayland-sessions/*.desktop >/dev/null 2>&1; then
    WINDOW=1
  else
    WINDOW=0
  fi
  # what is there stays what it is: an update over SSH doesn't take the window away
  HERE="$("${HOME}/.local/bin/chuck" version 2>/dev/null || true)"
  case "$HERE" in
    *"(terminal)"*) if [ "${CHUCK_DEPS:-1}" = "0" ]; then WINDOW=0; fi ;;
    "chuck "*) WINDOW=1 ;;
  esac
  if [ "$WINDOW" = "0" ] && [ -z "$HERE" ]; then info "no desktop here: the Chuck for the terminal"; fi
fi

# ── the newest build that passed its tests ─────────────────────────────────
ARCH="$(uname -m)"
case "$ARCH" in amd64) ARCH=x86_64 ;; arm64) ARCH=aarch64 ;; esac
BUILDS="${CHUCK_BUILDS:-https://github.com/${REPO}/releases/download/builds}"
COMMIT=""
NUMBER=""
HAD="$(cat "${DATA_DIR}/rust-commit" 2>/dev/null || true)"
WAS_HERE=0; [ -x "${HOME}/.local/bin/chuck" ] && WAS_HERE=1
# A local tree only when THIS script was run from a clone (./install.sh):
# piped from curl, BASH_SOURCE is empty, and a Cargo.toml that merely
# happens to be in the current folder must not be built over the latest release.
SELF_DIR=""
if [ -n "${BASH_SOURCE[0]:-}" ] && [ -f "${BASH_SOURCE[0]}" ]; then
  SELF_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
  { [ -f "$SELF_DIR/Cargo.toml" ] && [ -d "$SELF_DIR/crates/chuck" ]; } || SELF_DIR=""
fi
if [ -z "$SELF_DIR" ] && [ "${CHUCK_SOURCE:-0}" != "1" ] && [ "$BRANCH" = "main" ] \
   && curl -fsSL --retry 2 --max-time 30 "${BUILDS}/latest" -o "${TMP}/latest" 2>/dev/null; then
  COMMIT="$(sed -n 's/^commit \([0-9a-f]\{40\}\)$/\1/p' "${TMP}/latest" | head -n 1)"
  NUMBER="$(sed -n 's/^version \([0-9][0-9A-Za-z.-]*\)$/\1/p' "${TMP}/latest" | head -n 1)"
fi

# get_ready window|terminal: downloaded, its checksum right, unpacked in $TMP/<kind>
get_ready() {
  local kind="$1" line sum name
  [ -n "$COMMIT" ] || return 1
  [ -x "${TMP}/${kind}/chuck" ] && return 0
  line="$(grep -E "^[0-9a-f]{64}  chuck-${kind}-${ARCH}-[0-9a-f]+\.tar\.gz$" "${TMP}/latest" | head -n 1)"
  [ -n "$line" ] || return 1
  sum="${line%% *}"; name="${line##* }"
  curl -fsSL --retry 2 "${BUILDS}/${name}" -o "${TMP}/${name}" || return 1
  if [ "$(sha256sum "${TMP}/${name}" | cut -d' ' -f1)" != "$sum" ]; then
    info "the download doesn't match its checksum: not used"
    return 1
  fi
  mkdir -p "${TMP}/${kind}" && tar -xzf "${TMP}/${name}" -C "${TMP}/${kind}" && [ -x "${TMP}/${kind}/chuck" ]
}
# have_it: the one that is installed is of this kind and starts (then it is the "download")
have_it() {
  local here="${HOME}/.local/bin/chuck" v
  v="$("$here" version 2>/dev/null)" || return 1
  case "$v" in *"(terminal)"*) [ "$K" = "terminal" ] || return 1 ;; "chuck "*) [ "$K" = "window" ] || return 1 ;; *) return 1 ;; esac
  mkdir -p "${TMP}/${K}" && cp "$here" "${TMP}/${K}/chuck"
}
HAVE_READY=0
if [ "$WINDOW" = "1" ]; then K=window; else K=terminal; fi
if [ -n "$COMMIT" ] && [ "$COMMIT" = "$HAD" ] && have_it; then
  # the newest that is ready is here already: nothing to download
  HAVE_READY=1
elif [ -n "$COMMIT" ]; then
  step "getting Chuck ${NUMBER:-(${COMMIT:0:12})}"
  if get_ready "$K"; then HAVE_READY=1; ok "downloaded, and its checksum is right"; else info "no ready-made build for this computer (${ARCH})"; fi
fi

# ── what it uses ───────────────────────────────────────────────────────────
# Packages already here are left alone, and without any missing nothing asks
# for a password. One that a release doesn't have never stops the install.
# (for the screen: what takes its picture, what moves the mouse, and what reads the words on it)
if [ "$SESS" = "wayland" ] || [ -n "${WAYLAND_DISPLAY:-}" ]; then SHOT="grim ydotool"; else SHOT="scrot xdotool"; fi
if command -v pacman >/dev/null; then SHOT="$SHOT tesseract tesseract-data-eng"; READS="tesseract-data-"
elif command -v dnf >/dev/null; then SHOT="$SHOT tesseract"; READS="tesseract-langpack-"
else SHOT="$SHOT tesseract-ocr"; READS="tesseract-ocr-"; fi
case "${LC_ALL:-${LANG:-}}" in # (in the user's language too; openSUSE spells these out: English there)
  de*) READS="${READS}deu" ;; fr*) READS="${READS}fra" ;; es*) READS="${READS}spa" ;; it*) READS="${READS}ita" ;; pt*) READS="${READS}por" ;;
  nl*) READS="${READS}nld" ;; pl*) READS="${READS}pol" ;; cs*) READS="${READS}ces" ;; ru*) READS="${READS}rus" ;; uk*) READS="${READS}ukr" ;;
  hr*) READS="${READS}hrv" ;; sl*) READS="${READS}slv" ;; sr*) READS="${READS}srp" ;; sv*) READS="${READS}swe" ;; tr*) READS="${READS}tur" ;;
  hu*) READS="${READS}hun" ;; ro*) READS="${READS}ron" ;; ja*) READS="${READS}jpn" ;; ko*) READS="${READS}kor" ;; *) READS="" ;;
esac
if command -v zypper >/dev/null; then READS=""; fi
SHOT="$SHOT $READS"
[ "$WINDOW" = "1" ] || SHOT=""
want() { # want <what for> <package>…: install those that are missing
  local why="$1" p missing=""; shift
  if [ "${CHUCK_DEPS:-1}" = "0" ]; then return 0; fi
  if command -v pacman >/dev/null; then
    missing="$(pacman -T "$@" 2>/dev/null | tr '\n' ' ')"
    [ -n "${missing// /}" ] || return 0
    step "installing ${why}"
    # -Syu, never -Sy: a bare -Sy installs against a freshly-synced database
    # without upgrading, which is the partial-upgrade footgun the app itself
    # rewrites away. The installer must not do what the app forbids.
    # shellcheck disable=SC2086
    $SUDO pacman -Syu --needed --noconfirm $missing || info "pacman couldn't install: ${missing}"
  elif command -v apt-get >/dev/null; then
    for p in "$@"; do dpkg-query -W -f='${Status}' "$p" 2>/dev/null | grep -q 'ok installed' || missing="${missing} ${p}"; done
    [ -n "${missing// /}" ] || return 0
    step "installing ${why}"
    if [ -z "${APT_FRESH:-}" ]; then $SUDO apt-get update -qq || true; APT_FRESH=1; fi
    local there=""
    for p in $missing; do if [ -n "$(apt_version "$p")" ]; then there="${there} ${p}"; fi; done
    [ -n "${there// /}" ] || return 0
    # shellcheck disable=SC2086
    $SUDO env DEBIAN_FRONTEND=noninteractive apt-get install -y -qq $there >/dev/null || info "apt couldn't install:${there}"
  elif command -v dnf >/dev/null; then
    for p in "$@"; do rpm -q --whatprovides "$p" >/dev/null 2>&1 || missing="${missing} ${p}"; done
    [ -n "${missing// /}" ] || return 0
    step "installing ${why}"
    # shellcheck disable=SC2086
    $SUDO dnf install -y -q --setopt=strict=0 --setopt=skip_unavailable=1 $missing || info "dnf couldn't install:${missing}"
  elif command -v zypper >/dev/null; then
    for p in "$@"; do rpm -q --whatprovides "$p" >/dev/null 2>&1 || missing="${missing} ${p}"; done
    [ -n "${missing// /}" ] || return 0
    step "installing ${why}"
    for p in $missing; do $SUDO zypper -n -q install "$p" >/dev/null 2>&1 || info "zypper couldn't install ${p}"; done
  else
    info "this package manager isn't one Chuck knows: ${why} (GTK 4.14+ and libadwaita 1.5+ for the window) if they aren't here yet"
  fi
  return 0
}
apt_version() { # the version apt would install (nothing: it has none)
  apt-cache policy "$1" 2>/dev/null | awk '/Candidate:/ && $2 != "(none)" {print $2}'
}
# on a release whose GTK is too old for the window: the terminal one, at once
if [ "$WINDOW" = "1" ] && [ -z "${CHUCK_WINDOW:-}" ] && [ "${CHUCK_DEPS:-1}" != "0" ] && command -v apt-get >/dev/null; then
  v="$(apt_version libadwaita-1-0)"
  if [ -z "$v" ]; then $SUDO apt-get update -qq || true; APT_FRESH=1; v="$(apt_version libadwaita-1-0)"; fi
  if [ -z "$v" ] || ! dpkg --compare-versions "$v" ge 1.5; then
    info "this release's libadwaita is ${v:-missing}; the window needs 1.5 (Ubuntu 24.04, Debian 13 or newer)"
    info "so this is the Chuck for the terminal, which does everything the window does"
    WINDOW=0; K=terminal; HAVE_READY=0
    get_ready terminal && HAVE_READY=1
  fi
fi
if [ "$WINDOW" = "1" ]; then
  if command -v pacman >/dev/null; then want "GTK 4 and libadwaita" gtk4 libadwaita adwaita-icon-theme
  elif command -v apt-get >/dev/null; then want "GTK 4 and libadwaita" libgtk-4-1 libadwaita-1-0 adwaita-icon-theme
  elif command -v dnf >/dev/null; then want "GTK 4 and libadwaita" gtk4 libadwaita adwaita-icon-theme
  elif command -v zypper >/dev/null; then want "GTK 4 and libadwaita" libgtk-4-1 libadwaita-1-0 adwaita-icon-theme
  else want "GTK 4 and libadwaita" x; fi
fi
if command -v pacman >/dev/null; then
  case "$DE" in *KDE*|*kde*|*plasma*|*Plasma*) [ "$WINDOW" = "1" ] && SHOT="$SHOT spectacle" ;; esac
  # shellcheck disable=SC2086
  want "what Chuck works with (git, PDFs, network and hardware tools, voice)" git python polkit pciutils pacman-contrib pkgfile bubblewrap poppler \
    espeak-ng alsa-utils yt-dlp whois bind traceroute wget openbsd-netcat shellcheck ruff $SHOT
  [ "${CHUCK_DEPS:-1}" = "0" ] || [ -e /var/cache/pkgfile/core.files ] || $SUDO pkgfile --update >/dev/null 2>&1 || true
elif command -v apt-get >/dev/null; then
  # shellcheck disable=SC2086
  want "what Chuck works with (git, PDFs, network and hardware tools, voice)" git python3-venv polkitd pkexec pciutils bubblewrap poppler-utils \
    espeak-ng alsa-utils yt-dlp whois dnsutils traceroute wget netcat-openbsd shellcheck $SHOT
elif command -v dnf >/dev/null; then
  # shellcheck disable=SC2086
  want "what Chuck works with (git, PDFs, network and hardware tools, voice)" git python3 polkit pciutils bubblewrap poppler-utils espeak-ng \
    alsa-utils yt-dlp whois bind-utils traceroute wget nmap-ncat ShellCheck $SHOT
elif command -v zypper >/dev/null; then
  # shellcheck disable=SC2086
  want "what Chuck works with (git, PDFs, network and hardware tools, voice)" git python3 polkit pciutils bubblewrap poppler-tools espeak-ng \
    alsa-utils yt-dlp whois bind-utils traceroute wget ShellCheck $SHOT
fi

# ── Chuck ──────────────────────────────────────────────────────────────────
OK=0
place() { # replace, never swap under a running copy: a new file, then a rename
  install -m 755 "$1" "${HOME}/.local/bin/.chuck.new" && mv -f "${HOME}/.local/bin/.chuck.new" "${HOME}/.local/bin/chuck"
  # which commit this is, so Chuck can tell when a newer one is out
  if [ -n "$COMMIT" ]; then printf '%s\n' "$COMMIT" > "${DATA_DIR}/rust-commit"; else rm -f "${DATA_DIR}/rust-commit"; fi
  OK=1
  if [ -n "$COMMIT" ] && [ "$COMMIT" = "$HAD" ]; then
    ok "you have the newest that is ready: $("${HOME}/.local/bin/chuck" version)"
  else
    ok "$("${HOME}/.local/bin/chuck" version) installed"
  fi
  being_tested
}
# Every version is built and tested before it is handed out, which takes a while:
# someone who comes for the newest hears that it is on its way.
being_tested() {
  local run sha new began left
  [ "$HAVE_READY" = "1" ] && [ "${CHUCK_DEPS:-1}" != "0" ] || return 0
  run="$(curl -fsSL --max-time 8 "https://api.github.com/repos/${REPO}/actions/runs?branch=${BRANCH}&event=push&per_page=1" 2>/dev/null)" || return 0
  sha="$(printf '%s' "$run" | grep -o '"head_sha": *"[0-9a-f]*"' | head -n 1 | grep -o '[0-9a-f]\{40\}')" || return 0
  if [ "$sha" != "$COMMIT" ] && printf '%s' "$run" | grep -o '"status": *"[a-z_]*"' | head -n 1 | grep -qE 'in_progress|queued|pending|waiting'; then
    new="$(curl -fsSL --max-time 8 "https://raw.githubusercontent.com/${REPO}/${sha}/Cargo.toml" 2>/dev/null | sed -n 's/^version = "\([0-9][0-9A-Za-z.-]*\)"$/\1/p' | head -n 1)" || true
    began="$(printf '%s' "$run" | sed -n 's/.*"run_started_at": *"\([0-9TZ:-]*\)".*/\1/p' | head -n 1)"
    left=$(( 15 - ( $(date +%s) - $(date -d "${began:-now}" +%s 2>/dev/null || date +%s) ) / 60 ))
    [ "$left" -ge 2 ] || left=2; [ "$left" -le 15 ] || left=15
    info "${new:+Chuck }${new:-a newer one} came out moments ago and is being tested: ready in about ${left} minutes"
    if [ "$WINDOW" = "1" ]; then info "Chuck shows it on the left then, and one click puts it in"; else info "then: chuck update"; fi
    # (so that the window looks for it at its next start, and again when it should be there)
    rm -f "${HOME}/.config/chucknorris/rust-update.json"
  fi
}
if [ "$HAVE_READY" = "1" ]; then
  if "${TMP}/${K}/chuck" version >/dev/null 2>"${TMP}/why"; then
    cp "${TMP}/${K}"/assets/chucknorris-icon*.png "${ASSET_DIR}/" 2>/dev/null || true
    place "${TMP}/${K}/chuck"
  else
    info "the ready-made window doesn't start here: $(head -n 1 "${TMP}/why" | cut -c1-200)"
  fi
fi

if [ "$OK" = "0" ]; then
step "getting Chuck's source"
SRC_TMP="${TMP}/src"
mkdir -p "$SRC_TMP"
RUST_SRC=""
# the branch's newest commit, asked first so the archive is exactly that commit
[ -n "$COMMIT" ] || COMMIT="$(curl -fsSL -H 'Accept: application/vnd.github.sha' \
          "https://api.github.com/repos/${REPO}/commits/${BRANCH}" 2>/dev/null | tr -cd '0-9a-f' | head -c 40 || true)"
[ "${#COMMIT}" = "40" ] || COMMIT=""
if [ -n "$SELF_DIR" ]; then
  RUST_SRC="$SELF_DIR"                               # running from a clone
  COMMIT="$(git -C "$SELF_DIR" rev-parse HEAD 2>/dev/null || true)"
elif curl -fsSL "https://codeload.github.com/${REPO}/tar.gz/${COMMIT:-refs/heads/${BRANCH}}" \
        -o "${SRC_TMP}/src.tar.gz" \
     && tar -xzf "${SRC_TMP}/src.tar.gz" -C "$SRC_TMP" \
     && SRC_DIR="$(find "$SRC_TMP" -mindepth 1 -maxdepth 1 -type d | head -n 1)" \
     && [ -f "${SRC_DIR}/Cargo.toml" ] && [ -d "${SRC_DIR}/crates/chuck" ]; then
  # ONE archive of the branch, so every file comes from the same commit
  RUST_SRC="$SRC_DIR"
else
  die "couldn't download Chuck's source (https://codeload.github.com/${REPO}) — check the connection and run the installer again"
fi
cp "$RUST_SRC"/assets/chucknorris-icon*.png "${ASSET_DIR}/" 2>/dev/null || true
ok "source ready${COMMIT:+ (${COMMIT:0:12})}"

# Chuck: built from the source, into ~/.local/bin/chuck.
RUST_MIN="1.88.0"     # what its dependencies need (Cargo.toml's rust-version)
RUST_WHY=""
if command -v pacman >/dev/null; then want "a C compiler" gcc pkgconf
elif command -v apt-get >/dev/null; then
  want "a C compiler" build-essential pkg-config
  if [ "$WINDOW" = "1" ]; then want "GTK's development files" libgtk-4-dev libadwaita-1-dev; fi
elif command -v dnf >/dev/null; then
  want "a C compiler" gcc pkgconf-pkg-config
  if [ "$WINDOW" = "1" ]; then want "GTK's development files" gtk4-devel libadwaita-devel; fi
elif command -v zypper >/dev/null; then
  want "a C compiler" gcc pkgconf-pkg-config
  if [ "$WINDOW" = "1" ]; then want "GTK's development files" gtk4-devel libadwaita-devel; fi
fi
# too old for the window: the terminal one needs none of it
FEATURES=""
if [ "$WINDOW" = "1" ] && { ! pkg-config --atleast-version=4.14 gtk4 2>/dev/null || ! pkg-config --atleast-version=1.5 libadwaita-1 2>/dev/null; }; then
  info "the window needs GTK 4.14+ and libadwaita 1.5+ (found GTK $(pkg-config --modversion gtk4 2>/dev/null || echo none), libadwaita $(pkg-config --modversion libadwaita-1 2>/dev/null || echo none)): the Chuck for the terminal instead"
  WINDOW=0
  if get_ready terminal && "${TMP}/terminal/chuck" version >/dev/null 2>&1; then place "${TMP}/terminal/chuck"; fi
fi
[ "$WINDOW" = "1" ] || FEATURES="--no-default-features"
if [ "$OK" = "0" ]; then
step "building Chuck from the source (a few minutes the first time)"
cargo_ok() {
  command -v cargo >/dev/null || return 1
  v="$(cargo --version 2>/dev/null | awk '{print $2}')"
  [ -n "$v" ] && [ "$(printf '%s\n%s\n' "$v" "$RUST_MIN" | sort -V | head -n 1)" = "$RUST_MIN" ]
}
[ -f "${HOME}/.cargo/env" ] && . "${HOME}/.cargo/env"
# rustup with no toolchain, or one that's too old: bring stable up to date
# (installing the distro's `rust` next to rustup would conflict)
if ! cargo_ok && command -v rustup >/dev/null; then
  info "updating Rust with rustup (Chuck needs ${RUST_MIN} or newer)"
  rustup toolchain install stable --profile minimal >/dev/null 2>&1 || rustup update stable >/dev/null 2>&1 || true
  rustup default stable >/dev/null 2>&1 || true
fi
if ! cargo_ok && ! command -v rustup >/dev/null; then
  if command -v pacman >/dev/null; then $SUDO pacman -Syu --needed --noconfirm rust >/dev/null 2>&1 || true
  elif command -v dnf >/dev/null; then $SUDO dnf install -y rust cargo >/dev/null 2>&1 || true
  fi
fi
if ! cargo_ok; then
  # the distro's Rust is missing or too old: the official rustup,
  # downloaded to a file first (never piped into a shell), user-local only
  info "Rust ${RUST_MIN}+ not found — installing it with rustup into ~/.cargo"
  RUSTUP="${SRC_TMP}/rustup-init.sh"
  if curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs -o "$RUSTUP" \
     && sh "$RUSTUP" -y --profile minimal --no-modify-path >/dev/null; then
    . "${HOME}/.cargo/env"
  fi
fi
if ! cargo_ok; then
  RUST_WHY="Rust ${RUST_MIN} or newer couldn't be installed (cargo: $(cargo --version 2>/dev/null || echo none))"
else
  TARGET="${HOME}/.cache/chuck/cargo-target"
  BUILD_LOG="${DATA_DIR}/rust-build.log"
  if ( cd "$RUST_SRC" && CARGO_NET_RETRY=5 CARGO_TARGET_DIR="$TARGET" cargo build --release --locked -p chuck $FEATURES ) \
       2>&1 | tee "$BUILD_LOG" | grep -E '^\s*(Compiling chuck|Finished|error)' ; [ "${PIPESTATUS[0]}" = "0" ] \
     && "${TARGET}/release/chuck" version >/dev/null 2>&1; then
    place "${TARGET}/release/chuck"
  else
    RUST_WHY="the build failed — the last lines of ${BUILD_LOG}:
$(grep -E '^error' -A6 "$BUILD_LOG" 2>/dev/null | head -n 20 || tail -n 15 "$BUILD_LOG")"
  fi
fi
fi
[ "$OK" = "1" ] || die "Chuck wasn't installed: ${RUST_WHY}"
fi


# What "Chuck" opens: the menu entry and the `chucknorris` command are
# rewritten on every install, so nothing is left pointing at an old build.
cat > "$LAUNCH" <<EOF
#!/usr/bin/env bash
# Chuck, installed from the ${BRANCH} branch. Re-run the installer to update.
exec "${HOME}/.local/bin/chuck" "\$@"
EOF
COMMENT="An AI agent for your computer: ask for anything, it works until it is done"
chmod +x "$LAUNCH"
if [ "$WINDOW" = "1" ]; then
cat > "$DESKTOP" <<EOF
[Desktop Entry]
Type=Application
Name=Chuck
GenericName=AI Agent
Comment=${COMMENT}
Exec=${LAUNCH}
Icon=org.thepriest.chucknorris
StartupWMClass=org.thepriest.chucknorris
Terminal=false
Categories=Utility;System;Development;
Keywords=assistant;agent;ai;code;fix;repair;health;phone;
StartupNotify=true
EOF
fi
# the separate entry an earlier build of this branch added
rm -f "${HOME}/.local/share/applications/org.thepriest.chuck.fleet.desktop"
update-desktop-database "${HOME}/.local/share/applications" 2>/dev/null || true
# KDE keeps its own menu cache: refresh it so the menu opens the new Chuck now
command -v kbuildsycoca6 >/dev/null && kbuildsycoca6 >/dev/null 2>&1 || true
command -v kbuildsycoca5 >/dev/null && kbuildsycoca5 >/dev/null 2>&1 || true
if [ -f "${ASSET_DIR}/chucknorris-icon.png" ]; then
  # install every generated size so the taskbar/dock picks a crisp one
  for SZ in 512 256 128 64 48 32; do
    IDIR="${HOME}/.local/share/icons/hicolor/${SZ}x${SZ}/apps"
    mkdir -p "$IDIR"
    if [ "$SZ" = "512" ]; then
      SRC="${ASSET_DIR}/chucknorris-icon.png"
    else
      SRC="${ASSET_DIR}/chucknorris-icon-${SZ}.png"
    fi
    [ -f "$SRC" ] && cp "$SRC" "${IDIR}/org.thepriest.chucknorris.png"
  done
  # so that a new icon shows without logging out: GNOME looks at the folder's date, KDE waits for a word
  touch "${HOME}/.local/share/icons/hicolor" 2>/dev/null || true
  gtk-update-icon-cache -q -f -t "${HOME}/.local/share/icons/hicolor" 2>/dev/null || true
  command -v dbus-send >/dev/null && dbus-send --session --type=signal /KIconLoader org.kde.KIconLoader.iconChanged int32:0 >/dev/null 2>&1 || true
fi

case ":$PATH:" in *":${HOME}/.local/bin:"*) : ;; *)
  info "add to PATH:  export PATH=\"\$HOME/.local/bin:\$PATH\"" ;; esac

# A Chuck window still open from before is the OLD version. A Rust one
# saves and stops cleanly on SIGTERM, so it is closed; an old Python one is
# asked about (its unsaved text could be lost), never killed unasked.
OLD_RUST=""
for pid in $(pgrep -u "$(id -u)" -x chuck 2>/dev/null); do
  # a window is `chuck` with no arguments; `chuck run …` in a terminal is someone's job: left alone
  [ "$(tr '\0' '\n' < "/proc/${pid}/cmdline" 2>/dev/null | wc -l)" -le 1 ] && OLD_RUST="${OLD_RUST} ${pid}"
done
# reminders and scheduled jobs that run with the window closed: from the new build on
if systemctl --user is-active --quiet chuck-watch.service 2>/dev/null; then
  systemctl --user restart chuck-watch.service 2>/dev/null && info "background jobs now run in the new build"
fi
OLD_PY=""
for pid in $(pgrep -u "$(id -u)" -f 'chucknorris\.py' 2>/dev/null); do
  # only a Python running chucknorris.py, not anything that mentions it
  argv0="$(tr '\0' '\n' < "/proc/${pid}/cmdline" 2>/dev/null | head -n 1)"
  argv1="$(tr '\0' '\n' < "/proc/${pid}/cmdline" 2>/dev/null | sed -n 2p)"
  case "${argv0##*/}" in python*) case "$argv1" in *chucknorris.py) OLD_PY="${OLD_PY} ${pid}" ;; esac ;; esac
done
if [ -n "${OLD_RUST// /}" ]; then
  # shellcheck disable=SC2086
  kill -TERM $OLD_RUST 2>/dev/null && info "closed the Chuck window that was open (the previous build): open Chuck again"
fi
if [ -n "${OLD_PY// /}" ]; then
  ans="n"
  # only with a terminal to ask on (opening /dev/tty fails without one)
  if { exec 3<>/dev/tty; } 2>/dev/null; then
    printf '%s  The old Chuck window (Python) is still open. Close it now? [Y/n] %s' "$c1" "$c0" >&3
    read -r ans <&3 || ans="n"
    exec 3>&-
    [ -z "$ans" ] && ans="y"
  fi
  case "$ans" in
    y|Y|yes|YES) # shellcheck disable=SC2086
      kill -TERM $OLD_PY 2>/dev/null && info "closed the old Chuck window" ;;
    *) info "the old Chuck window (Python) is still open: close it, then open Chuck — it will be the new one" ;;
  esac
fi

# the old Python app's code (an install from before Chuck was Rust): nothing runs it now
[ -z "${OLD_PY// /}" ] && rm -rf "${APP_DIR}"

# what opens, checked: the menu entry and `chucknorris` both reach the new binary
grep -q "${HOME}/.local/bin/chuck\"" "$LAUNCH" && { [ "$WINDOW" != "1" ] || grep -q "^Exec=${LAUNCH}$" "$DESKTOP"; } \
  || die "the launcher wasn't written as expected (${LAUNCH}, ${DESKTOP})"

# ── the extras ─────────────────────────────────────────────────────────────
# Chuck is there and opens; what follows makes it better, and stopping it
# (Ctrl-C) leaves everything above in place.
if [ "${CHUCK_CAMOUFOX:-1}" = "1" ] || [ "${CHUCK_VOICE:-1}" = "1" ]; then
  printf '\n%s%s%s\n' "$c1" "Chuck is ready: you can open it now. The rest is extras (Ctrl-C skips them)." "$c0"
fi
if ! command -v ruff >/dev/null && [ "${CHUCK_DEPS:-1}" != "0" ]; then
  pip install --user --break-system-packages ruff >/dev/null 2>&1 || true
fi

# Camoufox: a Firefox build sites can't tell from a person, the browser Chuck
# reads blocked pages with. In an environment of its own (no system Python is
# touched). Set up once: an install or update finds it ready and leaves it
# alone (upgrading the package would make it want a different browser build,
# which it would then try to download on every page Chuck reads).
# CHUCK_CAMOUFOX=0 skips it; CHUCK_CAMOUFOX_UPGRADE=1 moves it to the newest release.
CF_VENV="${DATA_DIR}/camoufox"
CF_LOG="${DATA_DIR}/camoufox-setup.log"
# is the package there with the browser build it pairs with? (looks only: downloads nothing)
cf_ready() {
  [ -x "${CF_VENV}/bin/python" ] && "${CF_VENV}/bin/python" - >/dev/null 2>&1 <<'PY'
from camoufox.pkgman import camoufox_path, launch_path
path = camoufox_path(download_if_missing=False)
try:
    launch_path(path)
except TypeError:
    launch_path()
PY
}
if [ "${CHUCK_CAMOUFOX:-1}" = "1" ]; then
  if cf_ready && [ "${CHUCK_CAMOUFOX_UPGRADE:-0}" != "1" ]; then
    info "Camoufox: already set up"
  else
    step "setting up Camoufox (the browser for pages that turn bots away; about 300 MB, once)"
    : >"$CF_LOG"
    cf_ok=1
    if [ ! -x "${CF_VENV}/bin/python" ]; then
      if command -v apt-get >/dev/null; then want "what that browser needs" libgtk-3-0 libgtk-3-0t64 libdbus-glib-1-2 libxt6 libxt6t64 libasound2 libasound2t64 libnss3
      elif command -v pacman >/dev/null; then want "what that browser needs" gtk3 dbus-glib libxt nss alsa-lib
      elif command -v dnf >/dev/null; then want "what that browser needs" gtk3 dbus-glib libXt alsa-lib nss
      fi
      { python3 -m venv "$CF_VENV" && "${CF_VENV}/bin/python" -m pip install -q -U pip; } >>"$CF_LOG" 2>&1 || cf_ok=0
    fi
    if [ "$cf_ok" = "1" ]; then
      if [ "${CHUCK_CAMOUFOX_UPGRADE:-0}" = "1" ]; then
        "${CF_VENV}/bin/python" -m pip install -q -U 'camoufox[geoip]' >>"$CF_LOG" 2>&1 || cf_ok=0
      elif ! "${CF_VENV}/bin/python" -c "import camoufox" >/dev/null 2>&1; then
        "${CF_VENV}/bin/python" -m pip install -q 'camoufox[geoip]' >>"$CF_LOG" 2>&1 || cf_ok=0
      fi
    fi
    # the browser build this package pairs with (and its add-on): only when it isn't there
    if [ "$cf_ok" = "1" ] && ! cf_ready; then
      "${CF_VENV}/bin/python" -m camoufox fetch >>"$CF_LOG" 2>&1 || true
    fi
    if cf_ready; then
      ok "Camoufox ready"
    elif [ "$cf_ok" = "1" ]; then
      info "Camoufox is installed, but its browser didn't download (see ${CF_LOG}) — run: ${CF_VENV}/bin/python -m camoufox fetch"
    else
      info "Camoufox couldn't be set up (see ${CF_LOG}) — Chuck uses Brave/Chromium/Chrome instead"
    fi
  fi
fi
BROWSER_FOUND=""
for b in brave brave-browser chromium chromium-browser google-chrome google-chrome-stable microsoft-edge vivaldi; do
  if command -v "$b" >/dev/null 2>&1; then BROWSER_FOUND="$b"; break; fi
done
if [ -n "$BROWSER_FOUND" ]; then
  info "browser: $BROWSER_FOUND (Chuck checks pages with it, and reads those that need JavaScript)"
else
  info "no Brave, Chromium or Chrome here: Chuck can't check pages or read those that need JavaScript until there is one"
fi

# The natural voice (Kokoro) and voice input (Moonshine): both run on this
# machine, in a private venv, set up by Chuck itself (`chuck voice install`,
# also Settings › Voice › Set up). Safe to re-run: nothing whole is fetched twice.
if [ "${CHUCK_VOICE:-1}" = "1" ]; then
  if "${HOME}/.local/bin/chuck" voice ready >/dev/null 2>&1; then
    info "voice: already set up"
  else
    step "setting up the natural voice and voice input (about 600 MB once; both run on this computer)"
    info "CHUCK_VOICE=0 skips it; chuck voice install does it later"
    "${HOME}/.local/bin/chuck" voice install \
      || info "the voice isn't set up yet: Settings › Voice › Set up, or: chuck voice install"
  fi
else
  info "voice: skipped (CHUCK_VOICE=0). chuck voice install sets it up"
fi

printf '\n%s%s is installed.%s\n' "$c1" "$("${HOME}/.local/bin/chuck" version)" "$c0"
if [ "$WAS_HERE" = "1" ]; then
  info "open Chuck again: your conversations and settings are as they were"
elif [ "$WINDOW" = "1" ]; then
  info "open Chuck from your app menu, or run: chuck"
  info "the first screen asks for an AI key; in a terminal: chuck setup"
else
  info "connect it to an AI: chuck setup"
  info "then tell it what you want: chuck \"check this machine and fix what is wrong\""
fi
