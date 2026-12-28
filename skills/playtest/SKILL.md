---
name: playtest
description: "Test a game the way a player and a tester would: play it, break it on purpose, measure it, and write down what is wrong and why. Use to find bugs in a game, or to say whether it is any good."
license: MIT
metadata:
  title: Play a game to test it
  group: code
  credit: Chuck
  hint: "play it, break it, say what's wrong"
  when: "playtest/play test/playtesting, test/try/play + my game/our game/this game/the game + bugs/bug/break/breaks/crash/crashes/everything/properly/through/see if/until/works/fun, find + bugs/bug/glitches + game/level/boss, play my game, game + playable/beatable/too hard to play, bugs/glitches + in my game, try/play/test + my game + out/feedback/honest, try my game out/test my game/try out my game, my game + feedback + bugs/find"
---

# Playing to find out

Two hats, one after the other: the **player**, who wants to have fun, and the **breaker**, who wants it to fall over.

```try start <command>``` puts the game on a screen of its own; ```try``` with action lines plays it. For a page: ```browse```. For one that is open already: ```try window <title>```.

## 1. As a player (first, and only once is it the first time)

Start it and know nothing. What do I see, what am I to do, how long until I *do* something? Which key do I try first, and does it do that? Note every place where you had to think about the controls instead of the game. Play on to the end of what there is: win once, lose once.

## 2. Break it

- Menu: every button, back, twice fast, with the keyboard only. Pause in the jump, in the dialog, while loading. Quit in the middle and come back: is the progress there?
- Two keys against each other (left and right), all at once, held for ten seconds, pressed in the moment a scene changes.
- Walls and corners: push along every one, jump into each corner, leave the level.
- Numbers: nothing left, all full, buy with too little, a hundred of something, score over 9999.
- Window: smaller, full screen, another shape; focus lost while a key is held.
- Death: die twice at once, die and win at the same moment, restart twenty times (does memory grow?).
- Then let chance do it: `wild 60s`, three times. Its number (`seed=`) plays the same again.

## 3. Too fast for you?

Looking, thinking and pressing takes you seconds. Set up reflexes: `when 640,300 dark press space for 20s`, several in a row. Look with `watch 2s 8` what is where when something comes, then choose the points. To see late levels, use the game's own cheats, or build one in for testing (start level, no damage) and take it out again.

## 4. Measure

Read what comes back with each step: frames a second and the worst one (over 50 ms is felt), memory over five minutes of play, errors while nothing seems wrong. "NOTHING changed" after a key is a finding: is the key dead, or the window without focus?

## 5. Write it down

Each bug so that somebody else gets it, too:

> **Falls through the lift in level 2** (every time) — jump while it goes up. Expected: stands on it. Log: `…`. Cause: `lift.gd:41` moves it in `_process`, the player in `_physics_process`.

Look for the cause in the code before you write "sometimes". Sort: *can't go on* / *ruins it* / *ugly*. Then what is **good**, so that it stays.

When something was fixed: ```try again``` does the very same inputs once more. Is it gone, and is what worked before still working?

Is it fun? Say honestly what you can judge (pace, clearness, whether a loss feels fair) and what only people can: give it to three who have never seen it, say nothing, watch where they stop.
