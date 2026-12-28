---
name: desktop-app
description: "Build a program with a window for Linux, Windows or Mac: which toolkit, a window that never freezes, settings, menus, icons and keyboard. Use for GTK, Qt, Tauri, Electron or Tkinter apps."
license: MIT
metadata:
  title: Desktop programs
  group: code
  credit: Chuck
  files: "*.ui, *.qml, tauri.conf.json, *.blp"
  when: "desktop app/desktop application/desktop program/gui app/gui program/gtk/gtk4/libadwaita/pyqt/pyside/qt app/qml/tauri/electron/tkinter/kirigami/avalonia, make/build/write/create/program + a gui/a gui for/with a window/graphical interface, script/command + a window for/graphical/gui"
---

# A program with a window

## Which toolkit

- One small thing for oneself: **Tkinter** (there with Python) or a local web page.
- For Linux, meant to look at home: **GTK 4 + libadwaita** (GNOME), **Qt 6 / Kirigami** (KDE). PySide6 also runs on Windows and Mac.
- One can do web, and it is to run everywhere: **Tauri** (small, needs a little Rust); **Electron** is heavy (150 MB) but the same everywhere.
- What the project has already wins.

## So that it feels right

- **Nothing that takes time in the window's own thread.** Files, network, reckoning beside it, the result handed back (`GLib.idle_add`, Qt signals, `invoke`). Over 100 ms: show that it works; over a few seconds: a way to stop it.
- Everything by keyboard: Tab goes round sensibly, Enter does the main thing, Esc closes, Ctrl+Q/W/S/Z/F do what they do everywhere.
- Keeps size, place and last file. Never asks "really?" where an *undo* is possible.
- An empty window says what to do. An error says what happened and what helps, not a number.
- Follow the desktop: its colours (light and dark), typeface, scaling, language. No fixed widths: German is a third longer.
- Settings in `~/.config/<name>`, data in `~/.local/share/<name>`, temporary things in `~/.cache/<name>`; write a file beside it and rename it, so that a power cut costs nothing.

## Order

1. Draw the window as text or on paper: what is *the* one thing one does here?
2. The matter itself without a window, with tests.
3. The window on top, thin.
4. Look at it with ```try start <command>```: narrow, wide, dark, large text, without a mouse, with no data and with ten thousand entries.

## What goes wrong most

- Freezes: see above. Crashes "sometimes": the window was touched from another thread.
- Closed, but the process stays: a thread or timer that nobody ends.
- Nothing is shown (GTK): `present()` missing, or the program ends at once because no window belongs to the application.
- Blurred at 150 %: pictures as SVG, no fixed dots.
- A thing vanishes in Python (Qt): no variable holds it.
- List of thousands of rows slow: use the list view with a model, not one widget each.

Then a `.desktop` file and an icon, and to others: ```skill package-for-linux```.
