---
name: game-mods
description: "Install mods without wrecking the game: mod managers under Linux and Proton, load order, conflicts, finding the bad one, going back. Use for Skyrim, Minecraft, Stardew and other modded games."
license: MIT
metadata:
  title: Mods for games
  group: computer
  credit: Chuck
  when: "mod organizer/vortex/nexusmods/nexus mods/modrinth/curseforge/bepinex/smapi/script extender/skse/forge mods/fabric mods/modpack/load order/thunderstore/r2modman/prism launcher, mod/mods/modding + install/minecraft/skyrim/fallout/stardew/game/games/crash/crashes/cyberpunk, mods/modpack/modded + minecraft/skyrim/fallout/stardew/cyberpunk/game + crashes/crash/install/startup/start"
---

# Mods

## Before

1. Does the game run **without** mods, once to a save? 2. Copy the saves and note the game's version. 3. Updates: Steam › Properties › only when I start it. A patch breaks more mods than anything. 4. Online with anti-cheat: mods get accounts banned. Not there.

## With what

| | |
|---|---|
| Minecraft | **Prism Launcher**: one instance for each pack; mods from Modrinth. Fabric, Forge, NeoForge don't mix; game version, loader and Java have to fit |
| Bethesda games | **Mod Organizer 2** (keeps the game folder clean), under Linux by *Steam Tinker Launch* or its Linux installer; LOOT for the order; the script extender for exactly this version |
| Unity games | BepInEx, r2modman (Thunderstore) |
| Stardew Valley | SMAPI: in its log every fault stands in plain words |
| Steam Workshop | simply subscribe |

Under **Proton** the game believes in a Windows: folder in `…/steamapps/compatdata/<id>/pfx`. `protontricks <id>` for a missing runtime. A mod that brings its own DLL (`winhttp.dll`, `dinput8.dll`) needs in the launch options: `WINEDLLOVERRIDES="winhttp=n,b" %command%`. Capital letters: Linux knows two folders `Textures` and `textures`: a manager sorts that out, dragging by hand doesn't.

## Install

Read the mod's page: needs what, not together with what, order, last comments. Then **five at a time**, start, play a minute, go on. A hundred at once and a crash: nobody finds that. Only from known places; an `.exe` instead of a mod: no.

## It crashes

1. The log: it nearly always names the mod. Minecraft `logs/latest.log`, `crash-reports/` (first *Caused by*, last *Suspected Mods*); `BepInEx/LogOutput.log`; Skyrim with *Crash Logger*.
2. Missing dependency? Wrong version? Two that change the same?
3. No hint: **half them**. Half of the mods off, start; the bad half again by half. 100 mods are seven starts. Keep what belongs together together.
4. Doesn't start since today: what updated itself?

```try start``` and ```bg log``` help to read along. *Out of memory* in Minecraft: 4 to 8 GB, not 16.

Taking a mod out in the middle of a save can ruin it (scripts stay in it): new game, or a save from before. Write a list of what you have (`Export` in the manager): the pack that finally runs is worth a copy of the whole folder.
