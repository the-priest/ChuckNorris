---
name: game-art
description: "Get graphics into a game: pixel art drawn by code, sprite sheets, animations, tiles, palettes and free assets with their licences. Use when a game needs sprites, tiles, characters or a look of its own."
license: MIT
metadata:
  title: Sprites and game graphics
  group: code
  credit: Chuck
  when: "pixel art/pixelart/sprite sheet/spritesheet/tileset/tile set/sprites for, draw/make/create/need/find/animate + sprite/sprites/tiles/game assets/game art/game character/walk cycle/enemy sprite, assets/graphics/art/textures + my game/our game/the game/a game, free game assets/kenney/opengameart, idle animation/walking animation/attack animation"
---

# Game graphics

One look, held to. Ten plain things that belong together are prettier than ten beautiful ones that don't.

## Fix these first

- **Size**: tile 16 or 32, figures one or two tiles high. Never mix: a dot of the picture has the same size everywhere, scaled by whole numbers, filter *nearest*.
- **Palette**: 8 to 32 colours for all of it (lospec.com has ready ones). Figures light and strong, background duller and darker, danger has a colour of its own.
- **Light** from one side, the same everywhere (mostly top left). Outline: all dark, or none.
- The figure must be known by its shape alone: fill it black and look.

## Where from

1. **Free and ready**: kenney.nl (CC0), opengameart.org, itch.io (free assets). Read the licence of *each*: CC0 needs nothing, CC-BY a name in the credits, "non-commercial" is out if it is ever sold. Keep a `CREDITS.md` with name, link and licence from the start.
2. **Drawn by code**: for shapes, tiles, effects, simple figures. A picture as text is easy to change:

```python
from PIL import Image
P = {'.': (0,0,0,0), 'k': (26,20,35,255), 'r': (205,60,60,255), 's': (240,190,150,255)}
ART = ["..kkkk..", ".krrrrk.", ".kssssk.", ".kskksk.", "..kssk.."]
im = Image.new("RGBA", (len(ART[0]), len(ART)))
im.putdata([P[c] for row in ART for c in row])
im.resize((im.width*8, im.height*8), Image.NEAREST).save("look.png")   # to look at
im.save("hero.png")
```

Look at the large one with ```look```, change letters, look again. Half a figure and mirrored is quicker, and even.

3. Made by an image model: fine for a mood or a background. Sprites that fit each other hardly come out of it. Shops want it said.

## Movement

- Few pictures, clear ones: standing 2, walking 4 to 8 (contact, down, passing, up), blow 3 (**wind up long, hit short, recover**), 8 to 12 a second.
- Squash at landing, stretch in the jump, a white flash when hit, two pictures of dust: does more than ten more in-betweens.
- Sheet: all cells of one size, feet on the same line, a dot of space around each (no foreign colours at the edge). A JSON or the row beside it says what is what.

## Tiles

Seamless: put 3 × 3 of it side by side and look for a pattern. A set needs the middle, 4 edges, 4 corners outside and 4 inside; two or three other middles against the wallpaper look.

Last: put it into the running game and look at it there, at its real size. What looks good alone may vanish on the background.
