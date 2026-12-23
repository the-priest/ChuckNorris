---
name: bluetooth
description: Get a Bluetooth headset, mouse, keyboard, controller or phone to pair and stay connected on Linux. Use when something wireless isn't found, won't pair or keeps dropping.
license: MIT
metadata:
  title: Bluetooth devices
  group: computer
  credit: Chuck
  hint: pairing, dropouts
  when: bluetooth + @broken/pair/pairing/connect/find/found/set up/headset/mouse/keyboard/controller/headphones/speaker, cant pair, wont pair, pair + controller/headset/headphones/mouse/keyboard/earbuds, wireless mouse/wireless keyboard/wireless headset + @broken
---

# Bluetooth

## Look first

```pc
rfkill list bluetooth; systemctl --no-pager status bluetooth | head -5
bluetoothctl show | grep -E 'Controller|Powered|Pairable'; bluetoothctl devices; bluetoothctl devices Connected
lsusb | grep -i -E 'bluetooth|intel|realtek|broadcom|qualcomm'; journalctl -k -b | grep -i bluetooth | tail -15
```

- **No controller at all**: soft-blocked (`rfkill unblock bluetooth`), service off (`systemctl enable --now bluetooth`), firmware missing (the kernel log names the file; `linux-firmware`), switched off in the BIOS, or dead since a suspend (a real power-off helps some Intel and Realtek chips; a restart doesn't).
- After a kernel update? Try the older kernel once. That tells you whose fault it is.

## Pairing

1. The device in **pairing mode**: for most, hold the button until the light blinks fast. Being switched on isn't enough. Multi-device mice and keyboards have a button per computer.
2. It's still tied to a phone or another PC in the room? Switch Bluetooth off there.
3. ```bg start bt terminal``` with `bluetoothctl`, then `power on`, `agent on`, `default-agent`, `scan on`, wait for the name, `pair <MAC>`, `trust <MAC>`, `connect <MAC>`. A keyboard shows a code that is typed **on the keyboard**, then Enter.
4. Known but refuses: `remove <MAC>`, remove the computer on the device's side too, and once more from 1.
5. "br-connection-profile-unavailable" with a headset: the sound part is missing (`libspa-0.2-bluetooth` on Debian and Ubuntu, `pipewire-audio` on Arch). Then ```skill sound```.

`trust` is what makes it come back by itself. If only that fails, `AutoEnable=true` in `/etc/bluetooth/main.conf` under `[Policy]`.

## It drops, stutters, lags

- Something in between: a USB 3 port, disk or hub right beside the dongle disturbs 2.4 GHz badly. Put the dongle on a short extension cable at the front. That alone fixes many.
- Wi-Fi on 2.4 GHz with the same chip: use 5 GHz.
- Power saving of USB: `/sys/bus/usb/devices/*/power/control` on `on` for that device, or the option `btusb enable_autosuspend=0` in `/etc/modprobe.d/`.
- A battery that is nearly empty looks just like a bad connection.

## Controllers

Xbox: new firmware (needs a Windows PC or an Xbox once) and `xpadneo`, or the cable. PlayStation: hold Share and PS until it flashes quickly. Nintendo: `hid-nintendo` is in the kernel. Test with `evtest` or `jstest-gtk`.

Done when it comes back by itself after both sides were switched off and on. Let the user do that once.
