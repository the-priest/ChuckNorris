#!/bin/sh
# What the programs of a job find as `find` and `xargs` where those are BusyBox's (or toybox's): asked to run `rm`, they
# take the one inside themselves, whatever PATH says, and nothing would be kept. Here they are told where ours is.
me=${0##*/} bin=${0%/*} seen= was=
for a do
    shift
    if [ "$me" = xargs ]; then
        # (its first word that is no option, nor what belongs to one, is the program)
        case $was in -n | -s | -I | -E | -P | -L | -a | -d) ;; *) case $a in -*) ;; *) [ -n "$seen" ] || [ "$a" != rm ] || a=$bin/rm; seen=1 ;; esac ;; esac
    else
        case $was in -exec | -execdir | -ok | -okdir) [ "$a" != rm ] || a=$bin/rm ;; esac
    fi
    was=$a
    set -- "$@" "$a"
done
IFS=:
for d in $PATH; do
    [ "$d" = "$bin" ] || [ ! -x "$d/$me" ] || exec "$d/$me" "$@"
done
echo "$me: not found" >&2
exit 127
