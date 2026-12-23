---
name: web-guidelines
description: "Check a web interface against the details that make it feel right: forms, focus, loading, touch, motion, text. Use when the user wants their UI, UX or site checked."
license: MIT
metadata:
  title: Web interface check
  group: code
  credit: Vercel (web-interface-guidelines, web-design-guidelines)
  hint: checks a page against good practice
  when: check my ui, review my ui, ui review, ux review, check my site, audit my site, best practices for the ui, form ux, ui/ux/user interface/usability + review/go over/check/feedback/whats bad/audit/critique/look over
---

# Web interface guidelines

Go through the files the user names (or the ones changed) and through the running page with ```browse```. Report as `file:line: what is wrong -> what to do`, grouped by file, no introductions. Fix them if you were asked to.

**Use**
- Everything works with the keyboard; focus is always visible (`:focus-visible`, never `outline: none` without something in its place); a dialog keeps the focus and gives it back.
- What is clicked is a `<button>`, what leads somewhere is an `<a href>` (so that Ctrl+click works). No `<div onClick>`.
- Targets are at least 24 px, on touch 44 px. `touch-action: manipulation`. No dead space between a checkbox and its label.
- What can't be undone asks first, or can be undone afterwards.
- The state is in the address: filters, tab, page, open panel. Back and forward work, the scroll place comes back.

**Forms**
- Every field has a `<label>`; the right `type`, `inputmode`, `autocomplete` and `name`. At least 16 px text on phones, or the page zooms.
- Pasting is never blocked. Enter sends. Spaces at the ends are cut off. `spellcheck="false"` for codes, addresses and names of accounts.
- The send button stays on until sending starts, then shows that it works; nothing is sent twice.
- Errors are next to their field, say how to fix it, and the first one gets the focus. What was typed is never lost; leaving with unsaved text asks.
- Placeholders are examples and end in `…`; they don't replace labels.

**While it loads and when it fails**
- Skeletons have the shape of what comes; nothing jumps. A spinner appears after ~200 ms and stays at least ~400.
- Every state is designed: empty, one, many, too long, failed, offline.
- `aria-live="polite"` for what appears by itself.

**Looks**
- Long text: `min-width: 0` in flex children, `text-overflow` or line clamping, `overflow-wrap`. Try a 60-letter name.
- Contrast 4.5:1 for text, 3:1 for icons and borders that mean something. Never colour alone.
- `tabular-nums` where numbers are compared. `…` not `...`, a no-break space in `10 MB` and key names. `text-wrap: balance` for headings.
- `color-scheme: dark` on `<html>` in dark mode; `<meta name="theme-color">` fits the background.
- Dates, times, numbers and money with `Intl`, never put together by hand.

**Motion**
- Only `transform` and `opacity`; never `transition: all`; can be interrupted; off or gentler with `prefers-reduced-motion`.

**Speed**
- Images with `width` and `height`; below the fold `loading="lazy"`, the main one `fetchpriority="high"`.
- Lists over ~50 rows are virtual or `content-visibility: auto`.
- No layout reads (`offsetHeight`, `getBoundingClientRect`) while rendering. Fonts preloaded, `font-display: swap`.
- Typing stays quick: no slow controlled inputs.

**Reading aloud**
- Icon-only buttons have an `aria-label`; decoration has `aria-hidden="true"`; pictures have an `alt` (empty when they only decorate). Headings go down in order. There is a skip link.

What only shows in use, check in the page: tab through it, make it narrow, zoom to 200 %, throttle the network, submit it empty.
