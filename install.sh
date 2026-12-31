#!/bin/sh
# ============================================================================
#  Chuck installer: an AI agent for your computer, and the ones around it.
#  Any Linux: whatever its packages, its C library or its age. On a Mac this gets the Chuck for Macs, and on
#  Windows (Git Bash) the one for Windows; in PowerShell:  irm …/ChuckNorris/main/install.ps1 | iex
#
#  One line:
#    curl -fsSL https://raw.githubusercontent.com/the-priest/ChuckNorris/main/install.sh | sh
#  or, without curl:
#    wget -qO- https://raw.githubusercontent.com/the-priest/ChuckNorris/main/install.sh | sh
#
#  Seconds, not minutes: GitHub builds and tests every version, and the newest
#  one that passed is put into ~/.local/bin/chuck. The menu entry and the
#  `chucknorris` command open it, replacing whatever Chuck was there before.
#
#  With a desktop you get the window: the one that uses your system's GTK (4.14
#  or newer), else one that brings its own. Without a desktop, the Chuck for the
#  terminal: one file that needs nothing installed.
#
#  Then the extras, while you can already use it: a natural voice, and a
#  browser for pages that turn bots away.
#
#    CHUCK_WINDOW=0|1   the terminal Chuck · the window, whatever this finds
#    CHUCK_PORTABLE=1   the window that brings its own GTK
#    CHUCK_SOURCE=1     build it here, from the source
#    CHUCK_DEPS=0       no system packages · CHUCK_VOICE=0, CHUCK_CAMOUFOX=0: not those
#
#  It thinks with the AI service you give it a key for (OpenRouter has free models), or
#  a model on this machine. It works on its own; what nothing could bring back
#  (a disk wipe, a script piped into a shell) waits for your yes.
# ============================================================================
# (all of it is read before any of it runs: a download that breaks off does nothing, and nothing that is started
# here can swallow the rest of the script)
main() {
set -eu
# Which computer is this? What follows is for Linux. A Mac has a Chuck of its own, from a branch of its own; on Windows, Chuck
# lives in the Linux inside it, and install.ps1 sees to that.
RAW="https://raw.githubusercontent.com/${CHUCK_REPO:-the-priest/ChuckNorris}"
case "$(uname -s)" in
  Linux) ;;
  Darwin)
    echo "This is a Mac: getting Chuck on Mac"
    mac="$(curl -fsSL "$RAW/${CHUCK_MAC_BRANCH:-chuck-on-mac}/install-mac.sh")" || die "its installer couldn't be downloaded: is the internet there?"
    exec sh -c "$mac" ;;
  MINGW* | MSYS* | CYGWIN*)
    echo "This is Windows: Chuck goes into the Linux inside it (WSL)"
    exec powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "irm $RAW/${CHUCK_BRANCH:-main}/install.ps1 | iex" ;;
  *) die "Chuck runs on Linux, Windows and Macs, and this is $(uname -s). From one of those it can look after this one: chuck connect" ;;
esac

if [ -z "${HOME:-}" ] || [ ! -d "$HOME" ]; then
  HOME="$( (getent passwd "$(id -u)" 2>/dev/null || grep "^[^:]*:[^:]*:$(id -u):" /etc/passwd) | head -n 1 | cut -d: -f6)"
  export HOME
fi
REPO="${CHUCK_REPO:-the-priest/ChuckNorris}"
BRANCH="${CHUCK_BRANCH:-main}"
# the Rust rewrite lived on its own branch until it became main: installs
# made from it (their launcher says so) now follow main
if [ "$BRANCH" = "rust-rewrite" ]; then BRANCH="main"; fi
DATA_DIR="${HOME}/.local/share/chucknorris"
APP_DIR="${DATA_DIR}/app"
ASSET_DIR="${DATA_DIR}/assets"
BIN="${HOME}/.local/bin"
LAUNCH="${BIN}/chucknorris"
DESKTOP="${HOME}/.local/share/applications/org.thepriest.chucknorris.desktop"

# colours only on a terminal, and never with NO_COLOR set (the in-app updater reads this output)
if [ -t 1 ] && [ -z "${NO_COLOR:-}" ]; then
  esc="$(printf '\033')"
  c1="${esc}[38;5;178m"; c2="${esc}[38;5;42m"; cd="${esc}[38;5;245m"; cr="${esc}[38;5;196m"; c0="${esc}[0m"
else
  c1=""; c2=""; cd=""; cr=""; c0=""
fi

mkdir -p "$ASSET_DIR" "$BIN" "${HOME}/.local/share/applications" "${DATA_DIR}/voices" 2>/dev/null \
  || die "can't write to ${HOME}: Chuck lives in ${DATA_DIR} and ${BIN}"
# (beside where it goes, not in /tmp: from there not every system lets a program start, and it may be small)
find "$DATA_DIR" -maxdepth 1 -name '.install.*' -mtime +0 -exec rm -rf {} + 2>/dev/null || true
TMP="$(mktemp -d "${DATA_DIR}/.install.XXXXXX")" || die "can't write to ${DATA_DIR}: is the disk full?"
trap 'rm -rf "$TMP"' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM HUP
has curl || has wget || die "this needs curl or wget to download Chuck: install one of them, then run this again"

# who may install software here
ROOT=""; MAY=1
if [ "$(id -u)" != "0" ]; then
  if has sudo; then ROOT="sudo"; elif has doas; then ROOT="doas"; else MAY=0; fi
fi
# which program does that
PM=""; FRESH=""
for p in pacman apt-get dnf zypper apk xbps-install eopkg yum; do if has "$p"; then PM="$p"; break; fi; done
# (a system that is put together as a whole isn't changed from here: Silverblue, MicroOS, SteamOS…)
if [ -e /run/ostree-booted ] || has transactional-update || { has steamos-readonly && steamos-readonly status 2>/dev/null | grep -q enabled; }; then PM="fixed"; fi

# ── a window, or a terminal? ────────────────────────────────────────────────
SESS="${XDG_SESSION_TYPE:-}"; DE="${XDG_CURRENT_DESKTOP:-}"
HERE="$("${BIN}/chuck" version 2>/dev/null || true)"
WINDOW="${CHUCK_WINDOW:-}"
if [ -z "$WINDOW" ]; then
  if [ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}${DE}" ] || any /usr/share/xsessions/*.desktop /usr/share/wayland-sessions/*.desktop \
     /run/current-system/sw/share/xsessions/*.desktop /run/current-system/sw/share/wayland-sessions/*.desktop; then
    WINDOW=1
  else
    WINDOW=0
  fi
  # what is there stays what it is: an update over SSH doesn't take the window away
  case "$HERE" in
    *"(terminal)"*) if [ "${CHUCK_DEPS:-1}" = "0" ]; then WINDOW=0; fi ;;
    "chuck "*) WINDOW=1 ;;
  esac
  if [ "$WINDOW" = "0" ] && [ -z "$HERE" ]; then info "no desktop here: the Chuck for the terminal"; fi
fi

# ── the newest build that passed its tests ─────────────────────────────────
case "$(uname -m)" in
  x86_64|amd64) ARCH=x86_64 ;; aarch64|arm64|armv8*) ARCH=aarch64 ;; i?86|x86) ARCH=i686 ;; armv7*) ARCH=armv7 ;; armv6*) ARCH=armv6 ;;
  *) ARCH="$(uname -m)" ;;
esac
BUILDS="${CHUCK_BUILDS:-https://github.com/${REPO}/releases/download/builds}"
COMMIT=""; NUMBER=""
if ! has tar || ! has gzip; then want "tar and gzip, to unpack Chuck" tar gzip; fi
{ has tar && has gzip; } || die "this needs tar and gzip to unpack Chuck: install them, then run this again"
HAD="$(cat "${DATA_DIR}/rust-commit" 2>/dev/null || true)"
WAS_HERE=0; if [ -x "${BIN}/chuck" ]; then WAS_HERE=1; fi
# A local tree only when THIS script was run from a clone (./install.sh):
# piped into a shell it has no name of its own, and a Cargo.toml that merely
# happens to be in the current folder must not be built over the latest release.
SELF_DIR=""
case "${0##*/}" in *install*.sh)
  if [ -f "$0" ]; then
    SELF_DIR="$(cd "$(dirname "$0")" && pwd)"
    { [ -f "$SELF_DIR/Cargo.toml" ] && [ -d "$SELF_DIR/crates/chuck" ]; } || SELF_DIR=""
  fi ;;
esac
if [ -z "$SELF_DIR" ] && [ "${CHUCK_SOURCE:-0}" != "1" ] && [ "$BRANCH" = "main" ]; then
  # (as a new version comes out this file is gone for a few seconds: the project's own is there again in a moment)
  for again in 1 2 3 4; do
    if fetch "${BUILDS}/latest" "${TMP}/latest" 30; then break; fi
    if [ "$REPO" != "the-priest/ChuckNorris" ] || [ -n "${CHUCK_BUILDS:-}" ] || ! grep -q 404 "${TMP}/why" || [ "$again" = "4" ]; then break; fi
    if [ "$again" = "1" ]; then info "a new version is just coming out: a moment"; fi
    rm -f "${TMP}/latest"; sleep 5
  done
  if [ -s "${TMP}/latest" ]; then
    COMMIT="$(sed -n 's/^commit \([0-9a-f]\{40\}\)$/\1/p' "${TMP}/latest" | head -n 1)"
    NUMBER="$(sed -n 's/^version \([0-9][0-9A-Za-z.-]*\)$/\1/p' "${TMP}/latest" | head -n 1)"
  elif ! grep -q 404 "${TMP}/why"; then
    # (a copy of the project without builds of its own is built from its source)
    die "GitHub can't be reached: $(why). Nothing was changed: run this again when it can"
  fi
fi

K=terminal; READY=0; THERE=0
if [ "$WINDOW" = "1" ]; then
  K=window
  # (this C library isn't the one the window is made for)
  if [ "${CHUCK_PORTABLE:-0}" = "1" ] || musl; then K=portable; fi
  # (an update leaves the kind that is there)
  case "$HERE" in *"(portable)"*) if [ "${CHUCK_DEPS:-1}" = "0" ]; then K=portable; fi ;; esac
fi
if [ -n "$COMMIT" ]; then
  if { [ "$COMMIT" = "$HAD" ] || { [ -n "$HAD" ] && [ -n "$NUMBER" ] && [ "$NUMBER" = "$(echo "$HERE" | cut -d' ' -f2)" ]; }; } && have_it; then
    # the newest that is ready is here already: nothing to download
    # (every change to Chuck has a number of its own, so the same number is the same Chuck)
    READY=1; THERE=1
  else
    step "getting Chuck ${NUMBER:-$(echo "$COMMIT" | cut -c1-12)}"
    if get_ready "$K"; then READY=1; ok "downloaded, and its checksum is right"; fi
    broken_off
  fi
fi

# ── what it uses ───────────────────────────────────────────────────────────
# Packages already here are left alone, and without any missing nothing asks
# for a password. One that a release doesn't have never stops the install.
if [ "$K" = "window" ] && [ "$READY" = "1" ] && ! starts window; then
  # the window uses the system's GTK: put in, where it is new enough
  case "$PM" in
    pacman) want "GTK 4 and libadwaita" gtk4 libadwaita adwaita-icon-theme ;;
    apt-get) if new_enough; then want "GTK 4 and libadwaita" libgtk-4-1 libadwaita-1-0 adwaita-icon-theme; fi ;;
    dnf|yum) want "GTK 4 and libadwaita" gtk4 libadwaita adwaita-icon-theme ;;
    zypper) want "GTK 4 and libadwaita" libgtk-4-1 libadwaita-1-0 adwaita-icon-theme ;;
  esac
  if ! starts window; then
    info "this system's GTK or C library is missing or older than the window needs: Chuck brings its own"
    K=portable; READY=0
  fi
fi
if [ "$K" = "portable" ] && [ "$READY" = "0" ] && [ -n "$COMMIT" ]; then
  if get_ready portable; then READY=1; fi
  broken_off
fi
if [ "$K" = "portable" ] && { [ "$READY" = "0" ] || ! starts portable; }; then
  if [ -x "${TMP}/portable/chuck" ]; then info "the window doesn't start here: $(why)"; fi
  if [ -n "$COMMIT" ]; then
    info "so this is the Chuck for the terminal, which does everything the window does"
    WINDOW=0; K=terminal; READY=0
    if get_ready terminal; then READY=1; fi
    broken_off
  fi
fi
if [ "$K" = "terminal" ] && [ "$READY" = "1" ] && ! starts terminal; then
  info "the ready-made Chuck doesn't start here: $(why)"
  READY=0
fi

# (for the screen: what takes its picture, what moves the mouse, and what reads the words on it)
if [ "$SESS" = "wayland" ] || [ -n "${WAYLAND_DISPLAY:-}" ]; then SHOT="grim ydotool"; else SHOT="scrot xdotool"; fi
case "${LC_ALL:-${LANG:-}}" in # (in the user's language too)
  de*) L=deu ;; fr*) L=fra ;; es*) L=spa ;; it*) L=ita ;; pt*) L=por ;; nl*) L=nld ;; pl*) L=pol ;; cs*) L=ces ;; ru*) L=rus ;; uk*) L=ukr ;;
  hr*) L=hrv ;; sl*) L=slv ;; sr*) L=srp ;; sv*) L=swe ;; tr*) L=tur ;; hu*) L=hun ;; ro*) L=ron ;; ja*) L=jpn ;; ko*) L=kor ;; *) L="" ;;
esac
case "$PM" in
  pacman) SHOT="$SHOT tesseract tesseract-data-eng ${L:+tesseract-data-$L}"; case "$DE" in *KDE*|*kde*|*lasma*) SHOT="$SHOT spectacle" ;; esac ;;
  dnf|yum) SHOT="$SHOT tesseract ${L:+tesseract-langpack-$L}" ;;
  apk) SHOT="$SHOT tesseract-ocr tesseract-ocr-data-eng ${L:+tesseract-ocr-data-$L}" ;;
  zypper) SHOT="$SHOT tesseract-ocr" ;; # (it spells the languages out: English there)
  *) SHOT="$SHOT tesseract-ocr ${L:+tesseract-ocr-$L}" ;;
esac
if [ "$WINDOW" != "1" ]; then SHOT=""; fi
ALL="what Chuck works with (git, PDFs, network and hardware tools, voice)"
# shellcheck disable=SC2086
case "$PM" in
  pacman) want "$ALL" git python polkit pciutils pacman-contrib pkgfile bubblewrap poppler espeak-ng alsa-utils yt-dlp whois bind traceroute wget \
            openbsd-netcat shellcheck ruff $SHOT
          if [ "${CHUCK_DEPS:-1}" != "0" ] && has pkgfile && [ ! -e /var/cache/pkgfile/core.files ]; then $ROOT pkgfile --update >/dev/null 2>&1 || true; fi ;;
  apt-get) want "$ALL" git python3-venv polkitd pkexec pciutils bubblewrap poppler-utils espeak-ng alsa-utils yt-dlp whois dnsutils traceroute wget \
             netcat-openbsd shellcheck procps $SHOT ;;
  dnf|yum) want "$ALL" git python3 polkit pciutils bubblewrap poppler-utils espeak-ng alsa-utils yt-dlp whois bind-utils traceroute wget nmap-ncat \
             ShellCheck procps-ng $SHOT ;;
  zypper) want "$ALL" git python3 polkit pciutils bubblewrap poppler-tools espeak-ng alsa-utils yt-dlp whois bind-utils traceroute wget ShellCheck \
            procps $SHOT ;;
  apk) want "$ALL" bash coreutils findutils grep procps git python3 polkit pciutils bubblewrap poppler-utils espeak-ng alsa-utils yt-dlp whois \
         bind-tools wget netcat-openbsd shellcheck $SHOT ;;
  xbps-install) want "$ALL" git python3 polkit pciutils bubblewrap poppler-utils espeak-ng alsa-utils yt-dlp whois bind-utils traceroute wget \
                  openbsd-netcat shellcheck $SHOT ;;
  eopkg) want "$ALL" git python3 polkit pciutils bubblewrap poppler-utils espeak-ng alsa-utils yt-dlp whois bind-utils wget shellcheck $SHOT ;;
  *) if [ "${CHUCK_DEPS:-1}" != "0" ]; then
       if [ "$PM" = "fixed" ]; then info "this system is put together as a whole, so nothing is added to it."
       else info "Chuck doesn't install software with this system's own tools."; fi
       miss=""
       for p in git python3 bwrap pdftotext espeak-ng yt-dlp tesseract; do has "$p" || miss="${miss} ${p}"; done
       if [ -n "$miss" ]; then info "Chuck works without them, but better with:${miss}"; fi
     fi ;;
esac

# ── Chuck ──────────────────────────────────────────────────────────────────
OK=0
if [ "$READY" = "1" ]; then
  cp "${TMP}/${K}"/assets/chucknorris-icon*.png "${ASSET_DIR}/" 2>/dev/null || true
  place "${TMP}/${K}/chuck"
else
  if [ -n "$COMMIT" ]; then info "there is no ready-made build that runs on this computer (${ARCH})"; fi
  from_source
fi
[ "$OK" = "1" ] || die "Chuck wasn't installed: ${WHY:-}"
# (GTK an earlier one brought)
for d in "${DATA_DIR}"/window/*; do
  if [ -d "$d" ] && [ "$d" != "${GTK_DIR:-}" ] && ! { [ -z "${GTK_DIR:-}" ] && [ "$K" = "portable" ]; }; then rm -rf "$d"; fi
done

# What "Chuck" opens: the menu entry and the `chucknorris` command are
# rewritten on every install, so nothing is left pointing at an old build.
cat > "$LAUNCH" <<EOF
#!/bin/sh
# Chuck, installed from the ${BRANCH} branch. Re-run the installer to update.
exec $(quoted "${BIN}/chuck") "\$@"
EOF
chmod +x "$LAUNCH"
# (as such a file wants a path that has more than letters in it)
EXEC="$(printf '%s' "$LAUNCH" | sed 's/\\/\\\\\\\\/g; s/["`$]/\\\\&/g; s/%/%%/g')"
case "$LAUNCH" in *[!A-Za-z0-9/._-]*) EXEC="\"${EXEC}\"" ;; esac
if [ "$WINDOW" = "1" ]; then
cat > "$DESKTOP" <<EOF
[Desktop Entry]
Type=Application
Name=Chuck
GenericName=AI Agent
Comment=An AI agent for your computer: ask for anything, it works until it is done
Exec=${EXEC} %F
Icon=org.thepriest.chucknorris
StartupWMClass=org.thepriest.chucknorris
Terminal=false
Categories=Utility;System;Development;
Keywords=assistant;agent;ai;code;fix;repair;health;phone;
StartupNotify=true
EOF
# "Ask Chuck" on the right mouse button of the file managers there are
"${BIN}/chuck" settle menus "$LAUNCH" >/dev/null 2>&1 || true
fi
# the separate entry an earlier build of this branch added
rm -f "${HOME}/.local/share/applications/org.thepriest.chuck.fleet.desktop"
update-desktop-database "${HOME}/.local/share/applications" 2>/dev/null || true
# KDE keeps its own menu cache: refresh it so the menu opens the new Chuck now
if has kbuildsycoca6; then kbuildsycoca6 >/dev/null 2>&1 || true; fi
if has kbuildsycoca5; then kbuildsycoca5 >/dev/null 2>&1 || true; fi
if [ -f "${ASSET_DIR}/chucknorris-icon.png" ]; then
  # install every generated size so the taskbar/dock picks a crisp one
  for SZ in 512 256 128 64 48 32; do
    IDIR="${HOME}/.local/share/icons/hicolor/${SZ}x${SZ}/apps"
    mkdir -p "$IDIR"
    SRC="${ASSET_DIR}/chucknorris-icon-${SZ}.png"
    if [ "$SZ" = "512" ]; then SRC="${ASSET_DIR}/chucknorris-icon.png"; fi
    if [ -f "$SRC" ]; then cp "$SRC" "${IDIR}/org.thepriest.chucknorris.png"; fi
  done
  # so that a new icon shows without logging out: GNOME looks at the folder's date, KDE waits for a word
  touch "${HOME}/.local/share/icons/hicolor" 2>/dev/null || true
  gtk-update-icon-cache -q -f -t "${HOME}/.local/share/icons/hicolor" 2>/dev/null || true
  if has dbus-send && [ -n "${DBUS_SESSION_BUS_ADDRESS:-}" ]; then dbus-send --session --type=signal /KIconLoader org.kde.KIconLoader.iconChanged int32:0 >/dev/null 2>&1 || true; fi
fi

case ":$PATH:" in *":${BIN}:"*) : ;; *)
  case "${SHELL:-}" in
    */fish) info "so that a terminal finds it:  fish_add_path ~/.local/bin" ;;
    */bash) rc=.bashrc ;; */zsh) rc=.zshrc ;; *) rc=.profile ;;
  esac
  if [ -n "${rc:-}" ]; then info "so that a terminal finds it, add this line to ~/${rc}:  export PATH=\"\$HOME/.local/bin:\$PATH\""; fi ;;
esac

# A Chuck window still open from before is the OLD version. A Rust one
# saves and stops cleanly on SIGTERM, so it is closed; an old Python one is
# asked about (its unsaved text could be lost), never killed unasked.
# (only one of the Chuck that was just replaced: another, somewhere else, is none of ours)
OLD_RUST=""; OLD_PY=""; OURS="$(cd "$BIN" && pwd -P)/chuck"
for d in /proc/[0-9]*; do
  [ -O "$d" ] || continue
  read -r name < "${d}/comm" 2>/dev/null || continue
  case "$name" in
    # a window is `chuck` with no arguments; `chuck run …` in a terminal is someone's job: left alone
    chuck) case "$(readlink "${d}/exe" 2>/dev/null)" in "$OURS" | "${OURS} (deleted)") : ;; *) continue ;; esac
      if [ "$(tr '\0' '\n' < "${d}/cmdline" 2>/dev/null | wc -l)" -le 1 ]; then OLD_RUST="${OLD_RUST} ${d#/proc/}"; fi ;;
    # only a Python running chucknorris.py, not anything that mentions it
    python*) case "$(tr '\0' '\n' < "${d}/cmdline" 2>/dev/null | sed -n 2p)" in *chucknorris.py) OLD_PY="${OLD_PY} ${d#/proc/}" ;; esac ;;
  esac
done
# reminders and scheduled jobs that run with the window closed: from the new build on
if has systemctl && systemctl --user is-active --quiet chuck-watch.service 2>/dev/null; then
  if systemctl --user restart chuck-watch.service 2>/dev/null; then info "background jobs now run in the new build"; fi
fi
if [ -n "$OLD_RUST" ]; then
  # shellcheck disable=SC2086
  if kill -TERM $OLD_RUST 2>/dev/null; then info "closed the Chuck window that was open (the previous build): open Chuck again"; fi
fi
if [ -n "$OLD_PY" ]; then
  ans="n"
  # only with a terminal to ask on (opening /dev/tty fails without one)
  if (exec 3<>/dev/tty) 2>/dev/null; then
    printf '%s  The old Chuck window (Python) is still open. Close it now? [Y/n] %s' "$c1" "$c0" > /dev/tty
    read -r ans < /dev/tty || ans="n"
    if [ -z "$ans" ]; then ans="y"; fi
  fi
  case "$ans" in
    y|Y|yes|YES) # shellcheck disable=SC2086
      if kill -TERM $OLD_PY 2>/dev/null; then info "closed the old Chuck window"; fi ;;
    *) info "the old Chuck window (Python) is still open: close it, then open Chuck — it will be the new one" ;;
  esac
else
  # the old Python app's code (an install from before Chuck was Rust): nothing runs it now
  rm -rf "$APP_DIR"
fi

# what opens, checked: the menu entry and `chucknorris` both reach the new binary
{ grep -qF "exec $(quoted "${BIN}/chuck")" "$LAUNCH" && { [ "$WINDOW" != "1" ] || grep -qF "Exec=${EXEC}" "$DESKTOP"; }; } \
  || die "the launcher wasn't written as expected (${LAUNCH}, ${DESKTOP})"

extras

printf '\n%s%s is installed.%s\n' "$c1" "$("${BIN}/chuck" version)" "$c0"
if [ "$WAS_HERE" = "1" ]; then
  info "open Chuck again: your conversations and settings are as they were"
elif [ "$WINDOW" = "1" ]; then
  info "open Chuck from your app menu, or run: chuck"
  info "the first screen asks for an AI key; in a terminal: chuck setup"
else
  info "connect it to an AI: chuck setup"
  info "then tell it what you want: chuck \"check this machine and fix what is wrong\""
fi
}

step(){ printf '%s▸ %s%s\n' "$c1" "$1" "$c0"; }
ok(){   printf '%s✓ %s%s\n' "$c2" "$1" "$c0"; }
info(){ printf '%s  %s%s\n' "$cd" "$1" "$c0"; }
die(){  printf '%s✗ %s%s\n' "${cr:-}" "$1" "${c0:-}" >&2; exit 1; }
has(){  command -v "$1" >/dev/null 2>&1; }
quoted(){ printf "'%s'" "$(printf '%s' "$1" | sed "s/'/'\\\\''/g")"; }
any(){  for f in "$@"; do if [ -e "$f" ]; then return 0; fi; done; return 1; }

# fetch <url> <file, or - for the screen> [seconds at most]: why not is in $TMP/why
fetch() {
  if has curl; then
    curl -fsSL --retry 2 ${3:+--max-time "$3"} "$1" -o "$2" 2>"${TMP}/why"
  else
    # (busybox's knows only some of the words GNU's does)
    if wget --help 2>&1 | grep -q -- --tries; then wget -q --tries=3 --timeout="${3:-60}" -O "$2" "$1" 2>"${TMP}/why"
    else wget -q -T "${3:-60}" -O "$2" "$1" 2>"${TMP}/why"; fi
  fi
}
why() { sed -n '/[^ ]/{s/^ *//;p;q;}' "${TMP}/why" 2>/dev/null | cut -c1-200; }
sum_of() {
  if has sha256sum; then sha256sum "$1"; elif has shasum; then shasum -a 256 "$1"; else openssl dgst -r -sha256 "$1"; fi | cut -d' ' -f1
}
musl() { # is that the C library here, and no other beside it?
  any /lib/ld-musl-* && ! any /lib64/ld-linux-* /lib/ld-linux-* /usr/lib/ld-linux-* /usr/lib64/ld-linux-* /lib/*-linux-gnu*/ld-linux-*
}
# a file `latest` names, its checksum right, unpacked: unpack <its beginning> <folder>
# (1: there is none for this computer. BROKEN says why one that is there couldn't be had)
BROKEN=""
unpack() {
  line="$(grep -E "^[0-9a-f]{64}  $1[0-9a-f]+\.tar\.gz$" "${TMP}/latest" | head -n 1)"
  [ -n "$line" ] || return 1
  name="${line##* }"
  if ! fetch "${BUILDS}/${name}" "${TMP}/${name}"; then full || BROKEN="the download broke off: $(why)"; return 1; fi
  if [ "$(sum_of "${TMP}/${name}")" != "${line%% *}" ]; then
    BROKEN="what was downloaded doesn't match its checksum, so it isn't used"
    return 1
  fi
  mkdir -p "$2" && gzip -dc "${TMP}/${name}" 2>"${TMP}/why" | tar -xf - -C "$2" 2>>"${TMP}/why" && rm -f "${TMP:?}/${name}" && return 0
  full || BROKEN="it couldn't be unpacked: $(why)"
  return 1
}
full() { # was it that? (a full disk has no room for the reason either)
  if [ "$(free_mb)" -ge 60 ]; then return 1; fi
  rm -rf "${TMP:?}"/*
  BROKEN="only $(free_mb) MB are free where ${HOME} is, and Chuck needs up to 250"
}
free_mb() { df -Pk "$TMP" 2>/dev/null | awk 'NR == 2 {n = int($4 / 1024)} END {print (NR < 2 ? 9999 : n)}'; }
broken_off() { if [ -n "$BROKEN" ]; then die "Chuck wasn't installed: ${BROKEN}. What was here before is as it was: run this again"; fi; }
# get_ready window|portable|terminal: in $TMP/<kind>, ready to start
get_ready() {
  if [ -z "$COMMIT" ]; then return 1; fi
  if [ -x "${TMP}/$1/chuck" ]; then return 0; fi
  unpack "chuck-$1-${ARCH}-" "${TMP}/$1" && [ -x "${TMP}/$1/chuck" ] || return 1
  if [ "$1" = "portable" ]; then
    # GTK and all it needs, in a folder of its own: fetched once, and again only when it is another one
    want_gtk="$(cat "${TMP}/portable/gtk")"
    GTK_DIR="${DATA_DIR}/window/${want_gtk}"
    if [ ! -f "${GTK_DIR}/whole" ]; then
      step "getting the GTK that goes with it (about 40 MB, once)"
      rm -rf "$GTK_DIR"
      if ! { unpack "chuck-gtk-${ARCH}-" "$GTK_DIR" && touch "${GTK_DIR}/whole"; }; then rm -rf "$GTK_DIR"; return 1; fi
    fi
    # where that is, is written into the program
    mv "${TMP}/portable/chuck" "${TMP}/portable/chuck.in"
    for ld in "$GTK_DIR"/ld-linux*; do
      "$ld" --library-path "$GTK_DIR" "${TMP}/portable/chuck.in" settle "${TMP}/portable/chuck.in" "$GTK_DIR" "${TMP}/portable/chuck" 2>"${TMP}/why" || return 1
    done
  fi
}
starts() { "${TMP}/$1/chuck" version >/dev/null 2>"${TMP}/why"; }
# have_it: the one that is installed is of this kind and starts (then it is the "download")
have_it() {
  case "$HERE" in
    *"(terminal)"*) [ "$K" = "terminal" ] || return 1 ;; *"(portable)"*) [ "$K" = "portable" ] || return 1 ;; "chuck "*) [ "$K" = "window" ] || return 1 ;; *) return 1 ;;
  esac
  mkdir -p "${TMP}/${K}" && cp "${BIN}/chuck" "${TMP}/${K}/chuck"
}

want() { # want <what for> <package>…: install those that are missing
  what="$1"; shift
  if [ "${CHUCK_DEPS:-1}" = "0" ]; then return 0; fi
  miss=""
  case "$PM" in
    pacman) miss="$(pacman -T "$@" 2>/dev/null | tr '\n' ' ')" ;;
    apt-get) for p in "$@"; do dpkg-query -W -f='${Status}' "$p" 2>/dev/null | grep -q 'ok installed' || miss="${miss} ${p}"; done ;;
    dnf|yum|zypper) for p in "$@"; do rpm -q --whatprovides "$p" >/dev/null 2>&1 || miss="${miss} ${p}"; done ;;
    apk) for p in "$@"; do apk info -e "$p" >/dev/null 2>&1 || miss="${miss} ${p}"; done ;;
    xbps-install) for p in "$@"; do xbps-query "$p" >/dev/null 2>&1 || miss="${miss} ${p}"; done ;;
    eopkg) for p in "$@"; do eopkg info --short "$p" 2>/dev/null | grep -q '^i' || miss="${miss} ${p}"; done ;;
  esac
  case "$miss" in *[!\ ]*) ;; *) return 0 ;; esac
  if [ "$MAY" = "0" ]; then
    info "there is neither sudo nor doas here, so this is left to whoever looks after this computer:${miss}"
    return 0
  fi
  step "installing ${what}"
  # shellcheck disable=SC2086
  case "$PM" in
    # -Syu, never -Sy: a bare -Sy installs against a freshly-synced database
    # without upgrading, which is the partial-upgrade footgun the app itself
    # rewrites away. The installer must not do what the app forbids.
    pacman) $ROOT pacman -Syu --needed --noconfirm $miss || couldnt "$miss" ;;
    apt-get)
      if [ -z "$FRESH" ]; then $ROOT apt-get update -qq || true; FRESH=1; fi
      there=""
      for p in $miss; do if [ -n "$(apt_version "$p")" ]; then there="${there} ${p}"; fi; done
      if [ -n "$there" ]; then $ROOT env DEBIAN_FRONTEND=noninteractive apt-get install -y -qq $there >/dev/null || couldnt "$there"; fi ;;
    dnf) # (each generation has its own word for "leave out what you don't have")
      if dnf --version 2>/dev/null | grep -q dnf5; then skip="--skip-unavailable"; else skip="--setopt=strict=0"; fi
      $ROOT dnf install -y -q "$skip" $miss 2>"${TMP}/why" || couldnt "$miss" ;;
    yum) $ROOT yum install -y -q --skip-broken $miss >/dev/null 2>"${TMP}/why" || couldnt "$miss" ;;
    zypper) each zypper -n -q install ;;
    apk) each apk add -q ;;
    xbps-install) $ROOT xbps-install -Sy >/dev/null 2>&1 || true; each xbps-install -y ;;
    eopkg) each eopkg install -y ;;
  esac
  return 0
}
couldnt() { info "${PM} couldn't install:$(echo " $1" | tr -s ' ')$(why | sed 's/^/ (/;s/$/)/')"; rm -f "${TMP}/why"; }
each() { # all of $miss with this command, or if it doesn't take them together, one after the other
  # shellcheck disable=SC2086
  if $ROOT "$@" $miss >/dev/null 2>&1; then return 0; fi
  bad=""
  for p in $miss; do $ROOT "$@" "$p" >/dev/null 2>"${TMP}/why" || bad="${bad} ${p}"; done
  if [ -n "$bad" ]; then couldnt "$bad"; fi
}
apt_version() { # the version apt would install (nothing: it has none)
  apt-cache policy "$1" 2>/dev/null | awk '/Candidate:/ && $2 != "(none)" {print $2}'
}
new_enough() { # does this release have a libadwaita the window can use?
  if [ "${CHUCK_DEPS:-1}" = "0" ] || [ "$MAY" = "0" ]; then return 1; fi
  v="$(apt_version libadwaita-1-0)"
  if [ -z "$v" ] && [ -z "$FRESH" ]; then $ROOT apt-get update -qq || true; FRESH=1; v="$(apt_version libadwaita-1-0)"; fi
  [ -n "$v" ] && dpkg --compare-versions "$v" ge 1.5
}

place() { # replace, never swap under a running copy: a new file, then a rename
  cp "$1" "${BIN}/.chuck.new" && chmod 755 "${BIN}/.chuck.new" && mv -f "${BIN}/.chuck.new" "${BIN}/chuck" || die "can't write ${BIN}/chuck"
  # which commit this is, so Chuck can tell when a newer one is out
  if [ -n "$COMMIT" ]; then printf '%s\n' "$COMMIT" > "${DATA_DIR}/rust-commit"; else rm -f "${DATA_DIR}/rust-commit"; fi
  OK=1
  if [ -n "$COMMIT" ] && { [ "$COMMIT" = "$HAD" ] || [ "$THERE" = "1" ]; }; then
    ok "you have the newest that is ready: $("${BIN}/chuck" version)"
  else
    ok "$("${BIN}/chuck" version) installed"
  fi
  being_tested || true
}
# Every version is built and tested before it is handed out, which takes a while:
# someone who comes for the newest hears that it is on its way.
being_tested() {
  if [ "$READY" != "1" ] || [ "${CHUCK_DEPS:-1}" = "0" ]; then return 0; fi
  fetch "https://api.github.com/repos/${REPO}/actions/runs?branch=${BRANCH}&event=push&per_page=1" "${TMP}/runs" 8 || return 0
  sha="$(grep -o '"head_sha": *"[0-9a-f]*"' "${TMP}/runs" | head -n 1 | sed 's/.*"\([0-9a-f]*\)"$/\1/')"
  if [ "${#sha}" != "40" ] || [ "$sha" = "$COMMIT" ]; then return 0; fi
  grep -o '"status": *"[a-z_]*"' "${TMP}/runs" | head -n 1 | grep -qE 'in_progress|queued|pending|waiting' || return 0
  new=""
  if fetch "https://raw.githubusercontent.com/${REPO}/${sha}/Cargo.toml" "${TMP}/toml" 8; then new="$(sed -n 's/^version = "\([0-9][0-9A-Za-z.-]*\)"$/\1/p' "${TMP}/toml" | head -n 1)"; fi
  # (busybox reads a date only without its T and Z)
  began="$(grep -o '"run_started_at": *"[0-9TZ:-]*"' "${TMP}/runs" | head -n 1 | sed 's/.*"\([0-9-]*\)T\([0-9:]*\)Z"$/\1 \2/')"
  now="$(date +%s)"; then="$(date -u -d "${began:-x}" +%s 2>/dev/null || echo "$now")"
  left=$(( 10 - (now - then) / 60 ))
  if [ "$left" -lt 2 ]; then left=2; fi
  if [ "$left" -gt 10 ]; then left=10; fi
  info "${new:+Chuck }${new:-a newer one} came out moments ago and is being tested: ready in about ${left} minutes"
  if [ "$WINDOW" = "1" ]; then info "Chuck shows it on the left then, and one click puts it in"; else info "then: chuck update"; fi
  # (so that the window looks for it at its next start, and again when it should be there)
  rm -f "${HOME}/.config/chucknorris/rust-update.json"
}

# Where no ready-made one runs, or it was asked for: built here.
from_source() {
  step "getting Chuck's source"
  mkdir -p "${TMP}/src"
  # the branch's newest commit, asked first so the archive is exactly that commit
  if [ -z "$COMMIT" ] && fetch "https://api.github.com/repos/${REPO}/commits/${BRANCH}" "${TMP}/commit" 20; then
    COMMIT="$(grep -o '"sha": *"[0-9a-f]*"' "${TMP}/commit" | head -n 1 | sed 's/.*"\([0-9a-f]*\)"$/\1/')"
  fi
  if [ "${#COMMIT}" != "40" ]; then COMMIT=""; fi
  if [ -n "$SELF_DIR" ]; then
    SRC="$SELF_DIR"                               # running from a clone
    COMMIT="$(git -C "$SELF_DIR" rev-parse HEAD 2>/dev/null || true)"
  else
    # ONE archive of the branch, so every file comes from the same commit
    fetch "https://codeload.github.com/${REPO}/tar.gz/${COMMIT:-refs/heads/${BRANCH}}" "${TMP}/src.tar.gz" && gzip -dc "${TMP}/src.tar.gz" | tar -xf - -C "${TMP}/src" || true
    SRC="$(find "${TMP}/src" -mindepth 1 -maxdepth 1 -type d | head -n 1)"
    { [ -n "$SRC" ] && [ -f "${SRC}/Cargo.toml" ] && [ -d "${SRC}/crates/chuck" ]; } \
      || die "couldn't download Chuck's source (https://codeload.github.com/${REPO}): check the connection and run the installer again"
  fi
  cp "$SRC"/assets/chucknorris-icon*.png "${ASSET_DIR}/" 2>/dev/null || true
  ok "source ready${COMMIT:+ ($(echo "$COMMIT" | cut -c1-12))}"

  RUST_MIN="1.88.0"     # what its dependencies need (Cargo.toml's rust-version)
  case "$PM" in
    pacman) want "a C compiler" gcc pkgconf ;;
    apt-get) want "a C compiler" build-essential pkg-config; if [ "$WINDOW" = "1" ]; then want "GTK's development files" libgtk-4-dev libadwaita-1-dev; fi ;;
    dnf|yum|zypper) want "a C compiler" gcc pkgconf-pkg-config; if [ "$WINDOW" = "1" ]; then want "GTK's development files" gtk4-devel libadwaita-devel; fi ;;
    apk) want "a C compiler" build-base pkgconf; if [ "$WINDOW" = "1" ]; then want "GTK's development files" gtk4.0-dev libadwaita-dev; fi ;;
    xbps-install) want "a C compiler" base-devel pkg-config; if [ "$WINDOW" = "1" ]; then want "GTK's development files" gtk4-devel libadwaita-devel; fi ;;
  esac
  # too old for the window: the terminal one needs none of it
  if [ "$WINDOW" = "1" ] && { ! pkg-config --atleast-version=4.14 gtk4 2>/dev/null || ! pkg-config --atleast-version=1.5 libadwaita-1 2>/dev/null; }; then
    info "to build the window, GTK 4.14+ and libadwaita 1.5+ are needed (found GTK $(pkg-config --modversion gtk4 2>/dev/null || echo none), libadwaita $(pkg-config --modversion libadwaita-1 2>/dev/null || echo none)): the Chuck for the terminal instead"
    WINDOW=0
  fi
  step "building Chuck from the source (a few minutes the first time)"
  # shellcheck disable=SC1091
  if [ -f "${HOME}/.cargo/env" ]; then . "${HOME}/.cargo/env"; fi
  # rustup with no toolchain, or one that's too old: bring stable up to date
  # (installing the distro's `rust` next to rustup would conflict)
  if ! cargo_ok && has rustup; then
    info "updating Rust with rustup (Chuck needs ${RUST_MIN} or newer)"
    rustup toolchain install stable --profile minimal >/dev/null 2>&1 || rustup update stable >/dev/null 2>&1 || true
    rustup default stable >/dev/null 2>&1 || true
  fi
  if ! cargo_ok && ! has rustup; then
    # the distro's Rust is missing or too old: the official rustup,
    # downloaded to a file first (never piped into a shell), user-local only
    info "Rust ${RUST_MIN}+ not found: installing it with rustup into ~/.cargo"
    if fetch https://sh.rustup.rs "${TMP}/rustup-init.sh" && sh "${TMP}/rustup-init.sh" -y --profile minimal --no-modify-path >/dev/null; then
      # shellcheck disable=SC1091
      . "${HOME}/.cargo/env"
    fi
  fi
  if ! cargo_ok; then
    WHY="Rust ${RUST_MIN} or newer couldn't be installed (cargo: $(cargo --version 2>/dev/null || echo none))"
    return 0
  fi
  TARGET="${HOME}/.cache/chuck/cargo-target"
  LOG="${DATA_DIR}/rust-build.log"
  FEATURES=""
  if [ "$WINDOW" != "1" ]; then FEATURES="--no-default-features"; fi
  # shellcheck disable=SC2086
  if ( cd "$SRC" && CARGO_NET_RETRY=5 CARGO_TARGET_DIR="$TARGET" cargo build --release --locked -p chuck $FEATURES >"$LOG" 2>&1 ) && "${TARGET}/release/chuck" version >/dev/null 2>&1; then
    place "${TARGET}/release/chuck"
  else
    WHY="the build failed. The last lines of ${LOG}:
$(grep -E '^error' -A6 "$LOG" 2>/dev/null | head -n 20 | grep . || tail -n 15 "$LOG")"
  fi
}
cargo_ok() {
  has cargo || return 1
  v="$(cargo --version 2>/dev/null | awk '{print $2}' | sed 's/-.*//')"
  [ -n "$v" ] && [ "$(printf '%s\n%s\n' "$v" "$RUST_MIN" | sort -t. -k1,1n -k2,2n -k3,3n | head -n 1)" = "$RUST_MIN" ]
}

# ── the extras ─────────────────────────────────────────────────────────────
# Chuck is there and opens; what follows makes it better, and stopping it
# (Ctrl-C) leaves everything above in place.
extras() {
  CAMOUFOX="${CHUCK_CAMOUFOX:-1}"; VOICE="${CHUCK_VOICE:-1}"
  if musl && { [ "$CAMOUFOX" = "1" ] || [ "$VOICE" = "1" ]; }; then
    # (their makers publish them for the other C library only)
    info "the natural voice and the browser for pages that turn bots away don't exist for this system's C library (musl)"
    CAMOUFOX=0; VOICE=musl
  elif [ "$ARCH" != "x86_64" ] && [ "$ARCH" != "aarch64" ]; then
    CAMOUFOX=0; VOICE=0
  fi
  if [ "$CAMOUFOX" = "1" ] || [ "$VOICE" = "1" ]; then
    printf '\n%s%s%s\n' "$c1" "Chuck is ready: you can open it now. The rest is extras (Ctrl-C skips them)." "$c0"
  fi
  if ! has ruff && [ "${CHUCK_DEPS:-1}" != "0" ] && has pip; then pip install --user --break-system-packages ruff >/dev/null 2>&1 || true; fi

  # Camoufox: a Firefox build sites can't tell from a person, the browser Chuck
  # reads blocked pages with. In an environment of its own (no system Python is
  # touched). Set up once: an install or update finds it ready and leaves it
  # alone (upgrading the package would make it want a different browser build,
  # which it would then try to download on every page Chuck reads).
  # CHUCK_CAMOUFOX=0 skips it; CHUCK_CAMOUFOX_UPGRADE=1 moves it to the newest release.
  CF="${DATA_DIR}/camoufox"
  CF_LOG="${DATA_DIR}/camoufox-setup.log"
  if [ "$CAMOUFOX" = "1" ]; then
    if cf_ready && [ "${CHUCK_CAMOUFOX_UPGRADE:-0}" != "1" ]; then
      info "Camoufox: already set up"
    elif ! has python3; then
      info "Camoufox (the browser for pages that turn bots away) needs Python 3, which isn't here"
    else
      step "setting up Camoufox (the browser for pages that turn bots away; about 300 MB, once)"
      : >"$CF_LOG"
      cf_ok=1
      if [ ! -x "${CF}/bin/python" ]; then
        case "$PM" in
          apt-get) want "what that browser needs" libgtk-3-0 libgtk-3-0t64 libdbus-glib-1-2 libxt6 libxt6t64 libasound2 libasound2t64 libnss3 ;;
          pacman) want "what that browser needs" gtk3 dbus-glib libxt nss alsa-lib ;;
          dnf|yum) want "what that browser needs" gtk3 dbus-glib libXt alsa-lib nss ;;
          zypper) want "what that browser needs" libgtk-3-0 libdbus-glib-1-2 libXt6 libasound2 mozilla-nss ;;
          xbps-install) want "what that browser needs" gtk+3 dbus-glib libXt nss alsa-lib ;;
        esac
        { python3 -m venv "$CF" && "${CF}/bin/python" -m pip install -q -U pip; } >>"$CF_LOG" 2>&1 || cf_ok=0
      fi
      if [ "$cf_ok" = "1" ]; then
        if [ "${CHUCK_CAMOUFOX_UPGRADE:-0}" = "1" ]; then
          "${CF}/bin/python" -m pip install -q -U 'camoufox[geoip]' >>"$CF_LOG" 2>&1 || cf_ok=0
        elif ! "${CF}/bin/python" -c "import camoufox" >/dev/null 2>&1; then
          "${CF}/bin/python" -m pip install -q 'camoufox[geoip]' >>"$CF_LOG" 2>&1 || cf_ok=0
        fi
      fi
      # the browser build this package pairs with (and its add-on): only when it isn't there
      if [ "$cf_ok" = "1" ] && ! cf_ready; then "${CF}/bin/python" -m camoufox fetch >>"$CF_LOG" 2>&1 || true; fi
      if cf_ready; then
        ok "Camoufox ready"
      elif [ "$cf_ok" = "1" ]; then
        info "Camoufox is installed, but its browser didn't download (see ${CF_LOG}). Later: ${CF}/bin/python -m camoufox fetch"
      else
        info "Camoufox couldn't be set up (see ${CF_LOG}): Chuck uses Brave, Chromium or Chrome instead"
      fi
    fi
  fi
  found=""
  for b in brave brave-browser chromium chromium-browser google-chrome google-chrome-stable microsoft-edge vivaldi; do
    if has "$b"; then found="$b"; break; fi
  done
  if [ -n "$found" ]; then
    info "browser: ${found} (Chuck checks pages with it, and reads those that need JavaScript)"
  else
    info "no Brave, Chromium or Chrome here: Chuck can't check pages or read those that need JavaScript until there is one"
  fi

  # The natural voice (Kokoro) and voice input (Moonshine): both run on this
  # machine, in a private venv, set up by Chuck itself (`chuck voice install`,
  # also Settings › Voice › Set up). Safe to re-run: nothing whole is fetched twice.
  if [ "$VOICE" = "1" ]; then
    if "${BIN}/chuck" voice ready >/dev/null 2>&1; then
      info "voice: already set up"
    else
      step "setting up the natural voice and voice input (about 600 MB once; both run on this computer)"
      info "CHUCK_VOICE=0 skips it; chuck voice install does it later"
      "${BIN}/chuck" voice install || info "the voice isn't set up yet: Settings › Voice › Set up, or: chuck voice install"
    fi
  elif [ "$VOICE" = "0" ]; then
    info "voice: skipped (CHUCK_VOICE=0). chuck voice install sets it up"
  fi
}
# is the package there with the browser build it pairs with? (looks only: downloads nothing)
cf_ready() {
  [ -x "${CF}/bin/python" ] && "${CF}/bin/python" - >/dev/null 2>&1 <<'PY'
from camoufox.pkgman import camoufox_path, launch_path
path = camoufox_path(download_if_missing=False)
try:
    launch_path(path)
except TypeError:
    launch_path()
PY
}

main "$@"
