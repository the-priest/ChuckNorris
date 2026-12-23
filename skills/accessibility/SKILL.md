---
name: accessibility
description: Make a site or app usable with a keyboard, a screen reader, poor sight or a shaky hand, and check it against WCAG 2.2. Use when accessibility, contrast or ARIA comes up.
license: MIT
metadata:
  title: Accessibility
  group: code
  credit: Addy Osmani (accessibility-engineering)
  when: accessibility, a11y, wcag, screen reader, colour contrast, color contrast, keyboard navigation, make it accessible, accessible to everyone, accessible for, blind/color blind/colour blind/colorblind/disabled/deaf/bad eyes/visually impaired + use/people/users/site/app/see, contrast + too low/low/check/text, screenreader/screen reader
---

# Accessibility

The goal is WCAG 2.2 AA, and that a real person gets through. Tools find about a third; the rest you find by using it.

## Check

1. **Machine**: axe or Lighthouse on every kind of page and state (menu open, form with errors, dialog). `npx @axe-core/cli <address>` or axe in a ```browse``` page.
2. **Keyboard only**: Tab through everything. Can you reach and use it all, do you always see where you are, is the order sensible, do you get out of dialogs with Esc, and does the focus go back to where it was?
3. **Screen reader's view**: the browser's accessibility tree (```browse``` reads it). Every control has a name, a role, a state. Headings make a table of contents. Is there `main`, `nav`, a language on `<html>`?
4. **Eyes**: 200 % zoom and 320 px width without sideways scrolling; contrast 4.5:1 for text, 3:1 for big text, icons and borders of fields; nothing told by colour alone; dark and high-contrast mode.
5. **Hands**: targets at least 24 × 24 px, no dragging without another way, no time limits, nothing that moves and can't be stopped; `prefers-reduced-motion`.

## Repair

- The right element first: `<button>`, `<a href>`, `<label>`, `<select>`, `<dialog>`, `<details>`, `<table>` with `<th scope>`. They bring keyboard, focus and role along. No ARIA is better than wrong ARIA.
- A name for each control: visible text, `<label for>`, or `aria-label` for icons. What is seen should be in the name.
- Pictures: `alt` says what it's for; `alt=""` for decoration; charts also get their numbers as a table or a sentence.
- Forms: errors in text beside the field, tied with `aria-describedby`, `aria-invalid`, and focus on the first one. `autocomplete` on name, mail, address.
- What appears by itself: `role="status"` for news, `role="alert"` for errors, seldom.
- Own widgets (tabs, menus, comboboxes): exactly the ARIA Authoring Practices pattern with its keys. A finished, tested component is better than your own.
- `:focus-visible` with a strong ring; focus not hidden under a sticky bar (`scroll-padding`).
- On a change of page in a single-page app: new title, focus on the heading.

## Report

What stops someone comes first ("without a mouse nobody can pay"), then what makes it hard, then the rest. Each with place, rule number (such as 2.4.7), who it hits, and the fix. Say what you checked by machine, what by hand, and that nobody who needs it has tried it yet, if that's so.
