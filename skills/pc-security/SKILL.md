---
name: pc-security
description: Check whether a computer is safe or has been broken into, and make it safer. Use when the user fears a virus, hack or scam, or wants firewall, passwords and updates in order.
license: MIT
metadata:
  title: Is it safe?
  group: computer
  credit: Chuck
  when: been hacked, is my pc safe, is my computer safe, someone has access, crypto miner, secure my pc, secure my computer, security check, i have a virus, have malware, for malware, for viruses, got hacked, was hacked, my firewall, set up a firewall, looks suspicious, a trojan, computer/pc/laptop/machine/system + safe/hacked/virus/malware/secure/compromised/logged in on, somebody/someone/someone else/somebody else + logged in/hacked me/hacked my/watching/spying/has access, virus + laptop/computer/pc/could there be/check, hacked + account/@check, firewall + set up/configure/check, logged into/logged in to/been on/was on/used/got into + my laptop/my computer/my pc/my machine + somebody/someone/away/without/stranger/not me, keylogger/spyware/rootkit/ransomware/adware/backdoor/trojan, @pc + hackers/hacker/hacking/used by/intruder/rats/spied on
---

# Is it safe?

## Something is going on right now

Money going away, files being encrypted, someone moving the mouse: **off the network** (cable out, Wi-Fi off), don't switch it off yet. Passwords are changed from **another** device, mail first, then bank. Call the bank. Then look here.

Gave a password to a false page or let a "support man" in? The same: change it everywhere it was used, sign out all sessions, two-factor on, tell the bank.

## Look

Change nothing at first; keep what you find.

```pc
ss -tulpnH; ss -tpnH state established | head -40
ps -eo pid,ppid,user,lstart,%cpu,args --sort=-%cpu | head -25; sudo find /proc/[0-9]*/exe -lname '*(deleted)*' 2>/dev/null | head
last -aiF | head -20; sudo lastb -aiF 2>/dev/null | head; who; awk -F: '$3==0||$3>=1000{print $1,$3,$7}' /etc/passwd
systemctl list-unit-files --state=enabled --no-pager; systemctl --user list-unit-files --state=enabled --no-pager; systemctl list-timers --all --no-pager
crontab -l; ls -la /etc/cron* ~/.config/autostart; tail -n 15 ~/.bashrc ~/.profile ~/.zshrc 2>/dev/null; cat /etc/ld.so.preload 2>/dev/null
ls -la ~/.ssh; cat ~/.ssh/authorized_keys 2>/dev/null; find /tmp /var/tmp /dev/shm -type f -perm -u+x 2>/dev/null
```
- Programs the package manager doesn't know, or that were changed: `debsums -c`, `rpm -Va`, `pacman -Qkk`.
- Browser: add-ons they don't know, start page, proxy. That is where most of it sits.
- What a program is: `file`, `sha256sum` (look the sum up, don't upload private files), `strings`. An odd name is no proof: look it up before you frighten anyone.

**Nothing found** isn't "nothing there": say what you looked at. **Really found**: with root rights nothing on it can be trusted. Save the files (no programs), install anew, change all passwords and keys. Say it plainly.

## Make it safer, the most effective first

1. Updates, by themselves (`unattended-upgrades`, `dnf-automatic`); is the release still looked after? Browser, too.
2. A password manager, a different password everywhere, two-factor for mail and bank.
3. ```skill backups```: the only thing that helps against encryption.
4. Firewall on, incoming closed: `ufw enable` or firewalld. (Connected over SSH? Allow that first.) Services nobody needs: off, or only on 127.0.0.1. Router: new firmware, own password, no UPnP or open ports.
5. SSH from outside: keys only, no root, `sshd -t` before you restart it, and keep the open connection until a second one works.
6. Encrypted disk, locked screen. Programs from the distribution or Flathub.

Not needed: virus scanners as on Windows, "security suites", three VPNs. ClamAV only to check files for others.

Only their own computers and accounts. Report: what is fine, what is urgent, what you changed.
