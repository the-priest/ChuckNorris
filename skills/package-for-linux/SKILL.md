---
name: package-for-linux
description: "Turn a program into something people install: AppImage, Flatpak, AUR, deb, rpm, a desktop entry and an icon. Use when an app or script is to be given to others on Linux."
license: MIT
metadata:
  title: Package an app for Linux
  group: code
  credit: Chuck
  files: "pkgbuild, *.desktop, *.metainfo.xml, *.spec"
  when: "appimage/flatpak manifest/pkgbuild/deb package/rpm package/.desktop file/desktop entry/flathub/snapcraft/linuxdeploy, package/ship/distribute/bundle + app/program/game/script + linux/others/friends/users/flatpak/deb/rpm/aur, publish + on flathub/on the aur/to the aur, aur package + make/create/write/publish/for my/of my"
---

# Packages for Linux

## Which

- To friends, at once: a **tar.gz** with `run.sh`, or an **AppImage** (one file, runs almost everywhere).
- Program with a window, for everybody: **Flatpak**, Flathub.
- Arch and CachyOS: a **PKGBUILD** in the AUR. Debian, Ubuntu: `.deb`; Fedora: `.rpm`. All of these at once: `nfpm` or `fpm` from one description.
- A command-line tool in Rust, Go, Python: `cargo install`, a finished binary at the release, `pipx`.

One done well beats five half done.

## What every one needs

- `~/.local/share/applications/org.name.App.desktop`:

```
[Desktop Entry]
Type=Application
Name=Box Runner
Comment=Jump over boxes
Exec=box-runner %F
Icon=org.name.BoxRunner
Categories=Game;ArcadeGame;
StartupWMClass=box-runner
```

  Check: `desktop-file-validate`. Id, icon and file have the same name, else the window has no icon.
- Icon as SVG in `hicolor/scalable/apps/`, and 128 and 256 as PNG.
- For shops a `metainfo.xml` with description, pictures and versions (`appstreamcli validate`).
- Licence, version, and nothing that writes beside the program: it may be read-only.

## So that it runs elsewhere

- **Build on the oldest system** that is to be served: a newer glibc isn't found there (`GLIBC_2.38 not found`). In a container with Debian stable or Ubuntu LTS. Or link with musl (Rust, Go: static).
- `ldd program` shows what it needs. Take your own libraries along, but not: glibc, graphics driver, `libGL`, fontconfig.
- PyInstaller, linuxdeploy: afterwards look whether data files, plug-ins (Qt `platforms`), certificates are in it.

## Try it, where nothing is

`podman run --rm -it -v $PWD:/a debian:stable`, the same with fedora and archlinux. For a window: another user or ```skill virtual-machines```. Install, start from the menu, **update from the old version**, remove: is anything left?

- PKGBUILD: `makepkg -si`, `namcap`; `updpkgsums`; then `.SRCINFO` with it. Sources with a checksum, never `SKIP` for a download.
- Flatpak: as few permissions as possible (`--filesystem=home` will be asked about), portals for opening files. `flatpak-builder --user --install --force-clean build org.name.App.yml`.
- deb: `lintian`. Postinst scripts as rarely as can be: they run as root.

Then let the machine build it at every version: ```skill ci-cd```. Accounts and the submission itself are the user's.
