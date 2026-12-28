---
name: share-files
description: "Get files from here to there: between PCs, phones, Windows and Mac at home, a folder everybody sees, and large files to somebody far away. Use for network shares, Samba, NFS and sending big files."
license: MIT
metadata:
  title: Share files
  group: computer
  credit: Chuck
  when: "samba/smb share/nfs share/network share/shared folder/syncthing/localsend/warpinator/airdrop, share/send/transfer/copy + files/folder/big file/large file/huge file/gigabytes/video + to my phone/to windows/to my other/between/over the network/over wifi/with my/to a friend/to a client/on the network, folder/files + everyone at home/all computers/other computers can see"
---

# From here to there

## Which way?

| | |
|---|---|
| Once, two devices in one room | **LocalSend** (all systems, no account); KDE Connect |
| The same folder on several devices, always | **Syncthing** |
| A folder for all at home | **Samba** (Windows, Mac, Linux, TV) |
| Linux to Linux, once | `rsync -avP folder/ user@pc:folder/` |
| Linux to Linux, always there | SSHFS or NFS |
| Large file to somebody far away | their cloud, a link that ends (Swiss Transfer, wormhole.app); `magic-wormhole` |
| Hundreds of gigabytes | a USB disk by post |

Syncthing and clouds are **no backup**: what is deleted here is deleted there.

## Samba

```
sudo mkdir -p /srv/family && sudo chgrp users /srv/family && sudo chmod 2775 /srv/family
# /etc/samba/smb.conf
[family]
   path = /srv/family
   read only = no
   valid users = @users
   force group = users
   create mask = 0664
   directory mask = 2775
```

`testparm`, `sudo smbpasswd -a ana` (its own password, the user has to exist), service `smb` (Debian: `smbd`), firewall `samba`, so that Windows sees it: `wsdd`. Then `\\name\family`, `smb://name/family`. No guests with write access, never into the internet.

For good on another Linux: in `/etc/fstab`
`//name/family /mnt/family cifs credentials=/home/ana/.smb,uid=1000,_netdev,nofail,x-systemd.automount 0 0`, `.smb` with `chmod 600`.

## Doesn't work

In this order: same network (guest Wi-Fi keeps devices apart!)? `ping`? port open (`nc -zv name 445`)? service up? password right? rights **in the file system** (```skill file-permissions```)? SELinux: `sudo setsebool -P samba_export_all_rw on` or label the folder.

- Old device asks for SMB1: better an update for it; if it must be, only for that share, only at home.
- Slow: cable instead of Wi-Fi; many small files as one `tar`: `tar c folder | ssh pc 'tar x'`.
- Broken off: `rsync --partial`, begins where it stopped.
- Arrived whole? `sha256sum` on both sides for what matters.

Confidential to strangers: encrypted (`7z a -p -mhe=on`, `age -p`), password by another way. Links with an end date.
