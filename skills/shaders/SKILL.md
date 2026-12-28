---
name: shaders
description: "Write and repair shaders: GLSL, Godot shaders, WebGL and WGSL, for water, glow, outlines, dissolving and post effects. Use when something is to look special on the graphics card."
license: MIT
metadata:
  title: Shaders and effects
  group: code
  credit: Chuck
  when: "shader/shaders/glsl/hlsl/wgsl/fragment shader/vertex shader/webgl/webgpu/raymarching/shadertoy, water/glow/outline/dissolve/fire/crt/bloom/toon + effect + game/godot/unity/three/canvas/sprite"
---

# Shaders

A shader is asked for every dot: "what colour are you?", all at once, and none knows of its neighbour. Think in positions from 0 to 1, not in loops over dots.

## Always like this

1. Show the plainest thing: `COLOR = vec4(UV, 0.0, 1.0);`. Red to the right, green downwards: now you know where you are.
2. One step at a time, and look at every value *as a colour*. That's the debugger.
3. Look at it for real (```try```, ```browse```, a picture): you can't tell from the code.

## What almost everything is made of

- Shape from distance: `float d = length(p) - r;` then `smoothstep(e, -e, d)` with `e = fwidth(d)`: a clean edge at any size.
- Movement: `TIME` in `sin`, or shift the UV: `uv.x += sin(uv.y * 20.0 + TIME) * 0.01` (heat, water).
- Chance: noise from a texture (quick) or a hash; several sizes added (*fbm*) make clouds, fire, marble.
- Repeat: `fract(uv * 8.0)`, with `floor` as the number of the cell.
- Mix with `mix`, `step`, `smoothstep` instead of `if`.

## Recipes (Godot 4, `canvas_item`)

```glsl
shader_type canvas_item;
uniform vec4 colour : source_color = vec4(1.0);
uniform float gone : hint_range(0.0, 1.0) = 0.0;
uniform sampler2D noise;
void fragment() {
    vec4 c = texture(TEXTURE, UV);
    float n = texture(noise, UV).r;
    c.rgb = mix(colour.rgb, c.rgb, smoothstep(gone, gone + 0.05, n));   // burning edge
    c.a *= step(gone, n);                                                // dissolves
    COLOR = c;
}
```

- **Outline**: is this dot empty and one beside it (four samples, `TEXTURE_PIXEL_SIZE`) not? Then the outline's colour. The picture needs an empty edge.
- **White flash when hit**: `mix(c.rgb, vec3(1.0), flash)`, set from the script.
- **Glow**: bright parts, blurred across and then down, added. Most engines have it ready: use that.
- **Old screen**: bend the UV, dark lines with `sin(uv.y * height)`, colours shifted a little.

## When it doesn't work

- All black: a value below 0, division by 0, `pow` of something negative, texture not set, alpha 0. All white: far above 1.
- Pink or an error: read the *first* line; `1` instead of `1.0`, `vec3` and `vec4` mixed.
- Different on another card: undefined variable, `highp` missing on phones, a loop without a fixed end.
- Upside down: OpenGL counts from below, most pictures from above.
- Too slow: samples are what costs (blur in two passes, half the size), not the reckoning. Large transparent areas over each other are the worst.

Foreign shaders (Shadertoy) have a licence, too: without one it's "all rights reserved".
