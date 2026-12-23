---
name: slow-pc
description: Find out why a computer is slow, hot, loud or freezes, and fix the cause. Use when the machine lags, takes long to start, the fan roars or programs hang.
license: MIT
metadata:
  title: A slow computer
  group: computer
  credit: Chuck
  when: pc is slow, computer is slow, laptop is slow, slow computer, keeps freezing, fan is loud, slow boot, takes forever to start, everything is slow, runs hot, gets hot, computer freezes, laptop freezes, pc freezes, system freezes, computer lags, pc lags, is overheating, computer crashes, pc crashes, computer/pc/laptop/machine/system/linux/desktop/everything + got slow/so slow/is slow/slow/lags/lag/laggy/freezes/freezing/hot and loud/gets hot/really hot/overheats/takes 5 minutes to start/takes ages, fan/fans + loud/always/spinning/noise, minutes to start/minutes to boot, this thing + slow, @pc/everything/it/linux + takes forever/takes ages/forever/crawling/crawls/unusable/sluggish/slower/slowed down/freezes/freezing/hangs/locks up, fan/fans + crazy/when i open/screaming/full speed/like a jet/nonstop/spin up, @pc + super hot/very hot/so hot/too hot/burning hot
---

# A slow computer

## When, and since when?

Always, only at the start, only in one program, only after an hour? What changed before it began? `check` gives the overview; then look **while** it is slow:

```pc
uptime; nproc; free -h; cat /proc/pressure/{cpu,memory,io} 2>/dev/null
ps -eo pid,user,%cpu,%mem,etime,comm --sort=-%cpu | head -12; ps -eo pid,rss,comm --sort=-rss | head -12
vmstat 1 5; sensors 2>/dev/null; journalctl -b -p warning --no-pager | tail -40
```

| You see | It is |
|---|---|
| `some avg10` high for memory, much in swap, `si/so` not 0 | too little memory |
| high for io, `wa` high, programs in state D | the disk: busy, full, or dying |
| one process at 100 % | that program |
| all of it calm, but slow | heat or a brake on the clock speed; graphics; network |

## Then

- **Memory**: which program, does it grow all the time? Tabs and Electron programs; too few GB for what is done with it. zram helps (`zram-generator`, `zramswap`). `journalctl -k | grep -i 'out of memory'` shows who was killed.
- **Disk**: `sudo smartctl -a /dev/…`: reallocated, pending or uncorrectable not 0, or "failed" means **back up now**, before anything else. Full above 90 %: ```skill disk-space```. An indexer (`tracker-miner`, `baloo`, `updatedb`) stops by itself. A spinning disk: an SSD is the biggest step there is.
- **Heat**: over 90 °C under load it slows itself down. `grep MHz /proc/cpuinfo`, `journalctl -k | grep -i thrott`. Dust, dried paste, on a blanket, a program that never rests. Power profile: `powerprofilesctl get`; a laptop on a weak charger is slow, too.
- **Desktop jerks**: does the graphics card do the drawing? `glxinfo -B | grep -i renderer` must not say `llvmpipe`: ```skill graphics```.
- **Start**: `systemd-analyze`, `systemd-analyze blame | head -15`, `systemd-analyze critical-chain`. Waiting for the network (`…-wait-online.service`) is often for nothing. Programs that start along: `~/.config/autostart`.
- **Freezes whole**: after the restart `journalctl -b -1 -e`: last lines before it. Graphics driver, memory (test with memtest86+), heat, power supply.
- **A stranger's program** eats the processor (odd name, runs from `/tmp`, `/dev/shm`): ```skill pc-security```.

## Don't

"Cleaners", twenty kernel settings from the internet, switching off services you don't know, `drop_caches`. One change, look whether it helped, and say how to take it back.

At the end: the cause in one sentence, what you changed, before and after in numbers. If it's the hardware, say honestly what would help and what it costs, and what brings nothing.
