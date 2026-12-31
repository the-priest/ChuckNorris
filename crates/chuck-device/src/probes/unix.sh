# Chuck's health check: looks only, changes nothing. One fact per line, `name|value|…`.
LC_ALL=C; export LC_ALL
have() { command -v "$1" >/dev/null 2>&1; }
# (GNU's goes into a group of its own, where whoever stops all of this wouldn't reach it: it stays here)
F=; if timeout --foreground 5 true >/dev/null 2>&1; then F=--foreground; fi
t() { n=$1; shift; if have timeout; then timeout $F "$n" "$@"; else "$@"; fi; }
D=$(mktemp -d 2>/dev/null || echo /tmp/chuck-check-$$); mkdir -p "$D"
p_os() {
  echo "kernel|$(uname -sr)"; echo "host|$(uname -n)"
  if [ -r /etc/os-release ]; then ( . /etc/os-release; echo "os|$PRETTY_NAME|$ID|$ID_LIKE" ); fi
  if have sw_vers; then echo "os|macOS $(sw_vers -productVersion)|macos|"; fi
  if [ -r /proc/uptime ]; then echo "uptime|$(cut -d. -f1 /proc/uptime)"; fi
  if [ -r /sys/class/dmi/id/product_name ]; then echo "model|$(cat /sys/class/dmi/id/sys_vendor 2>/dev/null) $(cat /sys/class/dmi/id/product_name)"; fi
}
p_disk() { t 8 df -Pk 2>/dev/null | awk 'NR>1 && $1 ~ /^\/dev\// && $6 !~ /^\/(snap|run\/snapd|System\/Volumes\/(VM|Preboot|Update|xarts|iSCPreboot|Hardware))/ {print "disk|"$6"|"$2"|"$3"|"$4"|"$1}'
  t 8 df -Pi 2>/dev/null | awk 'NR>1 && $1 ~ /^\/dev\// && $5+0>85 && $2>0 {print "inodes|"$6"|"$5+0}'
  awk '$1 ~ /^\/dev\// && $4 ~ /(^|,)ro(,|$)/ && $3 !~ /squashfs|iso9660|erofs|udf/ && $2 ~ /^\/(home|var)?$/ {print "readonly|"$2}' /proc/mounts 2>/dev/null; }
p_mem() {
  if [ -r /proc/meminfo ]; then awk '/^MemTotal/{t=$2}/^MemAvailable/{a=$2}/^SwapTotal/{s=$2}/^SwapFree/{f=$2}END{print "mem|"t"|"a"|"s"|"f}' /proc/meminfo
  elif have vm_stat; then f=$(vm_stat | awk '/page size/{p=$8}/Pages (free|inactive|speculative)/{gsub("\\.","");n+=$NF}END{print int(n*p/1024)}'); echo "mem|$(($(sysctl -n hw.memsize)/1024))|$f|0|0"; fi
  c=$(getconf _NPROCESSORS_ONLN 2>/dev/null || echo 1); if [ -r /proc/loadavg ]; then l=$(cut -d' ' -f2 /proc/loadavg); else l=$(sysctl -n vm.loadavg 2>/dev/null | awk '{print $3}'); fi
  echo "load|$l|$c"
  # (what this check itself runs is not what the computer is busy with)
  ps -A -o pid= -o ppid= -o rss= -o comm= 2>/dev/null | awk -v me=$$ '{p=$1;up[p]=$2;r[p]=$3;$1=$2=$3="";sub(/^ +/,"");n=split($0,a,"/");k[p]=a[n]} END{for(p in r){q=p;for(i=0;i<40&&q>1&&q!=me;i++)q=up[q];if(q!=me)m[k[p]]+=r[p]} for(x in m) print m[x]"|"x}' | sort -rn | head -3 | sed 's/^/topmem|/'
if [ -r /proc/self/stat ]; then { cat /proc/[0-9]*/stat 2>/dev/null; echo "=== next"; sleep 1; cat /proc/[0-9]*/stat 2>/dev/null; } | awk -v me=$$ '/^===/{s=1;next}{p=$1;n=$0;sub(/^[0-9]+ \(/,"",n);k=n;sub(/\) [A-Za-z] .*$/,"",k);split(substr(n,length(k)+3),f," ");t=f[12]+f[13];up[p]=f[2]; if(!s)a[p]=t; else if(p in a){d[p]=t-a[p];w[p]=k}} END{for(p in d){q=p;for(i=0;i<40&&q>1&&q!=me;i++)q=up[q];if(q!=me)c[w[p]]+=d[p]} for(k in c)if(c[k]>=5)print c[k]"|"k}' | sort -rn | head -4 | sed 's/^/topcpu|/'
  else ps -A -o pid= -o ppid= -o pcpu= -o comm= 2>/dev/null | awk -v me=$$ '{p=$1;up[p]=$2;r[p]=$3;$1=$2=$3="";sub(/^ +/,"");n=split($0,a,"/");w[p]=a[n]} END{for(p in r){q=p;for(i=0;i<40&&q>1&&q!=me;i++)q=up[q];if(q!=me)c[w[p]]+=r[p]} for(k in c) if(c[k]>=5) print int(c[k])"|"k}' | sort -rn | head -4 | sed 's/^/topcpu|/'; fi; }
p_heat() { for z in /sys/class/hwmon/hwmon*; do [ -r "$z/name" ] || continue; n=$(cat "$z/name"); for f in "$z"/temp*_input; do [ -r "$f" ] || continue; v=$(cat "$f" 2>/dev/null) || continue; [ -n "$v" ] || continue
    c=$(cat "${f%_input}_crit" 2>/dev/null); echo "temp|$n|$((v/1000))|$((${c:-0}/1000))"; done; done | sort -t'|' -k3 -rn | awk -F'|' '!s[$2]++'; }
p_power() { for b in /sys/class/power_supply/BAT*; do [ -d "$b" ] || continue; r() { cat "$b/$1" 2>/dev/null; }
    f=$(r energy_full || r charge_full); d=$(r energy_full_design || r charge_full_design); echo "battery|$(r capacity)|$(r status)|${f:-0}|${d:-0}|$(r cycle_count)"; done
  if have pmset; then t 5 system_profiler SPPowerDataType 2>/dev/null | awk -F': ' '/Cycle Count/{c=$2}/Condition/{k=$2}/Maximum Capacity/{m=$2+0}END{if(k!="")print "battery-mac|"k"|"m"|"c}'; fi; }
p_services() { if have systemctl; then
    t 8 systemctl --failed --plain --no-legend 2>/dev/null | awk '{print "failed|"$1}' | head -12
    t 8 systemctl --user --failed --plain --no-legend 2>/dev/null | awk '{print "failed-user|"$1}' | head -8; fi
  if have systemd-analyze; then t 5 systemd-analyze 2>/dev/null | head -1 | sed -n 's/.*= *//p' | sed 's/^/boot|/'; fi; }
p_errors() { if have journalctl; then
    t 12 journalctl -b -p 2 --no-pager -q -o cat -n 400 2>/dev/null | cut -c1-150 | sort | uniq -c | sort -rn | head -4 | sed 's/^ *\([0-9]*\) /crit|\1|/'
    t 12 journalctl -k --since -7d --no-pager -q -o cat 2>/dev/null | grep -aiE 'out of memory: killed|I/O error|ata[0-9.]+: (failed|exception)|nvme.*(timeout|reset)|EXT4-fs error|BTRFS.*(error|corrupt)|Hardware Error|GPU (hang|HANG)|NVRM: Xid|amdgpu.*(timeout|reset)|thermal.*throttl|segfault' | tail -400 | cut -c1-160 | sed 's/[0-9a-f]\{8,\}/…/g' | sort | uniq -c | sort -rn | head -6 | sed 's/^ *\([0-9]*\) /kernel-error|\1|/'
    echo "journal|$(t 5 journalctl --disk-usage 2>/dev/null | grep -oE '[0-9.]+[KMGT]' | tail -1)"; fi
  if have coredumpctl; then t 8 coredumpctl list --since -7d --no-pager --no-legend 2>/dev/null | awk '{print $(NF-1)}' | sed 's|.*/||' | sort | uniq -c | sort -rn | head -4 | awk '{print "crash|"$1"|"$2}'; fi; }
p_updates() {
  if have checkupdates; then u=$(t 25 checkupdates 2>/dev/null); echo "updates|$(printf %s "$u" | grep -c .)|pacman"
  elif have pacman; then echo "updates|$(pacman -Qu 2>/dev/null | grep -c .)|pacman-stale"
  elif have apt-get; then u=$(t 20 apt-get -s -o Debug::NoLocking=true upgrade 2>/dev/null | grep '^Inst'); echo "updates|$(printf %s "$u" | grep -c .)|apt|$(printf %s "$u" | grep -ci security)"
  elif have dnf; then echo "updates|$(t 25 dnf -q check-update 2>/dev/null | grep -cE '^[a-zA-Z0-9].*\.')|dnf"
  elif have zypper; then echo "updates|$(t 25 zypper -q lu 2>/dev/null | grep -c '^v')|zypper"
  elif have softwareupdate; then
    # (a Mac looks by itself every day and keeps what it found; asking Apple takes half a minute)
    u=$(t 4 defaults read /Library/Preferences/com.apple.SoftwareUpdate LastUpdatesAvailable 2>/dev/null)
    case "$u" in ''|*[!0-9]*) u=$(t 20 softwareupdate -l 2>/dev/null | grep -c '\* Label') ;; esac
    echo "updates|$u|macos"; fi
  if [ -f /var/run/reboot-required ]; then echo "reboot|updates are waiting for it"
  elif [ -d /usr/lib/modules ] && [ -f /etc/arch-release ] && [ ! -d "/usr/lib/modules/$(uname -r)" ]; then echo "reboot|the running kernel was replaced by an update"; fi
  if have pacman; then echo "orphans|$(pacman -Qdtq 2>/dev/null | grep -c .)"; find /etc -maxdepth 4 -name '*.pacnew' 2>/dev/null | head -8 | sed 's/^/pacnew|/'
    [ -f /var/lib/pacman/db.lck ] && ! pgrep -x pacman >/dev/null && echo "lock|/var/lib/pacman/db.lck"; fi
  if have dpkg; then t 10 dpkg --audit 2>/dev/null | grep -q . && echo "broken|dpkg"; fi; }
p_space() { for d in "$HOME/.cache" "$HOME/.local/share/Trash" /var/cache/pacman/pkg /var/cache/apt/archives /var/lib/docker "$HOME/Library/Caches"; do
    [ -d "$d" ] && s=$(t 10 du -sxk "$d" 2>/dev/null | cut -f1) && [ "${s:-0}" -gt 2000000 ] && echo "big|$d|$s"; done; }
p_drives() { if have smartctl && have lsblk; then for d in $(lsblk -dno NAME,TYPE 2>/dev/null | awk '$2=="disk" && $1 !~ /^(zram|loop|nbd)/{print $1}'); do
    o=$(t 6 smartctl -H "/dev/$d" 2>/dev/null); case "$o" in *PASSED*|*": OK"*) echo "smart|$d|ok";; *FAILED*) echo "smart|$d|FAILED";; *) echo "smart|$d|?";; esac; done; fi
  grep -qE '\[[U]*_[U_]*\]' /proc/mdstat 2>/dev/null && echo "raid|degraded"; }
p_net() {
  if have ip; then g=$(ip route show default 2>/dev/null | awk '{print $3; exit}'); echo "gateway|$g"; elif have route; then echo "gateway|$(route -n get default 2>/dev/null | awk '/gateway/{print $2}')"; fi
  # (behind a proxy names may not resolve, and everything works)
  if [ -n "${https_proxy:-$HTTPS_PROXY}" ] && have curl && { t 8 curl -sI -o /dev/null https://example.com || t 8 curl -sI -o /dev/null https://github.com; }; then echo "dns|ok"
  elif have getent; then t 5 getent hosts example.com >/dev/null 2>&1 && echo "dns|ok" || echo "dns|no"; elif have dscacheutil; then t 5 dscacheutil -q host -a name example.com | grep -q address && echo "dns|ok" || echo "dns|no"; fi
  if have ss; then t 5 ss -Hltn 2>/dev/null | awk '{print $4}' | grep -vE '^(127\.|\[::1\]|\[::ffff:127)' | sed 's/.*://' | sort -un | head -20 | sed 's/^/open|/'; fi
  if have timedatectl; then echo "clock|$(t 5 timedatectl show -p NTPSynchronized --value 2>/dev/null)"; fi; }
p_security() {
  fw=none; if have ufw && grep -qs '^ENABLED=yes' /etc/ufw/ufw.conf; then fw=ufw; elif have systemctl && systemctl is-active -q firewalld 2>/dev/null; then fw=firewalld; elif have systemctl && systemctl is-active -q nftables 2>/dev/null; then fw=nftables; fi
  if [ -x /usr/libexec/ApplicationFirewall/socketfilterfw ]; then /usr/libexec/ApplicationFirewall/socketfilterfw --getglobalstate | grep -q enabled && fw=macos; fi; echo "firewall|$fw"
  if pgrep -x sshd >/dev/null 2>&1; then c=$(cat /etc/ssh/sshd_config /etc/ssh/sshd_config.d/*.conf 2>/dev/null | grep -iE '^[[:space:]]*(PermitRootLogin|PasswordAuthentication)' | awk '{print tolower($1)"="tolower($2)}' | sort -u | tr '\n' ' '); echo "sshd|$c"; fi
  awk -F: '$3==0 && $1!="root" && $1!="toor"{print "root-twin|"$1}' /etc/passwd 2>/dev/null
  IFS=:; for d in $PATH; do [ -d "$d" ] && [ -n "$(find -H "$d" -maxdepth 0 -perm -0002 2>/dev/null)" ] && echo "open-path|$d"; done; unset IFS
  [ -f "$HOME/.ssh/authorized_keys" ] && echo "keys|$(grep -cE '^[^#]' "$HOME/.ssh/authorized_keys")"
  for k in "$HOME"/.ssh/id_*; do case "$k" in *.pub) ;; *) [ -f "$k" ] && [ -n "$(find "$k" -perm /077 2>/dev/null)" ] && echo "loose-key|$k";; esac; done
  if have csrutil; then echo "sip|$(csrutil status | grep -o 'enabled\|disabled' | head -1)"; echo "encrypted|$(fdesetup status 2>/dev/null | grep -o 'On\|Off')"; fi
  if have lsblk; then lsblk -rno TYPE 2>/dev/null | grep -q crypt && echo "encrypted|On"; fi; }
for p in p_os p_disk p_mem p_heat p_power p_services p_errors p_updates p_space p_drives p_net p_security; do ( $p ) >"$D/$p" 2>/dev/null & done; wait
echo "chuck-check|unix"; cat "$D"/p_*; rm -rf "$D"; echo "end|"
