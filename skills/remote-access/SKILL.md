---
name: remote-access
description: "Get to a computer from elsewhere: SSH with keys, remote desktop, a private network, waking it up, and helping relatives. Use for remote work, remote help or access from outside."
license: MIT
metadata:
  title: Reaching a computer from afar
  group: computer
  credit: Chuck
  hint: SSH, remote desktop, helping from afar
  errors: permission denied (publickey
  when: ssh + keys/key/set up/server/login/@broken/config/permission denied, from work/from afar/from outside/from anywhere/remotely/remote/from here/from my phone/over the internet + my pc/my computer/computer/get to/access/control/help my/connect/desktop/laptop/files at home, remote desktop/rdp/vnc/rustdesk/anydesk/teamviewer, help my mum/help my mom/help my dad/help my parents/help my mother/help my father + computer/pc/laptop, wake + over the network/lan/desktop/pc/computer, tailscale/wireguard, ssh + raspberry/raspberry pi/from outside/from the internet/router/into my/home, office computer/home computer/other computer/work computer/office pc/home pc/work pc + control/from/reach/connect/use/access, ssh + from outside/from the internet/from anywhere/from work + raspberry pi/home/server/pc/my
---

# Reaching a computer from afar

**Never open the port of a desktop (RDP 3389, VNC 5900) to the internet.** It takes minutes until somebody tries the door. First a private network between the devices, then whatever you like inside it.

## The way in

- **Tailscale** (or the open NetBird; Headscale as one's own server): install on both sides, sign in, done. Works through any router and mobile network, no port open. The right one for most.
- **WireGuard** on the router (FRITZ!Box and others offer it) or on a machine at home: no third party, one UDP port open.
- **Somebody else's computer, now**: RustDesk. They start it and read you the number and the password. It ends when they close it. Phone calls from "Microsoft" want exactly this: they only do it for people they called themselves.

## SSH, properly

On the machine that is to be reached: `openssh-server`, `systemctl enable --now ssh` (or `sshd`). On yours:

```
ssh-keygen -t ed25519 -C "laptop"          # with a passphrase; the agent remembers it
ssh-copy-id -i ~/.ssh/id_ed25519.pub user@host
```

`~/.ssh/config`: `Host box`, `HostName`, `User`, `IdentityFile`, `ServerAliveInterval 30`: then it's just `ssh box`.

Only when the key works, **in a second window, with the first one still open**: in `/etc/ssh/sshd_config.d/10-keys.conf` `PasswordAuthentication no`, `PermitRootLogin prohibit-password`, then `sshd -t && systemctl reload ssh`. Locked out of a server far away is a bad day.

"Permission denied (publickey)": `ssh -v box` says which keys it offers. Rights: `~/.ssh` 700, `authorized_keys` 600, the home folder not writable for others. "Host key has changed": the machine was set up anew, or somebody is in between. Ask before you remove the old key.

Files: `rsync -avP`, `sshfs`, or `sftp://box/` in the file manager. A web page of that machine: `ssh -L 8080:localhost:80 box`. Long work: `tmux`.

## The whole screen

GNOME: Settings › System › Remote Desktop (RDP). KDE: the same under Networking. Else `xrdp`, or Sunshine and Moonlight when it has to be fast. Client: Remmina. Text and files need no screen: SSH is quicker.

## Wake it up

Cable, not Wi-Fi. "Wake on LAN" on in the BIOS, `ethtool <card> | grep Wake-on` says `g` (`nmcli c modify <name> 802-3-ethernet.wake-on-lan magic`). `wakeonlan <MAC>` from a device in the *same* network, e.g. the Raspberry Pi or the router's page. Try it once from sleep and once from off. Otherwise: don't let it sleep.

With Chuck: `chuck connect user@host --name dad`, then ask for it by name.

Done when it worked once from **outside** (the phone's hotspot), not only at home.
