---
name: poster
description: Design a poster, flyer, cover, card or invitation that looks like a designer made it. Use when the user wants a printable or shareable picture with text, not a web page.
license: Apache-2.0
metadata:
  title: Posters and cards
  group: write
  credit: Anthropic (canvas-design)
  hint: posters, flyers, cards
  when: book cover, album cover, business card, invitation card, postcard, birthday card, menu card, a flyer, an invitation, a certificate for, a brochure, make a certificate, flyer/poster/invitation/brochure/leaflet/banner/certificate/business card/business cards/greeting card/birthday card/menu/voucher/place cards/thank you card + @make/for/our/my/birthday/wedding/restaurant/party/flea market/print, birthday invitation/wedding invitation/party invitation/invitation card/greeting card/business cards/business card/menu card/voucher/certificate/place cards + make/design/print/my/for/create
---

# Posters and other printed things

## First

What is it for, where will it be seen, from how far, in which size (A4, A3, 85 × 55 mm, 1080 × 1350 px)? Which words must be on it, exactly as written? Ask only for what is missing: a wrong date can't be repaired by design. Look for a logo and photos they have.

## An idea, not a decoration

Write two or three sentences: what does it feel like, and which **one** picture or shape carries it? Take it from the matter itself. Then:

- **One thing is big**, everything else clearly smaller. From across the room you see *that*; from near the rest.
- **Few words.** Title, when, where, one line. The rest behind a QR code.
- **Two typefaces at most**, with a strong difference in size (1 to 4 and more), not in ornament.
- **Two or three colours** plus black and white. One of them does the work.
- **Space is part of it.** The edge is at least 5 % of the width all round, and everything stands on common lines.
- Repeating a simple shape with patience looks richer than ten effects.

## Make it

Text and shapes in HTML/CSS or SVG with the size in millimetres, then a PDF: `chromium --headless --no-sandbox --no-pdf-header-footer --print-to-pdf=out.pdf file.html` with `@page { size: 210mm 297mm; margin: 0 }`. A picture made by ```draw``` can be the background or motif, but **words are always set as real text**, never drawn into the picture: they come out wrong there.

For a print shop: 3 mm bleed all round, pictures with 300 dpi, fonts embedded, thin black text pure black; ask the shop about its colour profile. At home: leave 5 mm free, printers don't reach the edge.

## Look at it

Turn it into a picture (`pdftoppm -r 80 -png`), ```look``` at it, once whole and small, as from afar, once near:
- Do you know in two seconds what it's about?
- Is anything cut off, on top of something, crooked, too close to the edge? Umlauts and accents there?
- Every date, name, price letter by letter against what they gave you. QR code: read it back (`zbarimg`).

Improve it at least once. Usually something can go. Then give them the PDF for printing and a PNG for sending. If they aren't sure about the direction: two that are really different, not two colours.
