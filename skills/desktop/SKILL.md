---
name: desktop
description: "Change the look and habits of a Linux desktop: theme, icons, fonts, panels, default programs, autostart, shortcuts. Use when somebody wants it prettier, like Windows or Mac, or handier."
license: MIT
metadata:
  title: The desktop, your way
  group: computer
  credit: Chuck
  hint: themes, default programs, autostart
  when: desktop/gnome/kde/plasma/cinnamon/xfce + look like/theme/icons/change/prettier/nicer/customize/customise/like a mac/like windows/panel/dock/font/ugly, theme/icons/dock/taskbar/login screen + change/install/set/move/hide, by default/default browser/default program/default app + open/links/files/set/pdfs/change, start + when i log in/at login/automatically when i/on startup/at startup, autostart, dark theme + system/everywhere/gtk/qt, taskbar/dock/panel/top bar/start menu/system tray + left/right/bottom/top/move/hide/bigger/smaller/icons/on both/missing/gone
---

# The desktop

`echo $XDG_CURRENT_DESKTOP $XDG_SESSION_TYPE; gnome-shell --version 2>/dev/null; plasmashell --version 2>/dev/null` first: every desktop has its own way, and themes for GNOME 3.x don't fit today's.

**Write down how it was** before you change a thing: `dconf dump / > ~/desktop-before.dconf`, for KDE copy `~/.config/{plasma*,kdeglobals,kwinrc,kglobalshortcutsrc}`. Then you can say "put it back" and it is.

## Looks

- **GNOME**: `gnome-tweaks`, extensions from extensions.gnome.org (Dash to Dock, Dash to Panel, User Themes, Blur my Shell). Few: each one may break with the next version. libadwaita programs ignore GTK themes; colour and dark mode go through Settings › Appearance.
- **KDE**: System Settings › Colours & Themes › Global Theme. Nearly everything is there without extras; panels: right click › edit mode.
- **Cinnamon, XFCE, MATE**: themes and icons into `~/.themes` and `~/.icons` (or `~/.local/share/{themes,icons}`), chosen in the settings.
- **Like a Mac**: dock at the bottom, WhiteSur theme and icons, buttons on the left. **Like Windows**: KDE as it comes, or GNOME with Dash to Panel and ArcMenu; Mint feels like it from the start.
- Fonts: `~/.local/share/fonts`, then `fc-cache -f`. Text size, not resolution, when things are too small.
- Dark everywhere: `gsettings set org.gnome.desktop.interface color-scheme prefer-dark`; Qt programs on GNOME need `qgnomeplatform` or `qt6ct`.

A theme is a stranger's code at times (GNOME extensions, KDE's global themes can run scripts): take known ones, look at the date and the number of users.

## What opens what

```pc
xdg-settings get default-web-browser; xdg-mime query filetype FILE; xdg-mime query default application/pdf
```

Set it with `xdg-settings set default-web-browser brave-browser.desktop`, `xdg-mime default org.kde.okular.desktop application/pdf`. It lives in `~/.config/mimeapps.list`. A program that isn't offered has no `.desktop` file: write one in `~/.local/share/applications`.

## Starts by itself

A `.desktop` file in `~/.config/autostart/` (the program's own setting does the same, look there first). With no window and always there: a systemd user service. Not in `.bashrc`.

## Shortcuts

GNOME: Settings › Keyboard › Custom; KDE: Shortcuts. Look first whether the key is taken.

Take a picture before and after (```screen```), and ```look``` at the result: contrast, cut-off text, missing icons. Do one thing at a time and let them say whether they like it. Taste is theirs.
