---
name: server-trouble
description: Find out why a service on a Linux server fails, hangs or answers with errors, get it back up, and keep it from happening again. Use for systemd, nginx, databases, memory kills, 502s.
license: MIT
metadata:
  title: Server trouble
  group: computer
  credit: Chuck
  hint: services, logs, 502, out of memory
  errors: control process exited with error code, address already in use
  when: nginx/apache/mysql/mariadb/postgres/redis/caddy/haproxy/service/systemd/server/daemon + is down/down/fail/failed/fails/crashes/wont start/last night/502/503/500/out of memory/killed/keeps restarting/restarts/unreachable/not responding/high load/timeout/@broken, 502/503/504/bad gateway/internal server error, ran out of memory/oom/oom killer, load average/high load
---

# A server in trouble

People are waiting? **Bring it back first, understand second**, but save the evidence before you restart: the log of the last hour, `systemctl status`, `ps auxf`, `ss -s` into a file. A restart wipes half of it. Everything is on fire: ```skill incident```.

## A look from the top, in one go

```bash
uptime; free -h; df -h; df -i | awk '$5+0>80'; systemctl --failed --no-pager; ps aux --sort=-%mem | head -6; ps aux --sort=-%cpu | head -6
journalctl -p err -S -2h --no-pager | tail -40; journalctl -k -S -1d | grep -iE 'oom|killed process|i/o error|segfault' | tail; ss -ltnp; last -x reboot | head -3
```

Full disk, no inodes left, memory gone, clock wrong, certificate expired, DNS: these six explain most of it. Then: **what changed** just before it began? `/var/log/apt/history.log`, `dnf history`, `git log`, `find /etc -newermt '2 days ago' -type f`.

## One service

`systemctl status X`, `journalctl -u X -S '1 hour ago' --no-pager`, and its own log file. Find the **first** error, not the last. Check its settings before starting it (`nginx -t`, `apachectl configtest`, `sshd -t`, `postgres` log, `named-checkconf`).

- **"Address already in use"**: `ss -ltnp 'sport = :80'`.
- **Permission denied**: owner and rights of files and folder above, then SELinux (`ausearch -m avc -ts recent`) or AppArmor (`dmesg | grep DENIED`). Don't switch them off, set the right label.
- **Starts, then dies again and again**: `systemctl show X -p NRestarts,ExecMainStatus`; run the `ExecStart` by hand as its user.
- **502/504 from nginx**: the one behind it is gone or slow. `/var/log/nginx/error.log` says which: "connection refused" (it isn't running), "timed out" (it's slow), "no live upstreams". Ask it directly: `curl -v 127.0.0.1:PORT`.

## Memory

`Out of memory: Killed process` in the kernel log names the victim, not always the culprit: look at the table above it. Then: a leak (grows for days), too many workers (`workers × size` must fit), a cache set too big (`innodb_buffer_pool_size`, `shared_buffers`), one huge query. Now: restart it, a bit of swap. For good: limits (`MemoryMax=` for the unit), fewer workers, more memory.

## Slow, but alive

Who waits for what? `top` (`wa` high: disk; `st` high: the host is overbooked), `iostat -x 2`, `pidstat 2`. The database: `pg_stat_activity`, `SHOW FULL PROCESSLIST`. One address hammering it: `awk '{print $1}' access.log | sort | uniq -c | sort -rn | head`.

## Leave it better

- It starts by itself after a reboot (`systemctl is-enabled`), and after a crash (`Restart=on-failure`).
- Somebody hears of it before the customers do: ```daemon when a service fails```, a check from outside, warnings at 80 % disk.
- Logs rotate, certificates renew (`certbot renew --dry-run`), a backup exists and was read back once.

Change one thing at a time, keep a copy of each file you touch (`cp -a x x.bak-$(date +%F)`), and write down what you did, when. At the end: cause, proof, what was changed, what could come back.
