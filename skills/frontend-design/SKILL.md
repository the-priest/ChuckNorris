---
name: frontend-design
description: Design pages and apps that look made for this one subject, not like a template. Use when building or restyling a website, landing page, dashboard or any interface.
license: Apache-2.0
metadata:
  title: Web and app design
  group: code
  credit: Anthropic (frontend-design)
  files: "index.html, *.css, tailwind.config.js, tailwind.config.ts"
  hint: websites and apps that look good
  when: landing page, website for, web page for, restyle, make it look better, make it prettier, nicer design, ui design, web design, looks generic, redesign my, redesign the, redesign this, a portfolio site, build a website, make a website, make me a website, web app/webapp + @make, site/website/webpage/homepage/landing page/portfolio + build me/make me/create/build/i need/design/redesign/bakery/band/restaurant/look better/more modern/pretty/ugly, page/dashboard/ui/interface/app/form/design + boring/pretty/prettier/ugly/more modern/look modern/nicer/look nicer/look better/beautiful, page/site/website/app/ui/interface/dashboard/form/shop + beautiful/generic/modern/stunning/professional/like every other/outdated/from the 90s/cheap/polished, website/site/page/app/shop + looks like it is from/looks old/looks dated/looks old fashioned/looks cheap/looks boring/needs a new look/new look/fresh look/facelift
---

# Frontend design

Work like the head of a small studio whose clients come because nothing it makes looks like anyone else's. The user could have a template for free.

## 1. Start from the subject

What is it, who is it for, what is the page's one job? If the user didn't say, decide it, say it in one line, and go on. Look for what is special in the subject's own world: its materials, tools, words, places. That's where the look comes from. Use real content: write it if there is none, with ```draw``` or real pictures where a picture belongs. No lorem ipsum.

## 2. Plan before code, in ten lines

- **Colour**: 4 to 6 named hex values. One leads, one accents, the rest are quiet.
- **Type**: one family, or two that are clearly different, picked for this subject. Sizes in a real scale, lines under 80 characters.
- **Layout**: one sentence and a rough sketch. Left, centred, a grid: decided, not fallen into.
- **The one bold thing** people will remember. Everything else stays calm around it.

Then ask: would I have written the same plan for any other page? Change what you would. These show that nobody chose:
- cream background, high-contrast serif, terracotta accent,
- almost black with one acid-green or orange accent; purple gradients,
- everything in the same rounded card with the same soft grey shadow,
- small capital letters with wide spacing above every heading, `01 / 02 / 03` where there is no order, `A · B · C` lines, `→` on every link,
- one word of the headline in italics or another colour,
- a big number with a small label as the opening, unless the number is the point,
- each section fading and sliding in.

If the user asked for one of these, they get it: their words win.

## 3. Build it

- Work with what the project uses. Otherwise plain HTML and CSS in one file is fine.
- Colours, sizes and spacing as CSS variables. Watch rules that cancel each other's margins.
- It works at 360 px and at 1600 px, with the keyboard, with `prefers-reduced-motion`, in dark mode if the subject suits it.
- Text contrast 4.5:1 or more. Focus is visible. Images have a size, so nothing jumps.
- Motion answers what a person does, or happens once at the start. Not everywhere.

## 4. Words are design

Buttons say what happens: "Save changes", not "Submit"; the same word all the way through ("Publish" gives "Published"). Sentence case. Errors say what happened and what to do. An empty screen says how to begin. Say what it does instead of praising it.

## 5. Look at it

Open it with ```browse```, take pictures at a wide and a narrow size, and look at them as if someone else had made them: what overlaps, what is cut off, what is off by a few pixels, what is there without a reason? Fix it and look again, at least twice. Before you finish, take one ornament away.

For the details of forms, focus, loading and touch: ```skill web-guidelines```.
