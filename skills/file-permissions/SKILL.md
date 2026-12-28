---
name: file-permissions
description: "Sort out \"permission denied\": owners, groups, modes, ACLs, mounted drives, shared folders and files that belong to root. Use when something can't be opened, saved, run or deleted."
license: MIT
metadata:
  title: Files and permissions
  group: computer
  credit: Chuck
  errors: "operation not permitted"
  when: "permission denied/permissions denied/chmod/chown/file permissions/folder permissions/operation not permitted/access denied/not owner/setfacl/acl/umask, cant/cannot/unable to + delete/save/write to/rename/remove + this file/this folder/the file/the folder/these files, belongs to root/owned by root/owner is root"
---

# Permission denied

**Not `sudo` and `chmod 777` to begin with.** First see what is in the way, then change exactly that.

```
id; namei -l /the/whole/path/file      # every folder on the way: who may go through?
ls -lZ file; getfacl file; lsattr file # owner, SELinux, ACL, "immutable" (i)
findmnt -T file                        # which drive, mounted how (ro, noexec, uid=)
```

## Read it

`-rw-r--r-- ana users`: owner, group, everybody else. For folders `x` means *may go through*, `w` means *may create and **delete** in it* — whether a file can be deleted depends on its **folder**. New rights by group count only after signing in anew.

## What it is mostly

- **Made with `sudo` once**: files in your home that belong to root. `find ~ ! -user "$USER" -ls`, then `sudo chown -R "$USER:" ~/that-folder` (only the folder, never `/usr`, `/etc`, `/`).
- **Script won't run**: `chmod +x`, the `#!` line, Windows line ends (`bad interpreter: ^M`), or the drive has `noexec`.
- **Drive with NTFS, exFAT, FAT**: knows no owners; `chmod` does nothing. Mount it with `uid=$(id -u),gid=$(id -g)`, or was Windows left in "fast start"? ```skill external-drives```.
- **Server on the net**: which user does it run as (`ps -o user= -C nginx`)? It needs `x` on every folder of the way; home folders are often closed.
- **Containers**: number of the user inside and outside; `:Z` with SELinux; `--user "$(id -u)"`.
- **SELinux** (Fedora): `sudo ausearch -m avc -ts recent`, `restorecon -Rv path`. Not switched off.
- **AppArmor, Snap, Flatpak**: the program may only see certain folders: `flatpak override --user --filesystem=~/Pictures app`.
- `Operation not permitted` as root, too: `chattr -i`, or mounted read-only because the drive has faults (`dmesg`): then **copy first**.

## Set it well

Files 644, folders 755, private 600 and 700 (`~/.ssh`, keys!), never 777. With `chmod -R` use a capital X: `chmod -R u=rwX,go=rX folder` (folders yes, files no).

A folder for several people: `sudo groupadd family; sudo gpasswd -a ana family; sudo chgrp family F; sudo chmod 2770 F` (the 2 hands the group on) and `setfacl -d -m g:family:rwX F` for what comes later.

**Broke the whole system with `chown -R` or `chmod -R`?** Stop at once, don't sign out. Packages know what is right: Fedora `rpm --setugids -a; rpm --setperms -a`, Debian: install the packages anew, Arch: from the `mtree` of the packages. Or the snapshot.
