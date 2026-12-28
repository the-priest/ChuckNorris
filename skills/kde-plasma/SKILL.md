---
name: kde-plasma
description: "Set up and repair KDE Plasma: panels, themes, KWin rules and tiling, shortcuts, Wayland quirks, and a desktop that crashes or came up empty. Use for anything about Plasma, KWin or Dolphin."
license: MIT
metadata:
  title: KDE Plasma
  group: computer
  credit: Chuck
  when: "kde/plasma/kwin/dolphin/plasmashell/krunner/konsole/kwallet/latte dock/spectacle/kdeconnect/kde connect, panel/taskbar/widget/widgets + gone/disappeared/missing/kde/plasma/plasmoid, plasma panel/plasma desktop/kde panel, kwallet + asks/password/every time"
---

# KDE Plasma

`plasmashell --version`, `echo $XDG_SESSION_TYPE`. Plasma 5 and 6 differ: `kwriteconfig6`, `qdbus6`, `kquitapp6`; add-ons for 5 don't run in 6.

## Something is broken

1. **Panel gone, desktop black, hangs**: `systemctl --user restart plasma-plasmashell`. Windows jump or have no frame: on X11 `kwin_x11 --replace &`; on Wayland sign out (KWin *is* the session).
2. Why: `journalctl --user -b -u plasma-plasmashell`, `coredumpctl list`.
3. **Is it the user's settings?** Make a new user and sign in there. Good there: the settings.
4. Then find the file, don't delete all: move them aside *signed out* (from a text console, Ctrl+Alt+F3), one after the other:
   - panels, widgets: `~/.config/plasma-org.kde.plasma.desktop-appletsrc`
   - windows: `~/.config/kwinrc`, `kwinrulesrc`; screens: `kwinoutputconfig.json`; shortcuts: `kglobalshortcutsrc`
   - rubbish that can always go: `~/.cache/plasma*`, `~/.cache/ksycoca6*`, `~/.cache/icon-cache.kcache`

After a big update sign out once, before searching long. A foreign theme or widget is the usual suspect.

## Set up

By hand in System Settings, or by command and thus repeatable:

```
kwriteconfig6 --file kwinrc --group Plugins --key blurEnabled false && qdbus6 org.kde.KWin /KWin reconfigure
plasma-apply-colorscheme BreezeDark; plasma-apply-lookandfeel -a org.kde.breezedark.desktop
```

Copy `~/.config` parts before (`kde*`, `kwin*`, `plasma*`, `kglobal*`). Themes from the store are code from strangers: *global themes* can run things. Prefer packages of the distribution.

Worth showing: KRunner (Alt+Space) reckons and converts; Meta+T for tiles of one's own; window rules (Alt+F3 › More actions) for "always on screen 2"; Activities; clipboard history Meta+V; KDE Connect with the phone (open ports 1714–1764 in the firewall).

## Usual matters

- **Asks for the wallet**: password of the wallet the same as the sign-in, `kwallet-pam`; doesn't work with sign-in without a password.
- **Blurred programs** at 125 or 150 %: old X11 ones; Display › Legacy applications › *apply scaling themselves*. Electron: `--ozone-platform-hint=auto`.
- **GTK programs look foreign**: `kde-gtk-config`, `breeze-gtk`; dialogs of KDE there: `xdg-desktop-portal-kde`.
- **Sharing the screen, recording** on Wayland: portal and PipeWire have to run.
- **Files index eats the disk**: `balooctl6 status`, `balooctl6 disable`, or leave folders out.
- **Default program** forgotten: `~/.config/mimeapps.list`.
- Game stutters: *allow tearing*, adaptive sync, and see ```skill gaming```.
