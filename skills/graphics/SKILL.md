---
name: graphics
description: "Fix graphics drivers, screens and scaling on Linux: NVIDIA, a monitor not found, flicker, blurry or tiny windows, Wayland. Use for screen and graphics card problems."
license: MIT
metadata:
  title: Graphics and screens
  group: computer
  credit: Chuck
  when: amd driver, graphics driver, gpu driver, monitor not detected, screen tearing, blurry text, nvidia driver, nvidia drivers, my graphics card, my second monitor, my external monitor, screen flickers, screen is flickering, fractional scaling, screen sharing doesn't work, my refresh rate, monitor/screen/display/second screen/external screen/hdmi/displayport + not detected/recognized/recognised/detected/flickers/flickering/blurry/tearing/resolution/no signal/stays black/wrong resolution, graphics card/gpu/nvidia/amdgpu/radeon + driver/drivers/@broken/install, blurry + monitor/4k/scaling/text, everything/text/icons/letters/windows + tiny/too small/so small/huge/blurry + screen/monitor/4k/display/hidpi/tv, screen/monitor/display/tv + only shows/only does/stuck at/1024x768/640x480/800x600/30hz/60hz/resolution
---

# Graphics and screens

```pc
lspci -nnk | grep -A3 -Ei 'vga|3d|display'; echo "$XDG_SESSION_TYPE $XDG_CURRENT_DESKTOP"; uname -r
glxinfo -B 2>/dev/null | grep -Ei 'renderer|version'; vulkaninfo --summary 2>/dev/null | grep -E 'deviceName|driverInfo'
nvidia-smi 2>/dev/null; mokutil --sb-state 2>/dev/null; xrandr --query 2>/dev/null | head -20
journalctl -k -b | grep -iE 'nvidia|nouveau|amdgpu|i915|xe |drm|edid' | tail -30
```

`llvmpipe` as renderer means that the processor draws everything: the driver isn't working.

## Drivers

- **AMD and Intel** are in the kernel and Mesa: no driver from the maker's site. New card: newer kernel, newer Mesa, `linux-firmware`.
- **NVIDIA**: from the distribution, never the `.run` file from the site.
  - Ubuntu, Mint: `ubuntu-drivers devices`, then `sudo ubuntu-drivers install`. Debian: `nvidia-driver` (non-free). Fedora: RPM Fusion, `akmod-nvidia` (then wait until `modinfo nvidia` works, before restarting). Arch: the wiki's table for the right package. openSUSE: their NVIDIA repository.
  - Old cards need an older branch or stay with nouveau: look the model up with ```search```.
  - **Secure Boot** on: the module has to be signed (MOK), otherwise it isn't loaded.
  - Black after the update: start with `nomodeset`, look whether module and kernel fit: ```skill wont-boot```. Always have the headers for the running kernel.
- **Two cards in a laptop**: the desktop runs on the weak one, a program on the strong one: `prime-run <program>`, or `DRI_PRIME=1`.

## Screens

- Not found: cable, input chosen on the monitor, adapter (USB-C must carry DisplayPort), dock (DisplayLink needs its own driver). `cat /sys/class/drm/*/status`.
- Resolution or Hz missing: the cable or port can't do it (HDMI 1.4: 4K only at 30), or the monitor's data (EDID) aren't read.
- Arrange it with what the desktop has: its settings, `gnome-monitor-config`, `kscreen-doctor`, `xrandr` (X11 only), `wlr-randr`, Hyprland's or sway's own file.
- **Blurry** on Wayland with 125 % and the like: X11 programs are enlarged. Let the program itself run on Wayland (Electron: `--ozone-platform-hint=auto`), or in KDE "apply scaling themselves".
- **Flicker, tearing**: another Hz; try variable refresh rate off; laptop panels: `i915.enable_psr=0` or `amdgpu.dcdebugmask=0x10` once in GRUB with `e`, and only for good if it helps.
- Night light and colour: the desktop's settings; profiles with `colord`.

One change at a time, say before how it can be taken back (a black screen is hard to explain on the phone), then restart and check the renderer again.
