---
name: privacy
description: "Be tracked less without breaking everyday life: browser, search, phone, app permissions, traces in files, data at brokers. Use for privacy questions or before sharing photos and documents."
license: MIT
metadata:
  title: Being tracked less
  group: computer
  credit: Chuck
  hint: tracking, metadata in files
  when: tracking me/track me/being tracked/tracked/spying on me/ads follow/following me/collect my data/collecting my data, privately/private/anonymous/anonymously + internet/browse/use/browser/search/phone, privacy, location/metadata/exif/gps/hidden data + remove/from/photo/photos/pictures/before i post/strip/document, google/facebook + delete my data/knows about me/less/without/degoogle, delete my account/delete all my accounts, send home/sends home/phone home/phones home/telemetry/about me/data + linux/ubuntu/mint/windows/firefox/chrome/browser/apps + send/sends/know/knows/collect/collects/home
---

# Privacy that lasts

First: **from whom?** Advertisers, the flatmate, an employer, an ex, a state? The answers differ. Against advertising the steps below do nearly everything. Someone who is in danger (stalking, violence, journalism) needs more than a how-to: say so, look for the specialist help in their country, and don't change anything on a device that is being watched before they have thought that through.

Do what brings most for least trouble. One change a week that stays beats ten that annoy them until they undo it all.

## Big effect, small effort

1. **Browser with uBlock Origin**: Firefox (Enhanced Tracking Protection on "Strict") or Brave. That stops most tracking at a stroke. Not five add-ons: they make you stand out and see everything.
2. Another search engine as default (DuckDuckGo, Startpage, Qwant, Kagi).
3. **Phone**: delete apps that aren't used; location "only while using"; Android: Settings › Privacy › Ads › delete the advertising ID; iPhone: "Allow Apps to Request to Track" off. The phone knows more than the PC.
4. Google, Facebook, Microsoft: switch off activity history and personalised ads, and delete automatically after three months. They sign in, you guide.
5. DNS with a blocker for all devices at home: ```skill home-server``` (Pi-hole, AdGuard Home), or simply `dns.quad9.net` or a filtering one in the router.
6. Mail aliases for shops (SimpleLogin, addy.io, or `name+shop@`), so that a leak names its source.

On Linux itself there's little to do: telemetry is mostly off or asked. `ss -tup` shows who talks to whom.

**A VPN** hides your address from the site and the traffic from the café's Wi-Fi. It doesn't stop tracking by cookies, accounts and browser traits, and the VPN's owner now sees what the provider saw. Free ones live on exactly that. For being really unknown: the Tor Browser, as it is, without signing in anywhere.

## Traces in files

```bash
exiftool -G1 -a photo.jpg | grep -iE 'gps|serial|owner|artist|date|software'
```

Photos: `mat2 photo.jpg` makes a cleaned copy, `exiftool -all= -tagsfromfile @ -Orientation photo.jpg` keeps the right way up. Check the copy again. **Look at the picture itself too**: street sign, number plate, letter on the table, reflection, uniform.

Office files and PDFs: author, comments, tracked changes, hidden sheets, thumbnails: `mat2`. **A black bar over text in a PDF hides nothing**; the text is still below it. Turn the pages into pictures and check with `pdftotext` that it's gone.

## Get data out

By law they must say what they have and delete it (GDPR Art. 15 and 17; similar in California, Brazil, the UK). Write it in the user's name with ```skill official-letter```. JustDelete.me knows the way to the hidden "delete account" button. First save what they want to keep.

At the end two lists: done, and what still sees them, honestly.
