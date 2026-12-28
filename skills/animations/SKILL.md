---
name: animations
description: "Make things move well in web pages and apps: easing, timing, transitions, scroll effects, smooth on weak devices, and off for those who don't want it. Use for CSS, Framer Motion or GSAP animation."
license: MIT
metadata:
  title: Motion on the screen
  group: code
  credit: Chuck
  when: "css animation/css animations/keyframes/framer motion/gsap/lottie/view transitions/micro interactions/microinteractions/scroll animation/scroll animations/page transition/page transitions/parallax/easing, animate/animation/animations + button/menu/page/card/modal/website/landing/janky/laggy/smooth/choppy/on scroll/transition"
---

# Movement

It has a job: show where something comes from, that it was understood, what belongs together. Without a job: leave it out. Who works with it all day thanks you for less.

## Numbers that fit

- Reaction to a press 80 to 120 ms; small things 150 to 200; panels, dialogs 200 to 300; the whole page at most 400. Going away is quicker than coming (about ⅔).
- **Coming: `ease-out`** (`cubic-bezier(0.2, 0.8, 0.2, 1)`), going: `ease-in`, from place to place: `ease-in-out`. `linear` only for what turns for ever.
- Small ways: 8 to 16 px and a fade, not from outside the screen. From 0.96 to 1, not from 0.
- Several: 30 to 50 ms after each other, all of it under 400.
- Things that are dragged: springs, which take over the speed of the finger, and can be interrupted at any time.

## Smooth

- Only `transform` and `opacity` (and `filter`, carefully). `width`, `top`, `margin`, `box-shadow` make the browser reckon again for every picture. A change of size: FLIP (measure before, after, move back, let go), or `layout` in Motion.
- `height: auto`: `grid-template-rows: 0fr → 1fr`, or `interpolate-size: allow-keywords`.
- `will-change` just before, and off again.
- On scrolling: `IntersectionObserver` or `animation-timeline: view()`; no reckoning in the scroll event. Don't take scrolling itself away from people.
- Reveal once, and what is there without JavaScript must be visible.

## For everybody

```css
@media (prefers-reduced-motion: reduce) {
  *, ::before, ::after { animation-duration: .01ms !important; transition-duration: .01ms !important; scroll-behavior: auto !important; }
}
```

Fading may stay; flying, zooming and parallax go. Nothing blinks more than three times a second. The focus has to be in the dialog at once, not after the movement.

## Look at it

Not in the code: with ```browse``` in pictures one after another, or DevTools › Animations at 10 % speed, processor slowed 6 ×. *Performance*: long frames over 16 ms, purple is layout. Then use it ten times in a row: does it get on one's nerves? Shorten it by a third; nearly always better.

Libraries: CSS first; Motion for React layouts; GSAP for long sequences; Lottie or Rive for drawn ones. In games: ```skill game-dev```.
