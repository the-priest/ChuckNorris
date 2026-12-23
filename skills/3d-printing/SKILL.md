---
name: 3d-printing
description: Design parts for 3D printing as code (OpenSCAD, CadQuery), check that they can be printed, and fix failed prints. Use for STL files, slicer settings or a part that has to fit.
license: MIT
metadata:
  title: 3D models and printing
  group: code
  credit: Chuck
  hint: models from code, failed prints
  files: "*.scad"
  when: 3d print/3d printer/3d printing/3d model/stl/openscad/slicer/cura/prusaslicer/filament/3d printed/freecad, print + stick to the bed/warping/stringing/layer/layers/nozzle
---

# 3D printing

## Measure first

What does it have to hold, fit on, survive (sun, heat, water, load)? Every measure that touches something real: let them measure it with calipers, twice, and send a photo with a ruler in it (```look```). Guessing "a phone is about 75 mm" wastes a night of printing.

Does it exist? Printables, Thingiverse, MakerWorld: ```search``` first.

## Model as code

OpenSCAD for boxes, holders, brackets; **CadQuery** or build123d when edges need rounding and STEP is wanted. All measures by name on top, so that it can be changed:

```openscad
// phone stand, all in mm
phone_t = 9.5;   // thickness with its case
clear   = 0.3;   // play on each side
wall    = 2.4;   // 6 lines of a 0.4 nozzle
$fn = 64;
```

Look at it while you build: `openscad -o out.png --imgsize 900,700 --camera=0,0,0,60,0,30,300 x.scad`, from three sides, ```look```. Then `openscad -o x.stl x.scad`; the messages must not speak of "non-manifold". `admesh x.stl` or trimesh (`is_watertight`): closed, size as wanted?

## So that it can be printed

- **A flat side down.** Overhangs up to 45° without support; bridges up to 30 mm. Turn or split it instead of printing towers of support. Chamfers instead of roundings at the bottom.
- Walls at least 1.2 mm, better 2 to 2.4. Smallest details 0.8.
- **Play**: 0.2 mm per side for a tight fit, 0.3 to 0.4 for something that slides. Holes come out 0.2 to 0.4 too small. Print a small test ring with 0.1, 0.2, 0.3, 0.4 once: then you know the printer.
- **Weak between the layers**: lay it so that the force goes along them. A hook is printed lying down. Rounded inner corners.
- Screws: heat-set inserts for M3 (hole 4.0 to 4.2), or a nut trap. Elephant's foot: 0.4 mm chamfer at the bottom edge.

Material: PLA (easy, soft above 55 °C: not in a car), PETG (tough, outdoors for a while), ASA/ABS (sun, heat; closed printer, fumes), TPU (rubbery). For food: only for short contact; germs sit in the grooves.

## It went wrong

| You see | Try |
|---|---|
| Doesn't stick | wash the plate with washing-up liquid, nozzle nearer (Z offset), bed 60 °C PLA / 80 °C PETG, first layer slow, brim |
| Corners lift | brim, warmer bed, no draught, rounder corners |
| Threads between parts | dry the filament (PLA 45 °C, PETG 65 °C, 4 to 6 h), 5 to 10 °C cooler, retraction |
| Layers shifted | belts, something in the way, slower |
| Gaps, thin lines | clogged nozzle, wet filament, warmer, flow |
| Breaks along layers | warmer, less fan, turn the part |
| Spaghetti | it let go: see the first line |

One change at a time. Settings that suit most things: 0.2 mm layers, 3 to 4 walls, 15 % infill (gyroid). More walls make it stronger than more infill.

Hand over: STL (or 3MF), the source, which side down, material, layer height, support yes or no, about how long and how many grams (`prusa-slicer --export-gcode` says it). Don't leave a printer alone all night the first time: they do catch fire, rarely.
