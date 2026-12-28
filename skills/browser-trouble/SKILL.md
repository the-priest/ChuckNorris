---
name: browser-trouble
description: "Repair and tame the browser: slow, crashing, pop-ups, a foreign start page, sites that don't work, videos, sign-ins that are lost, moving to another browser. Use for Firefox, Chrome and their family."
license: MIT
metadata:
  title: Browser trouble
  group: computer
  credit: Chuck
  when: "firefox/chrome/chromium/brave/vivaldi/browser/zen browser + slow/crash/crashes/crashing/freezes/@broken/popups/ads/hijacked/notifications/start page/homepage/search engine/profile/wont load/memory/ram/move/import/bookmarks/default, website/site/page + doesnt load/wont load/not loading/broken in firefox/only works in chrome, video/youtube/netflix/spotify + doesnt play in the browser/not playing in browser/widevine/drm error, firefox/chrome/browser + keeps crashing/crashes all the time/keeps freezing, homepage/start page/search engine + changed/weird/different/strange/keeps coming back/hijacked"
---

# Browser trouble

## Whose fault? (one minute)

1. **Private window** (no add-ons, no cookies): works there → add-on or cookies.
2. **Another browser**: broken, too → network or the site (```skill network```, "is it down").
3. **A new profile** (`firefox -P`, `chromium --user-data-dir=/tmp/x`): works there → the profile.

## By what one sees

- **One site is broken**: delete *its* cookies and data (padlock › site data), not all. Ad blocker off for it. Clock right? Certificate errors are to be believed.
- **Slow, much memory**: `about:processes`, Chrome: Shift+Esc. One tab or one add-on is mostly to blame. Tabs that sleep; 200 of them belong into bookmarks. Graphics help: `about:support` › *Compositing* should say WebRender; Chrome `chrome://gpu`.
- **Crashes**: `about:crashes`, start it from the terminal, look at the first line. Graphics driver: try without hardware acceleration. After an update while it was open: start it again.
- **Pop-ups "your PC is infected"** in the corner: a site was allowed to send **notifications**. Settings › Notifications: remove. Not a virus.
- **Foreign start page, other search**: an add-on, or a rule of a company or a programme (`about:policies`, `chrome://policy`). Remove the add-on you don't know; ```skill pc-security``` if it comes back.
- **Signed out all the time**: cookies are deleted at closing, or strict protection.
- **Films don't play**: DRM on (Settings), Widevine is missing in Chromium builds; Netflix gives Linux only 720p or 1080p, that's its choice. H.264 missing: Fedora and openSUSE need the codecs.
- **Snap or Flatpak version** can't see a folder, a smart card, a password manager: packaged version, or give it the folder.
- "Already running": `pgrep -a firefox`; only when nothing runs, delete `lock` and `.parentlock` in the profile.

Firefox: `about:support` › *Refresh Firefox* keeps bookmarks and passwords and throws out the rest. Copy `~/.mozilla/firefox` before.

## Make it good

**uBlock Origin** (Firefox: the full one; Chrome only a smaller), a password manager instead of saved ones, few other add-ons: each can read all pages. Default: `xdg-settings set default-web-browser firefox.desktop`.

## Move

Bookmarks and passwords: *Import* in the new one, or export as HTML and CSV. The **CSV holds every password in plain text**: import, then `shred -u`. Between computers: the browser's sync, or copy the profile while it's closed.
