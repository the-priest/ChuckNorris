---
name: ebooks
description: "Manage and convert e-books with Calibre, get them onto a Kindle, Kobo or phone, read PDFs on small screens. Use for epub files, readers that don't show a book, and library loans."
license: MIT
metadata:
  title: E-books
  group: computer
  credit: Chuck
  when: "calibre/epub/kindle/kobo/mobi/azw3/ebook reader/ereader/e-reader/tolino/pocketbook, ebook/ebooks/e-book/e-books + convert/read/send/put/organize/library, epub + kindle/kobo/convert/reader/tolino, for my kindle/on my kindle/on the kobo/on my kobo, convert + epub/mobi + kindle/kobo/reader"
---

# E-books

(Making a book of one's own: ```skill book-layout```.)

## Onto the reader

- **EPUB** is right for all of them. Kobo, PocketBook, Tolino: by cable into the memory, or Calibre "Send to device". Kobo is happier with *kepub* (Calibre plug-in KoboTouchExtended).
- **Kindle**: *Send to Kindle* (web page, app, or the device's own mail address) takes EPUB. By cable it needs AZW3 or KFX. MOBI is over.
- Phone: Moon+, KOReader, Librera; Apple Books.
- Not seen when plugged in: a cable that carries data, unlocked, "connect" pressed on the reader. ```skill external-drives```.

## Calibre

From its own site or Flatpak rather than an old package. It *copies* into its library: never tidy up there by hand.

- Details: mark the book, Ctrl+D, "Download metadata": right edition, series with number, cover.
- `ebook-convert in.epub out.azw3`; `ebook-meta book.epub`; many: `for f in *.mobi; do ebook-convert "$f" "${f%.mobi}.epub"; done`.
- From everywhere: *calibre-web* or Kavita on a home server.

## PDF on a small screen

Doesn't flow, so: 1. Is there an EPUB of it? 2. Cut the margins and turn it: `k2pdfopt in.pdf -dev kobo` makes it readable, columns too. 3. Convert only if it's plain text; tables and formulas break. A scan needs text recognition first (`ocrmypdf`).

## Something's wrong

- *No umlauts, squares*: font without the letters: choose another, or embed one.
- *Strange breaks*: Calibre › Edit book, or while converting "heuristic processing".
- *Not valid*: `epubcheck`; Calibre's "Check book".
- *Huge*: pictures; "Compress images" in "Polish books".

## Locked books

Copy protection (Adobe, Kindle, LCP) belongs to the seller's or the library's rules. Reading on allowed devices: help with that (Adobe ID, *Thorium* for LCP, the library's app). I don't take protection off. Without it: Project Gutenberg, Standard Ebooks (beautifully made), publishers without DRM, the author's own shop, many libraries' apps.
