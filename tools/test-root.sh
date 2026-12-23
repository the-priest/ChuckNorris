#!/bin/sh
# Tries, for real, every way Chuck becomes root on a computer (crates/chuck-runtime/tests/root.rs): sudo with a password
# and without, doas with and without, su with root's own password, and root itself with none of them there.
# It makes a user, gives root a password and says who may do what: for a container or CI, never for a computer that is
# in use. To be run as root, with the compiled test as its argument (cargo test -p chuck-runtime --test root --no-run).
# (It deletes nothing: what it makes in the temp folder goes with the container.)
set -eu
t=$1
[ "$(id -u)" = 0 ] || { echo "run it as root, in a container" >&2; exit 2; }
[ -n "${CI:-}${CHUCK_IN_A_CONTAINER:-}" ] || { echo "this changes who may do what on this computer: only in a container (CHUCK_IN_A_CONTAINER=1)" >&2; exit 2; }
pw="pw-$(od -An -N6 -tx1 /dev/urandom | tr -d ' \n')"
w=$(mktemp -d); chmod 755 "$w"; cp "$t" "$w/root-test"; chmod 755 "$w/root-test"
u=chucktest
if ! id "$u" >/dev/null 2>&1; then useradd -m "$u" 2>/dev/null || adduser -D "$u"; fi
printf '%s:%s\nroot:%s\n' "$u" "$pw" "$pw" | chpasswd 2>/dev/null
# (some small images have a chpasswd that says yes and does nothing)
if ! grep -q '^root:\$' /etc/shadow; then
    h=$(openssl passwd -6 "$pw" 2>/dev/null || busybox mkpasswd -m sha512 "$pw" 2>/dev/null || /x/busybox mkpasswd -m sha512 "$pw")
    sed -i "s#^\(root\|$u\):[^:]*:#\1:$h:#" /etc/shadow
fi
have() { command -v "$1" >/dev/null 2>&1; }
# (to be that user for a test: a system may have only one of these)
if have su; then become="su $u -s /bin/sh -c"; else become="sudo -u $u sh -c"; fi
n=0
# try <user> <how> <which of sudo, doas and su it finds>…: in a folder of its own, with a PATH that has only these of them
try() {
    who=$1; how=$2; shift 2
    n=$((n+1)); at="$w/$n"; mkdir "$at" "$at/bin" "$at/tmp"; chown "$who" "$at/tmp"
    for d in /usr/local/sbin /usr/local/bin /usr/sbin /usr/bin /sbin /bin; do
        for f in "$d"/*; do
            b=${f##*/}
            case $b in sudo | doas | su | '*') continue ;; esac
            [ -e "$at/bin/$b" ] || ln -s "$f" "$at/bin/$b" 2>/dev/null || true
        done
    done
    for b in "$@"; do ! have "$b" || ln -s "$(command -v "$b")" "$at/bin/$b"; done
    echo "── $how${*:+, with $*}"
    if [ "$who" = root ]; then
        env CHUCK_TEST_ROOT="$how" CHUCK_TEST_PASSWORD="$pw" PATH="$at/bin" TMPDIR="$at/tmp" "$w/root-test" --nocapture
    else
        $become "cd '$at/tmp' && CHUCK_TEST_ROOT='$how' CHUCK_TEST_PASSWORD='$pw' PATH='$at/bin' TMPDIR='$at/tmp' '$w/root-test' --nocapture" < /dev/null
    fi
}
if have su && [ -u "$(readlink -f "$(command -v su)")" ]; then try "$u" su su; fi
if have sudo; then
    # (not on sudo's list yet: root's own password, by way of su)
    : > /etc/sudoers.d/chucktest; chmod 440 /etc/sudoers.d/chucktest
    if have su; then try "$u" barred sudo su; fi
    echo "$u ALL=(ALL:ALL) ALL" > /etc/sudoers.d/chucktest
    try "$u" sudo sudo su
    echo "$u ALL=(ALL:ALL) NOPASSWD: ALL" > /etc/sudoers.d/chucktest
    try "$u" sudo-free sudo su
fi
if have doas; then
    echo "permit $u" > /etc/doas.conf; chmod 400 /etc/doas.conf
    try "$u" doas doas su
    echo "permit nopass $u" > /etc/doas.conf
    try "$u" doas-free doas su
fi
try root direct su
echo "$n ways to be root, all fine"
