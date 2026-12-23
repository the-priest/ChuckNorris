---
name: battery
description: Make a laptop's battery last longer and fix sleep, waking up, charging and lid problems. Use when the battery drains fast, also while asleep, or the laptop doesn't wake up.
license: MIT
metadata:
  title: Battery and sleep
  group: computer
  credit: Chuck
  when: battery life, drains fast, not charging, won't charge, doesn't wake up, won't wake up, lid closed, closing the lid, battery drains, battery is empty, battery lasts, laptop doesn't sleep, laptop won't sleep, doesn't suspend, won't suspend, wakes up by itself, doesn't hibernate, laptop battery, battery + @broken/lasts/hour/hours/drains/percent/health/life/replace, laptop/notebook + wont charge/not charging/doesnt charge/doesnt sleep/doesnt go to sleep/wont suspend, lid + sleep/close, doesnt go to sleep, charge past, my battery + @broken/drains/hours/empty/health/save/last, @pc/battery + dies after/unplugged/off the charger/without the charger/empty after/empty in/only lasts/dead after
---

# Battery and sleep

```pc
upower -i $(upower -e | grep -m1 BAT); cat /sys/power/mem_sleep; powerprofilesctl 2>/dev/null
grep . /sys/class/power_supply/BAT*/{cycle_count,capacity,charge_control_end_threshold} 2>/dev/null
systemctl is-active tlp power-profiles-daemon tuned auto-cpufreq 2>/dev/null
```

`capacity:` in upower is what is left of the battery's first strength. Under ~70 % no setting brings the hours back: a new battery does.

## Lasts longer

Measure first: `energy-rate` in watts, on battery, doing what they normally do, for some minutes. 4 to 8 W is good, 15 W at rest isn't. Then in the order of what it brings:
1. **Screen**: brightness, 60 Hz on battery, dark after 3 minutes.
2. **What never rests**: `sudo powertop` (wakeups), `ps --sort=-%cpu`. Browser with video that isn't decoded by the card, chat programs, syncing, indexing.
3. **The strong graphics card** should sleep: `cat /sys/bus/pci/devices/*/power/runtime_status`, `nvidia-smi` must not hold it awake; `prime-select on-demand`.
4. **One** power manager: `power-profiles-daemon` (or `tuned`), **or** TLP. Never two. With TLP the defaults are good.
5. Bluetooth, keyboard light, sticks that nobody uses.

`powertop --auto-tune` can put mice and keyboards to sleep: only try it, don't make it permanent blindly.

**Lives longer**: stop charging at 80 % if it's mostly plugged in: `charge_control_end_threshold` (ThinkPad, ASUS, Lenovo, Framework, …), in the desktop's settings or the BIOS.

## Empty after a night

`mem_sleep` says `[s2idle]`: it only dozes. If `deep` is there: try it with `echo deep | sudo tee /sys/power/mem_sleep`, does it wake up again? Then for good: `mem_sleep_default=deep` on the kernel's line. If there is only s2idle: what keeps it awake? `journalctl -b | grep -iE 'PM:|suspend|wakeup'`, `cat /proc/acpi/wakeup`, `/sys/kernel/debug/wakeup_sources`; on AMD the kernel's `amd_s2idle.py` says it. Or sleep first, then hibernate: `suspend-then-hibernate` (needs swap at least as big as the memory in use, and `resume=`).

## Doesn't wake up, doesn't fall asleep

- `journalctl -b -1 -e`: last line before it? Mostly the graphics driver (NVIDIA: `nvidia-suspend.service` and `NVreg_PreserveVideoMemoryAllocations=1`) or a USB device.
- Older or newer kernel, new BIOS.
- Lid: `/etc/systemd/logind.conf`, `HandleLidSwitch=`; the desktop's own setting beats it. Who prevents it: `systemd-inhibit --list`.

## Doesn't charge

Charger with enough watts (USB-C needs PD), another socket, a dirty port, a limit that was set (80 %!), BIOS. Swollen battery (touchpad stands out, case bends): switch it off, don't charge it, have it replaced. That is dangerous.

Measure again at the end: watts before and after.
