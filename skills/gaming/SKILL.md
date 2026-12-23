---
name: gaming
description: "Get games and Windows programs running on Linux: Steam, Proton, Wine, Lutris, Heroic, controllers, low FPS. Use when a game doesn't start, crashes, stutters or has no sound."
license: MIT
metadata:
  title: Games and Windows programs
  group: computer
  credit: Chuck
  when: steam game, game doesn't start, game won't start, game crashes, game won't launch, low fps, gog game, windows program, windows games, anti-cheat, on proton, with proton, using proton, proton ge, in wine, with wine, under wine, wine prefix, on lutris, in lutris, with lutris, in bottles, on heroic, in heroic, faugus launcher, my controller, my gamepad, an exe file, the exe file, run windows programs, a windows game, game/games/steam/proton/lutris/heroic/gog/wine + @broken/wont start/doesnt start/stutters/stutter/fps/lag/crashes/run it/get it running, controller/gamepad/joystick/xbox controller + @broken/steam/detected/game, get/run/play + running on this pc/on this pc + game/steam/cyberpunk/minecraft/fortnite/elden ring/gta, setup exe, run + exe, cyberpunk/skyrim/fallout/gta/minecraft/fortnite/valorant/witcher/baldurs gate/counter strike/cs2/diablo/roblox/world of warcraft/league of legends/hogwarts/red dead/assassins creed + run/running/play/crashes/launch/fps/install/start/mods/@broken/linux/slow
---

# Games and Windows programs

## Is it known?

First ```search``` "<game> protondb" and "<game> linux": what do people with the same card say, from the last months? With **anti-cheat** look at areweanticheatyet: some makers lock Linux out, and then nothing helps. Say so at once.

## Does the ground hold?

- Graphics: Vulkan works (`vulkaninfo --summary` names the card, not `llvmpipe`), with the **32-bit** parts, too (`lib32-…`, `:i386`, `.i686`). Otherwise ```skill graphics```.
- Space, and a Linux file system: games on NTFS make trouble with Proton.
- `ulimit -n` and `sysctl vm.max_map_count` (1048576 helps some).

## Steam

1. Compatibility: another Proton version (Experimental, the stable one before it, GE-Proton through ProtonUp-Qt).
2. Check the files. Delete the shader cache. A fresh prefix: **move** `steamapps/compatdata/<id>` away instead of deleting it: saved games can be in there.
3. See what it says: launch options `PROTON_LOG=1 %command%` → `~/steam-<id>.log`. Look at the first `err:` before the crash.
4. Helpful: `PROTON_USE_WINED3D=1` (is it DXVK?), `gamemoderun %command%`, `mangohud %command%`, `-windowed`.

## Without Steam (GOG, Epic, an .exe)

Heroic, Lutris, Bottles or Faugus take the setup off your hands; with `umu-run` Proton works without Steam: `WINEPREFIX=~/Games/<name> GAMEID=0 PROTONPATH=GE-Proton umu-run setup.exe`.
- **Each program its own prefix.** Never as root.
- Missing DLLs: `winetricks vcrun2022 corefonts d3dcompiler_47`, only what the log asks for.
- `WINEDEBUG=-all` for speed, `+loaddll,+seh` to look for something.
- Start it from its own folder: many look for their files there.
- A file from the internet: is it from where it says? Wine isn't a cage: a Windows virus can read your files through it.

## Runs badly

Measure with MangoHud: is the card at 99 % (lower the settings, FSR) or the processor? Stutters only the first time through: shaders, gets better. A laptop uses the weak card: `prime-run`. Power profile on performance. Full screen without the compositor, or `gamescope -W … -H … -f -- %command%`.

## Controller, sound, picture

- Controller: `evtest` or `jstest`; Steam Input on or off; Xbox by Bluetooth `xpadneo`, by radio stick `xone`; `steam-devices` for the rights.
- No sound: ```skill sound```. Black film scenes: GE-Proton (codecs). Wrong keyboard layout: set it in the prefix.

Change one thing, start it, look at the log. Start it for them and ask what they see, or look with ```screen```. Write down which version and options worked.
