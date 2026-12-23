---
name: prototype
description: Build something to throw away, quickly, that answers one question about an idea. Use when the user isn't sure how it should look, feel or work, or whether it can work at all.
license: MIT
metadata:
  title: Prototype
  group: think
  credit: Matt Pocock (prototype)
  hint: a quick trial version
  when: proof of concept, quick demo, try out an idea, not sure how it should look, a prototype, a mockup, a mock-up, rough version/quick mockup/quick version/quick and dirty/quick sketch/throwaway/just a demo, mockup/prototype/mock up + @make/throw together/quick/for/of, to see if it feels right/see how it feels/see if the idea works
---

# Prototype

It answers **one question**, and then it goes. Write the question down first. If the user isn't there, take the likeliest and say so.

## Does it look and feel right?

- Three versions that are **really** different: other layout, other order of things, other way to use it. Not three colours.
- Best inside the real page with real data, switched by `?variant=a`, with a small bar at the bottom to go from one to the next (arrow keys, too), only while developing. Otherwise one HTML file.
- Then look at them together: ```browse``` for pictures. The answer is often "the header of B with the list of C".

## Does the logic hold?

- The rules on their own, as pure functions without a screen, disk or network: this part may stay later.
- Around them the smallest thing to play with: a small terminal program or page that shows the whole state after each step, and lets you do each action with one key.
- Then play the awkward cases: cancel in the middle, twice the same, in the wrong order.

## Can it be done at all?

- Only the uncertain part, by the shortest way: this library, this device, this much data. Hard-code all the rest.
- Say before you begin what would count as yes and as no.

## Rules

- Marked as a prototype in its name, near where it would belong, so that nobody takes it for finished.
- Runs with one command. Data in memory, or in a file whose name says "throw me away".
- No tests, no care for errors, no nice structure. But show what is going on inside.
- An hour, not a day.

## After it

Write down the question, the answer, and what surprised you (into the spec, the plan, or a note). Then delete the prototype, or keep only the part that was meant to stay. Don't let it grow into the real thing: build that anew, with what you know now.
