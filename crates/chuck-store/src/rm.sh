#!/bin/sh
# What the programs of a job find as `rm`. Whatever it takes away outside the reach of Undo is kept for a
# month first: a second name for the same data, which costs neither time nor room (see kept.rs). Then it is
# rm's own turn, with the very same words. Where nothing can be kept, nothing is deleted: the user is asked.
real=${CHUCK_RM:-/bin/rm} k=$CHUCK_KEPT
[ -n "$k" ] && [ -d "$k" ] && [ ! -e "$k/by" ] || exec "$real" "$@"
unset CDPATH
slot= was= last= p= no= n=0 opts=1
mac=; [ ! -d /System/Library ] || mac=1

# all of it a second time without its data a second time. (A Mac's folders can't be linked, but its disks clone: both share
# what is in them. Onto another disk that is a copy, so there it is only a little)
twice() {
    [ -n "$mac" ] || { xargs -0 cp -al -t "$slot/is" < "$slot/all"; return; }
    : > "$slot/copied"
    # (when the copies were made says nothing, so it is asked now: is there a file in it that is older than the job?)
    [ -n "$(xargs -0 sh -c 'find "$@" -type f -exec /usr/bin/stat -f %FB {} +' sh < "$slot/all" 2> /dev/null | LC_ALL=C awk -v t="${CHUCK_SINCE:-0}" '$1 + 0 < t + 0 { print; exit }')" ] || : > "$slot/own"
    how=-ac
    if [ "$(/usr/bin/stat -f %d "${was:-/}")" != "$(/usr/bin/stat -f %d "$slot")" ]; then
        how=-a
        kb=$(xargs -0 du -sk < "$slot/all" 2> /dev/null | awk '{ s += $1 } END { printf "%d", s }')
        [ "${kb:-0}" -le "${CHUCK_COPY:-204800}" ] || { echo "too big" >&2; return 1; }
    fi
    xargs -0 sh -c 'how=$1 to=$2; shift 2; exec /bin/cp "$how" -- "$@" "$to/"' sh "$how" "$slot/is" < "$slot/all"
}

# what is on the list, into its place: linked, or cloned, or (a little of it) copied
put() {
    [ -n "$slot" ] || return 0
    t=0 had=
    while :; do
        err=$(export LC_ALL=C; twice 2>&1) && return
        "$real" -rf "$slot/is"; mkdir "$slot/is"
        # (BusyBox's cp doesn't always say that something was gone)
        case $err in '' | *'No such file'*) ;; *) break ;; esac
        # (another program took some of it away meanwhile: that one has kept it. For as long as it gets less, it isn't done)
        now=$(xargs -0 sh -c 'find "$@" 2> /dev/null' sh < "$slot/all" | wc -l)
        [ "$now" -lt "${had:-0}" ] || t=$((t + 1))
        [ $t -le 8 ] || break
        [ $t -lt 3 ] || sleep 0.1 2> /dev/null || sleep 1
        had=$now
        xargs -0 sh -c 'for a do [ -e "$a" ] || [ -L "$a" ] && printf "%s\0" "$a"; done; :' sh < "$slot/all" > "$slot/left"
        mv "$slot/left" "$slot/all"
        [ -s "$slot/all" ] || { "$real" -rf "$slot"; return 0; }
    done
    [ -z "$mac" ] || { "$real" -rf "$slot"; no=1; return; }
    # (a copy's own date of birth says nothing about what it is a copy of)
    : > "$slot/copied"
    xargs -0 cp -a --reflink=always -t "$slot/is" < "$slot/all" 2> /dev/null && return
    "$real" -rf "$slot/is"; mkdir "$slot/is"
    kb=$(xargs -0 du -sk < "$slot/all" 2> /dev/null | awk '{ s += $1 } END { printf "%d", s }')
    [ "${kb:-0}" -le "${CHUCK_COPY:-204800}" ] && xargs -0 cp -a -t "$slot/is" < "$slot/all" 2> /dev/null && return
    "$real" -rf "$slot"
    no=1
}

for a do
    if [ $opts = 1 ]; then
        case $a in --) opts=0; continue ;; -?*) continue ;; esac
    fi
    [ -e "$a" ] || [ -L "$a" ] || continue
    while :; do case $a in ?*/) a=${a%/} ;; *) break ;; esac; done
    case $a in */*) d=${a%/*} b=${a##*/} ;; *) d=. b=$a ;; esac
    case $b in '' | . | ..) continue ;; esac
    if [ "$d" != "$last" ] || [ -z "$last" ]; then
        last=$d
        at=$(cd -P -- "${d:-/}" 2> /dev/null && pwd -P; echo x)
        at=${at%?x} at=${at%/}
    fi
    [ "$at/$b" = "$p" ] && continue
    p=$at/$b
    case $p in
        # made again by itself, or thrown away already
        */.cache | */.cache/* | */node_modules | */node_modules/* | */__pycache__ | */__pycache__/* | *.pyc) continue ;;
        */.local/share/Trash | */.local/share/Trash/* | */.Trash-*/* | */.Trash | */.Trash/* | */Library/Caches/* | "${k%/*}"/*) continue ;;
        "$CHUCK_HOME"/*) ;;
        /tmp/* | /var/tmp/* | /dev/* | /proc/* | /sys/* | /run/* | /var/cache/* | /var/log/*) continue ;;
        /private/tmp/* | /private/var/tmp/* | /private/var/folders/* | /private/var/log/*) continue ;;
    esac
    if [ -d "$p" ] && [ ! -L "$p" ]; then
        [ -e "$p/CACHEDIR.TAG" ] || [ -e "$p/pyvenv.cfg" ] || [ -e "$p/.rustc_info.json" ] && continue
        # (Chuck's own things are in there, and what is kept)
        case $k/ in "$p"/*) no=1; continue ;; esac
    fi
    if [ -n "$CHUCK_PROJECT" ]; then
        # in the project Undo has all of it, but the history of a repository
        case $p in "$CHUCK_PROJECT" | "$CHUCK_PROJECT"/*)
            [ "$b" = .git ] || [ -d "$p" ] && [ ! -L "$p" ] \
                && [ -n "$(find "$p" -name node_modules -prune -o -name .git -print 2> /dev/null | head -n 1)" ] || continue ;;
        esac
    fi
    if [ "$at" != "$was" ] || [ -z "$slot" ]; then
        put
        n=$((n + 1)) was=$at slot=$k/$$.$n
        mkdir "$slot" "$slot/is" || exec "$real" "$@"
        printf %s "${at:-/}" > "$slot/path"
    fi
    printf '%s\0' "$p" >> "$slot/all"
done
put
if [ -n "$no" ] && [ -z "$CHUCK_KEPT_OR_NOT" ]; then
    printf '%s\0' "$@" > "$k/no.$$"
    pwd -P > "$k/no.$$.at"
    echo "Chuck: nothing deleted yet: no copy of this can be kept, so the user is asked first" >&2
    exit 1
fi
[ -n "$CHUCK_ONLY_KEEP" ] || exec "$real" "$@"
