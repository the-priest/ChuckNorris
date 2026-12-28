---
name: ai-pictures
description: "Make and change pictures with image models, on this computer or by a service: which one, how to describe a picture, same character again, text in it. Use for ComfyUI, Stable Diffusion and prompts for images."
license: MIT
metadata:
  title: Make pictures with AI
  group: computer
  credit: Chuck
  when: "comfyui/stable diffusion/sdxl/automatic1111/midjourney/controlnet/inpainting/text to image, ai + image/images/picture/pictures/art/artwork + generate/generator/make/create/prompt/locally, image prompt/image generation/image generator/image model, midjourney prompt/image prompt/prompt for an image/prompt for a picture, prompt + midjourney/dalle/stable diffusion/flux"
---

# Pictures by a model

A drawing with clear lines (logo, diagram, icon) is better made by hand as SVG: ```skill icons-and-svg```, ```skill logo```. This is for photos, paintings, moods.

## Where

- **A service**: best pictures, a few cents each, the words go there.
- **Here**: from 6 GB of graphics memory with small or squeezed models (GGUF, fp8), 12 and more for the large ones. ComfyUI from its git in a Python environment; AMD with ROCm or, slowly, without. Processor alone: minutes for each picture. Which model is good *now*: ```search```.

Read the model's licence: some are not for business.

## Describe it

As one tells a photographer or painter, whole sentences for newer models:

**What** (who does what) → **where** → **light** → **how it is taken or painted** (35 mm, from below, gouache, risograph) → **mood, colours** → shape (16:9).

> An old lighthouse keeper mends a net at a wooden table, seen through the window from outside, warm lamp inside and blue dusk around, light rain on the glass, 50 mm photograph, quiet

- Say what is to be there, not what isn't ("empty street", not "no people").
- One idea for each picture. "Masterpiece, 8k, trending" does nothing any more.
- Writing in it: short, in quotation marks, and check it letter by letter; or put it on afterwards.

## Work like this

1. Four small ones, quickly. Choose one, keep its *seed*.
2. Change **one** thing at a time.
3. The right one again larger; mend spots by painting over them (*inpaint*): hands, eyes, writing.
4. The same figure again: a reference picture, or a small training (LoRA) with 15 to 30 pictures.
5. A pose or a building exactly: ControlNet with a sketch or depth picture.

Look at it with ```look``` before you hand it over: fingers, teeth, mirror images, shadows, letters, too many legs.

## Not

No real people in things they never did, nobody undressed, no children in anything of that kind, no imitation of a living artist by name to sell it. Where it could be taken for real (news, products, a flat to let) it has to say that it's made.

Won't fit (*out of memory*): `--lowvram`, smaller first and enlarge afterwards, squeezed model, close the browser. Black picture: half precision of the VAE (`--no-half-vae`, `--fp32-vae`).
