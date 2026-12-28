---
name: emulators
description: "Play old console and DOS games with emulators: which one, controllers, saves, sharper pictures, ScummVM and DOSBox. Use for RetroArch, Dolphin, PCSX2 and games that no longer run on today's PCs."
license: MIT
metadata:
  title: Old games, emulators
  group: computer
  credit: Chuck
  when: "emulator/emulators/retroarch/pcsx2/dolphin emulator/rpcs3/ppsspp/duckstation/dosbox/scummvm/mame/emulationstation/es-de/retro games/retro gaming/old console games, play + ps1/ps2/n64/gamecube/snes/nes/gameboy/game boy/wii/dreamcast/dos + games/game, retroarch/emulator/pcsx2/duckstation/dolphin + controller/gamepad/set up/slow, ps1/ps2/n64/gamecube/snes/gameboy/dreamcast + games/on linux/play"
---

# Old games

## Which

| | |
|---|---|
| Up to the 16-bit days, Game Boy | RetroArch (cores: *Mesen*, *bsnes*, *Genesis Plus GX*, *mGBA*) |
| PlayStation 1 / 2 / 3 / PSP | DuckStation / PCSX2 / RPCS3 / PPSSPP |
| Nintendo 64 / GameCube, Wii | *simple64*, *ares* / Dolphin |
| Dreamcast / arcade | Flycast / MAME, FinalBurn Neo |
| DOS / point and click | DOSBox Staging / **ScummVM** |
| Old Windows | Wine, Lutris: ```skill gaming``` |

As Flatpaks from Flathub: up to date and tidy. For the sofa: *ES-DE* in front of all of them; RetroDECK, Batocera.

Before you emulate: is there a new version (GOG, collections), or one that people wrote anew for today's PCs (OpenRCT2, OpenMW, Ship of Harkinian: need the original's files)?

## The files

The games: from **your own** discs and cartridges (disc: `cdrdao`, *ImgBurn*; cartridge: a reader for 50 €). I don't look for copies on the net. Many makers give old ones away or sell them; for homebrew see itch.io. BIOS: from your own console; several emulators do without.

Keep discs as CHD: `chdman createcd -i a.cue -o a.chd`: a third of the size, one file.

## Set up

1. Controller **first**, in the emulator: Steam Input off for it, or on, but not both. ```skill keyboard-and-mouse``` if it isn't seen.
2. Picture: true shape (4:3, whole numbers), then as wished: shader *CRT-Royale* or clean pixels. 3D ones: inner resolution 2 to 4 times, that's what makes it sharp.
3. Save **in the game**, too, not only states: states break with the next version.
4. Own settings for each game, not for all.

## Too slow, wrong

Compatibility list of the emulator, for just this game: tells the settings. Vulkan rather than OpenGL (AMD, Intel). First stutter: shaders are being made, comes once. Sound crackles: too slow, or more buffer. Laptop: on power, *performance*. PS3 and Switch-like things need a strong processor; a 15 W laptop does up to PS2 and GameCube well.

DOS: `mount c ~/dos`, `c:`, name of the game; too quick: `cycles = 12000`; sound: SoundBlaster 220/7/1 in its setup.

Saves belong into the backup: `~/.var/app/*/data`, `~/.config/retroarch/saves`.
