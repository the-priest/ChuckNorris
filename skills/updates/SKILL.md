---
name: updates
description: Repair a failed or half-finished system update, upgrade to a new release, and keep Linux up to date without breakage. Use for package manager errors, held packages or "should I upgrade?".
license: MIT
metadata:
  title: Updates and upgrades
  group: computer
  credit: Chuck
  hint: failed updates, new releases
  errors: dpkg was interrupted, unmet dependencies, held broken packages, unable to lock database, failed to commit transaction, exists in filesystem
  when: update/upgrade/updates/upgrading + failed/fails/broken/stuck/error/wont/cant/conflict/conflicting/ubuntu/mint/fedora/debian/my system/the system/system up to date/linux to/newest version of ubuntu/distro/release/interrupted, apt/dpkg/dnf/pacman/zypper/yay + broken/error/errors/lock/locked/conflict/conflicting files/held/unmet/dependencies/key/signature/stuck/says, system up to date, unmet dependencies, held broken packages, go to/move to/upgrade to/update to/switch to/upgrade/update + ubuntu/fedora/debian/mint/opensuse/new release/lts + safe/now/newest/latest/wait/how/should/to
---

# Updates

## It failed: read, then repair

The whole message, from the top. The first error counts; the rest follows from it. Before anything big: is there a snapshot (`timeshift --list`, `snapper list`)? Is the disk full, `/boot` too (`df -h / /boot`)? Is another updater running (`pgrep -a 'apt|dpkg|packagekit|dnf|pacman'`)? Then wait for it. A lock file is only removed when nothing of the kind runs any more.

**Debian, Ubuntu, Mint**: `dpkg --configure -a`, `apt --fix-broken install`, `apt update` (its complaints about sources: which file in `/etc/apt/sources.list.d`?), `apt full-upgrade`. "Unmet dependencies": `apt policy <package>` shows which source brings the odd version, mostly a PPA: `ppa-purge`. A missing key: the maker's page says how to renew it.

**Arch and its family**: read the news on archlinux.org first. `pacman -Syu`, never `-Sy <package>` alone. "exists in filesystem": `pacman -Qo <file>`; when nobody owns it and the news say so, `--overwrite '<that path>'`, never `'*'`. "invalid or corrupted (PGP)": `pacman -Sy archlinux-keyring && pacman -Su`. AUR packages have to be rebuilt after big library updates. `.pacnew` files: `pacdiff`.

**Fedora**: `dnf upgrade --refresh`, `dnf distro-sync`, `dnf repoquery --unsatisfied`. Codecs from RPM Fusion often hold things up for a few days: wait, or swap them back.

**openSUSE**: Tumbleweed only with `zypper dup`. Pick by hand in its questions: vendor changes are where it goes wrong.

Before you say yes to a plan that **removes** packages: read the list. The desktop, the kernel or the display manager in it means stop.

## To a new release

Is the present one still supported? If so, there's no hurry. The first weeks after a release belong to others.

1. Backup of the home folder (```skill backups```), a snapshot, an hour of time, power plugged in, no foreign repositories.
2. Everything up to date in the *old* release first.
3. Ubuntu: `do-release-upgrade`. Mint: its Update Manager (`mintupgrade` for big steps). Fedora: `dnf system-upgrade download --releasever=N`, then `reboot`. Debian: change the name in the sources, `apt upgrade --without-new-pkgs`, then `full-upgrade`. One release after the other, never two at once. In ```bg start upgrade terminal```, so that nothing cuts it off.
4. After the restart: `uname -r`, failed services, sound, network, graphics, their own programs.

## So that it stays quiet

Security updates by themselves (`unattended-upgrades`, `dnf-automatic`), the rest once a week, two kernels kept, restart when the kernel changed. Switching updates off isn't a solution.
