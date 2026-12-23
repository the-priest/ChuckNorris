---
name: book-layout
description: "Turn a manuscript into a book: an e-book that works on every reader, and a PDF for print with proper typesetting and cover. Use for novels, family stories, cookbooks, self-publishing."
license: MIT
metadata:
  title: Making a book
  group: write
  credit: Chuck
  hint: e-books and print PDFs
  when: ebook/e book/epub/manuscript/kindle/self publish/self publishing/print book/photo book/paperback/book cover/cookbook + @make/turn/into/print/layout/publish/convert/cover/typeset/from, book out of/make a book/a book from/publish my book/typesetting, novel/book/manuscript/ebook/memoir/cookbook + kindle/epub/kdp/print/printed/layout/typeset/format/amazon/cover/self publish/publish
---

# Making a book

## First clean the text

Everything into **one** Markdown source; layout comes from it, never by hand. From Word: `pandoc in.docx -t markdown --wrap=none -o book.md`. Then:

- Chapters as `#`, breaks within a chapter as `* * *`, italics kept.
- Typographic quotes in the style of the language („…“, «…», “…”), dashes, `…`, no double spaces, no empty lines for distance, no tabs.
- Is it corrected? Offer a list of mistakes with place and suggestion; the author decides. No quiet changes in someone's text.
- Pictures: at least 300 dpi at the printed size; rights cleared; captions.

Ask: for whom, how many, print or e-book or both, which size, a shop or only the family?

## E-book

```bash
pandoc book.md meta.yaml -o book.epub --toc --toc-depth=1 --split-level=1 --epub-cover-image=cover.jpg --css=epub.css
epubcheck book.epub
```

`meta.yaml`: title, author, `lang`, rights, ISBN if there is one. CSS short: indents instead of gaps between paragraphs, none on the first after a heading; no fixed fonts or sizes: the reader decides. Cover 1600 × 2560. Look at it in several (Foliate, Calibre, Kindle Previewer), also in dark mode and with large text. Amazon takes EPUB.

## Print

**Typst** or LaTeX (`memoir`, `scrbook`) make beautiful pages; Word files rarely do. Size: novel 125 × 190 or 135 × 210 mm, cookbook 200 × 250, A5 for the family.

- **Mirror margins**, inside wider (18 to 22 mm, more with many pages). 60 to 70 characters a line, 10 to 11.5 pt in a book face (EB Garamond, Libertinus, Source Serif), line spacing about 1.35.
- Justified with hyphenation **in the right language**. No lonely last line at the top of a page, no single word as last line of a chapter.
- Chapters begin on a right-hand page, a third down, without a running head. Page numbers from the text on.
- In front: half title, title, imprint (name, address, year, picture and font credits, ISBN), dedication, contents. At the back: thanks, about the author.
- Embedded fonts, black text pure black, pictures as the printer wants them; bleed 3 mm when something runs to the edge; PDF/X if asked. Pages divisible by 4.

Cover: back + **spine** + front in one piece. Width of the spine = pages ÷ 2 × paper thickness (the printer's calculator says it). Readable as a stamp-sized picture. ```skill poster```.

## Look

All pages as small pictures side by side (`pdftoppm -r 40`, `montage`), then page by page: headings alone at the foot, holes, pictures on the wrong page, wrong hyphenation. Order **one proof copy** before a hundred, and read it on paper: one finds everything there.

## Out

Print on demand (Amazon KDP, BoD, Epubli, Lulu, IngramSpark): no stock, a few euros a copy; compare who keeps what, exclusive or not, where it can be bought. Small runs for the family: a copy shop with binding, or the printer in town from 30 up. ISBN: from the national agency, or the service gives one. Copies to the national library are often compulsory. Price and tax: the author decides; blurb: ```skill copywriting```.
