#!/bin/sh
# What a job finds as `sudo` where there is none, or where this user may not use it: the same words, by way of what
# this computer has. CHUCK_ROOT says which: `direct` (it is root already), `doas`, or `su` (see root.rs).
u= shell=
while [ $# -gt 0 ]; do
    case $1 in
        --) shift; break ;;
        -u | --user) u=${2-}; shift 2 2>/dev/null || shift ;;
        --user=*) u=${1#--user=}; shift ;;
        -u?*) u=${1#-u}; shift ;;
        -g | -h | -p | -C | -D | -R | -T | -U | -r | -t | --group | --host | --prompt | --close-from | --chdir | --chroot | --command-timeout | --other-user | --role | --type) shift 2 2>/dev/null || shift ;;
        -i | -s | --login | --shell) shell=1; shift ;;
        -*) shift ;;
        *) break ;;
    esac
done
if [ $# = 0 ]; then
    # (`sudo -v` asks for nothing more than the yes that is there)
    [ -n "$shell" ] || exit 0
    set -- "${SHELL:-/bin/sh}"
fi
# (somebody else, from root: `runuser` asks nobody and takes also those who may not log in, as sudo does)
case $u in \#*) u=$(id -un "${u#?}" 2>/dev/null || sed -n "s/^\([^:]*\):[^:]*:${u#?}:.*/\1/p" /etc/passwd) ;; esac
if [ -n "$u" ] && [ "$u" != root ]; then
    if command -v runuser >/dev/null 2>&1; then set -- runuser -u "$u" -- env "$@"
    elif command -v su >/dev/null 2>&1; then set -- su -s /bin/sh -c 'exec env "$@"' -- "$u" sudo "$@"
    else set -- chroot --userspec="$u" --skip-chdir / env "$@"; fi
fi
# (as with sudo's own `secure_path`, root finds the system's programs before any the user has put somewhere)
sys=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
me=${0%/*}
PATH=$me:$sys:$PATH
# (one inside another: it is root by then)
if [ "$CHUCK_ROOT" = direct ] || [ "$(id -u)" = 0 ]; then exec env "$@"; fi
# One asks at a time (`doas` reads the password letter by letter: of two, each would get half of it): from here until
# it is root, or gives up.
turn=${CHUCK_TURN:-/dev/null/none} n=0
until ln -s $$ "$turn" 2>/dev/null; do
    n=$((n+1)); [ $n -lt 300 ] || rm -f "$turn"; [ $n -lt 302 ] || break
    sleep 0.05 2>/dev/null || sleep 1
done
if [ "$CHUCK_ROOT" = doas ]; then
    doas sh -c 'rm -f "$1"; export PATH="$2"; shift 2; exec env "$@"' sudo "$turn" "$PATH" "$@"
else
    # (`su` asks on the terminal, and gets the password there; the command has the input, output and errors it would
    # have had. The options of `su` end before the command's own words. In a shell of its own, so that nothing but
    # `su` has the terminal open: while something else could read there, nothing is typed)
    ( exec su -s /bin/sh -c 'rm -f "$1"; export PATH="$2"; shift 2; exec env "$@" <&3 2>&4 3<&- 4>&-' -- root sudo "$turn" "$PATH" "$@" 3<&0 4>&2 </dev/tty 2>/dev/tty )
fi
c=$?
[ "$(readlink "$turn" 2>/dev/null)" != $$ ] || rm -f "$turn"
exit $c
