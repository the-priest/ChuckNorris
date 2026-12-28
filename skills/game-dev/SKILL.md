---
name: game-dev
description: "Make a game that is fun to play: a small core first, game feel, levels, sound, for the browser, Godot or Python. Use for new games, or when one feels dull or sluggish."
license: MIT
metadata:
  title: Making games
  group: code
  credit: Chuck
  hint: small games, Godot, game feel
  files: project.godot
  when: make a game/make games/write a game/build a game/browser game/create a game/code a game/program a game/godot/unity/pygame/phaser/unreal/game engine/platformer/roguelike/tower defense/tower defence/game jam/game design, snake/tetris/pong/breakout/flappy bird/chess/sudoku/memory game/minesweeper/asteroids/pacman/wordle + @make/game/like/clone, game/tetris/snake/platformer/pong/chess/quiz/puzzle + browser/little/own/python/javascript/godot/two players/my kids/html/simple, my game/the game im making/our game + feels/jump/level/levels/enemies/enemy/player/score/controls/physics/better/fun/fps/sprite/sprites/collision
---

# Making games

## Ten seconds of fun first

What does the player *do* again and again, and why does it feel good? Jump, aim, match, dodge. Build only that, with grey boxes, and play it. If it isn't fun with boxes, no picture saves it. Everything else (levels, menu, story, points) comes after.

First version small enough to finish today. A finished small game beats a big one that never ends. Ask what they imagine only when the wish is open; for "a snake game" just build a very good one.

## With what

- **Browser, one HTML file** with canvas: anyone can play it at once, by link. The best start for small things. Phaser or Kaplay when it grows.
- **Godot**: 2D and small 3D, free, made on Linux, runs everywhere. GDScript. Files are text, so you can write scenes yourself; test with `godot --headless --path . --quit-after 200`.
- Pygame: to learn Python with. Unity, Unreal: when they know them already.

## The loop

Fixed steps for the world, drawing as often as the screen likes. Then it runs the same on every machine:

```js
let last = performance.now(), acc = 0; const STEP = 1/120;
function frame(now) { acc += Math.min(0.1, (now - last) / 1000); last = now;
  while (acc >= STEP) { update(STEP); acc -= STEP; } draw(acc / STEP); requestAnimationFrame(frame); }
```

State and drawing apart: `update` knows no canvas, so it can be tested. Keys as a set of what is held, not as events. Stop when the window loses focus.

## Feel, the difference between dull and good

- It answers **within the same frame**: something moves, flashes or sounds at each press.
- Platformers forgive: jump 0.1 s after the edge (coyote time), a press just before landing still counts, a short press jumps lower, falling is faster than rising.
- Hits: stop the picture for 50 ms, a little shake, particles, the thing squashes and stretches, a sound with slightly changing pitch. Little of each.
- Easing instead of straight movement; the camera follows softly and looks ahead.
- Hit boxes a bit smaller than the figure for enemies, bigger for what is collected.
- Dying is quick, the next try is there in under a second.

## Difficulty

New thing alone in a safe place › with a danger › together with something old › a rest. The first minute explains itself by playing, not by text. Rises in waves, not in a straight line. Chance that feels fair (a shuffled bag instead of dice).

## Pictures and sound

One palette of 8 to 16 colours, one size of pixels, shapes that can be told apart in black and white. Simple shapes with good movement look better than mixed finds from the web. Free: kenney.nl, OpenGameArt; note the licence of each. Sounds: `jsfxr`, WebAudio. Sound can be switched off, keys can be changed, never only by colour.

## Try it

Play it yourself, in ```browse``` or with ```try start <command>``` (it tells frames a second, leaks and crashes, too): start, lose, win, pause, small window, keys held, tab changed, touch. Steady 60 frames? High score still there after reloading? Then let **somebody else** play and say nothing: where do they get stuck, when do they smile?
