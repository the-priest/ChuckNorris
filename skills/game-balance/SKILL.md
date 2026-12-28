---
name: game-balance
description: "Make a game fair and exciting: difficulty curve, levels, enemies, prices, rewards and upgrades, with numbers and simulations. Use when a game is too easy, too hard, boring or grindy, or for level design."
license: MIT
metadata:
  title: Levels and difficulty
  group: code
  credit: Chuck
  when: "level design/difficulty curve/game balance/balance my game/game economy/loot table/drop rate/drop rates/skill tree/xp curve, too hard/too easy/too grindy/unfair/unbalanced/overpowered + game/boss/level/enemy/enemies/weapon/weapons/wave/waves, balance + weapons/enemies/classes/economy/upgrades/towers/units/cards, design/make/add/build + levels/level/boss fight/upgrades/power ups + for my game/in my game/to my game/platformer/roguelike/tower defense"
---

# Balance and levels

First the feeling, then the number: "in level 3 one should *just* make it". Without that there is nothing to balance towards.

## Numbers

- Put all of them in one place (a table, a resource file), none hidden in the code.
- Reckon in what the player feels: **time to kill** (life ÷ damage a second), **hits until dead**, minutes until the next upgrade. An enemy that takes 1 s or 6 s is another game.
- Change one thing, and by a lot (double, half). By 5 % nobody notices anything, you neither.
- Growth: costs × 1.15 for each step and income that grows more slowly keep an idle or upgrade game going. Adding always the same gets dull, doubling each time explodes.
- Simulate before you play: a script plays 10,000 fights or runs with simple rules. How often does one win, is there *one* thing that is always best? Chance with a fixed seed.
- Bad luck needs a floor: after so many blanks one hit for certain. 90 % that fails twice in a row feels like cheating.

## Difficulty

A wave, not a ramp: new thing in safety → use it → with something else → peak → rest. After a boss something easy that shows how strong one got.

Fair means: seen in time, understood why one died, back in the game within two seconds. Hard may be anything, unfair nothing. Offer help that shames nobody (more life, slower), chosen freely.

## Level

1. One idea for each level (moving floor, darkness).
2. Draw it as boxes, play it as boxes. Only then pretty.
3. Show, don't write: the first pit is so narrow that one can't fail, the second is the test.
4. Light, coins and movement lead the eye; a secret for those who look back.
5. Measure the jump: height and width that the figure can do, and keep gaps at 80 % of it at most. A small program can check whether every platform can be reached.

## Look at real play

Where do people die (write down place and cause), where do they stop, which weapon does nobody take? Raise the weak ones before you weaken the favourites. Play it yourself with ```skill playtest```, but others decide: you know the game too well, and find it too easy.
