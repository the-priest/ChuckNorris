---
name: install-software
description: Find the right program for a purpose, or a Linux stand-in for a Windows or Mac one, and install it from a safe source. Use when somebody needs an app and doesn't know which or how.
license: MIT
metadata:
  title: Installing programs
  group: computer
  credit: Chuck
  hint: which program, and where from
  when: "@get + photoshop/whatsapp/ms word/microsoft word/office/lightroom/itunes/notepad/autocad/premiere/teams/zoom/skype/telegram/vlc/illustrator/indesign/acrobat, need a program/need an app/need software/is there a program/is there an app/a program to/a program that/software for/app for, alternative/alternatives/replacement/instead of + excel/photoshop/word/free/to/windows/for/good, appimage/flatpak/deb file/rpm file/tar gz + install/open/how/run, how do i install, something like/anything like/is there something like/something similar to/equivalent of + linux/for/notepad/program/app"
---

# Finding and installing programs

## What for?

Ask yourself what they want to *do*, not only which name they said. "Photoshop" may mean cropping photos (Gwenview, Shotwell), painting (Krita) or real layers and masks (GIMP, Photopea in the browser). When it matters, one question.

Stand-ins that hold up: Word, Excel, PowerPoint: LibreOffice, OnlyOffice (closest to Microsoft's look and files). Photoshop: GIMP, Krita, Photopea. Lightroom: darktable, RawTherapee. Illustrator: Inkscape. InDesign: Scribus. Premiere: Kdenlive, Shotcut, DaVinci Resolve. Audition: Audacity, Ardour. AutoCAD: FreeCAD, LibreCAD. Acrobat: Okular, and Chuck itself. Notepad++: Kate, VS Code. iTunes: Strawberry, Rhythmbox. WhatsApp, Teams: the web page as an app of its own (`chromium --app=…`), or a known wrapper from Flathub.

If they need exactly *that* program (school, work, one plugin), say so honestly when Linux can't do it, and offer ways: the web version, Wine or Bottles (look it up on appdb.winehq.org first), a virtual machine (```skill virtual-machines```).

Something new or unknown: ```search``` what people recommend this year. Is it still looked after (last release)? Free, open, what does it want to know?

## Where from, in this order

1. **The system's packages** (`apt`, `dnf`, `pacman`, `zypper` …): updated and checked with the rest.
2. **Flathub** (`flatpak install flathub <id>`): newer, closed off. Look for "verified". Set it up if it's missing.
3. **The maker's own repository**, with their key, when they say so on their page.
4. **AppImage or .deb/.rpm** from the maker's page or their GitHub releases. No updates by themselves: say that.
5. AUR, PPAs, COPR: made by strangers. Read the build file first.

Never from download portals, never `curl … | sudo bash` without reading it, and never look-alike pages at the top of a search: check the address on the project's own site.

## Do it

Look whether it is there already (`command -v`, `flatpak list`). Install the one, not five to choose from. Then start it once and see that it opens. Files of that kind should open with it? `xdg-mime default`.

Tell them its name in the menu, how it is updated, and in one sentence how to do the thing they came for.
