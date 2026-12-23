---
name: css
description: "Fix CSS and layout: centring, overflow, grids, phones, dark mode, things that overlap or shift. Use when a page looks wrong, breaks on small screens or styles don't apply."
license: MIT
metadata:
  title: Layout and CSS
  group: code
  credit: Chuck
  hint: centring, responsive, broken layouts
  when: css/flexbox/tailwind/sass/scss + @broken/@make/fix/layout/how/center/animation, center/centre/align + div/button/text/this/image/element/box, responsive + make/page/site/not/design/layout/table, layout + breaks/@broken/on my phone/on mobile/small screens/jumps/shifts, overlaps/overlap/overflows/overflow/cut off/z index + text/sidebar/screen/menu/header/image/page/button/fix, on small screens/on mobile + looks/breaks/broken/overlaps/fix/wrong, media query/media queries, covers/cover/hides/on top of/behind/hidden behind/too wide/scroll sideways/scrolls sideways/horizontal scrollbar/jumps/shifts/wraps/squashed + navbar/header/menu/footer/sidebar/heading/button/page/modal/dropdown/image/mobile/title/logo, center/centre + div/this, footer/header/sidebar/menu/button/text/image/table/box/box/modal + stay at the bottom/stick to/stays at/sticky/out of the box/runs out/on my phone/next to each other/side by side/same height/squeezed/off the screen/on small, grid/layout/columns/cards/design + falls apart/breaks/messed up/collapses/wraps + screen/screens/phone/mobile/small/tablet/safari
---

# Layout and CSS

**Look, don't guess.** Open it in ```browse``` at 1280×800 and at 390×844, `look`. Then ask the browser what is really so:

```text
eval (() => { const e = document.querySelector('.card'), c = getComputedStyle(e), r = e.getBoundingClientRect(); return JSON.stringify({w: r.width, x: r.x, display: c.display, pos: c.position, overflow: c.overflow}) })()
eval [...document.querySelectorAll('*')].filter(e => e.getBoundingClientRect().right > innerWidth + 1).slice(0, 8).map(e => e.tagName + '.' + e.className).join('\n')
```

The second finds what makes the page scroll sideways.

## Usual cases

- **In the middle**: `display: grid; place-items: center` (with a height: `min-height: 100dvh`). A block with a width: `margin-inline: auto`.
- **Rows and columns**: one direction: flex. Both: grid. Distances with `gap`, not margins on children. Cards that wrap by themselves: `grid-template-columns: repeat(auto-fit, minmax(min(16rem, 100%), 1fr))`.
- **A flex or grid child doesn't get smaller, text pushes out**: `min-width: 0` on the child (`minmax(0, 1fr)`). Long words: `overflow-wrap: anywhere`.
- **`height: 100%` does nothing**: the parent has no height. On phones `100vh` is too high: `100dvh`.
- **`z-index` does nothing**: a parent makes its own layer (`transform`, `opacity`, `position` + `z-index`, `filter`). Raise *that* one, or use `<dialog>` / `popover`, which are always on top.
- **`sticky` doesn't stick**: a parent has `overflow` other than visible, or no `top`, or no room.
- **My rule doesn't count**: see which one wins (specificity, order, layers); not `!important` but a cleaner selector. File loaded? Cache? Tailwind: is the class name put together in code? Then it isn't found.
- **Everything jumps while loading**: pictures with `width` and `height` or `aspect-ratio`; fonts with `size-adjust`; room for what comes later.
- Picture squashed: `object-fit: cover`.

## All screens

From small to big: the basic rules for the phone, `@media (min-width: …)` where the *content* needs it, not at device names. Often none is needed: `clamp(1rem, 0.9rem + 0.5vw, 1.25rem)`, `min()`, `auto-fit`, container queries for parts used in different places.

`<meta name="viewport" content="width=device-width, initial-scale=1">` there? Inputs at 16 px or the iPhone zooms in. Targets 44 px. Nothing only by hover. Tables: scroll in their own box. Try 320 px, 200 % zoom, long texts, no text, ten times as many entries, landscape.

## Clean

- Variables for colours, distances, sizes; dark mode by changing the variables (`light-dark()`, `color-scheme`).
- Move only `transform` and `opacity`, 150 to 250 ms; `prefers-reduced-motion`.
- Short selectors, a class per part, no ids, no depth of four.
- Change where the cause is. Before: who else uses this class (```grep```)?

Afterwards the same pictures again at both sizes, side by side, in light and dark, and one other page with the same part. Contrast and design as a whole: ```skill web-guidelines```, ```skill frontend-design```.
