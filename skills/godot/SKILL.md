---
name: godot
description: "Build and repair Godot games: scenes, GDScript, physics, signals, exports and the errors Godot prints. Use for anything in a Godot project, or when a Godot game stutters, crashes or won't export."
license: MIT
metadata:
  title: Godot games
  group: code
  credit: Chuck
  files: "*.gd, *.tscn, *.tres, export_presets.cfg"
  errors: "script error: invalid, parse error: identifier, node not found: \""
  when: "godot/gdscript/tscn/.gd/project godot, characterbody2d/characterbody3d/rigidbody2d/animationplayer/tilemap/tilemaplayer/raycast2d/area2d/navigationagent, move_and_slide/physics_process/queue_free"
---

# Godot

Everything in a project is text: scenes (`.tscn`), scripts (`.gd`), `project.godot`. So you can write and change it all without the editor.

## First, look

- `project.godot`: `config/features` names the version (3.x and 4.x are two languages: `KinematicBody2D` / `CharacterBody2D`, `yield` / `await`, `onready` / `@onready`, `export` / `@export`). Never mix them.
- The main scene (`run/main_scene`), the autoloads, the input map. Actions that a script names but the map doesn't have are a frequent bug.
- Is there a program? `godot`, `godot4`, or the Flatpak (`flatpak run org.godotengine.Godot`). Same version as the project; a newer one changes files for good.

## Run it

```
godot --headless --path . --import               # after new files, once
godot --headless --path . --check-only --script res://player.gd
godot --headless --path . --quit-after 200       # starts, runs 200 frames, prints every error
```

Then really play it: ```try start godot --path .```. It shows frames a second, what is printed, and why it dies. `--debug-collisions` draws the shapes, `--verbose` tells what is loaded. **Read the first error, not the last**: the others mostly follow from it.

## What goes wrong most

- *Invalid call / null instance*: the path in `$Sprite/Hand` isn't there (renamed, moved), or it is asked for before `_ready`. `@onready var`, `%UniqueName`, `get_node_or_null`.
- *Freed object*: something was `queue_free()`d and is still used. `is_instance_valid(x)`, disconnect or clear the variable.
- Moves faster on a fast PC: something in `_process` without `* delta`. (In 4.x `move_and_slide()` multiplies by itself: `velocity` is per second, and gravity is `velocity.y += g * delta`.)
- Movement and collisions belong in `_physics_process`, looks in `_process`.
- Falls through the floor or doesn't hit: layer and mask (what I *am*, what I *look for*), a shape that is scaled (never scale a collision shape: change its size), too fast (continuous collision detection).
- Signal fires twice: connected in the editor and in code, too.
- `await` in a node that is freed meanwhile; `_ready` of the children comes before that of the parent.
- Mouse look jumps: `Input.mouse_mode = CAPTURED`, and use `event.relative` in `_unhandled_input`.
- Works in the editor, not exported: capitals in a path (`Hero.PNG`), a file not imported (`.json`, `.txt` have to be in the export filter), writing to `res://` instead of `user://`.

## Build it well

- One scene for each thing (Player, Enemy, Bullet), small scripts. Upwards by **signal**, downwards by call. A state machine as soon as there are more than three `if is_…`.
- Numbers to play with as `@export`; shared data (weapons, enemies) as `Resource` files.
- Types in GDScript (`var speed: float = 200.0`): errors come before the game runs, and it is faster.
- Pixel art: texture filter *Nearest*, stretch mode `canvas_items`, scale by whole numbers.
- Write `.tscn` by hand only for small things: `load_steps`, ids and `ext_resource` have to fit. For more, a small `@tool` or `--script` that builds the scene and saves it with `ResourceSaver`.

## Too slow

Look at the profiler or `Performance.get_monitor`. Usual: hundreds of nodes with `_process` (switch off what isn't seen: `VisibleOnScreenNotifier`), `get_node` and `load` in every frame, many draw calls (atlas, MultiMesh), shadows and too many lights, particles on the processor. A stutter at the first explosion is a shader being made: show it once behind the loading screen. Enemies and bullets by the hundred: keep and reuse them.

## Hand it over

Export templates must have the version of the editor. `godot --headless --path . --export-release "Linux" build/game.x86_64`. Then start **the exported game**, not the project, and play the first two minutes. Next: ```skill game-release```.
