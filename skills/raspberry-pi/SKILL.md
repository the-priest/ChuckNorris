---
name: raspberry-pi
description: "Set up a Raspberry Pi or similar board: system, first start without a screen, power, GPIO, running for years. Use for projects with a Pi, and when it doesn't start or loses its card."
license: MIT
metadata:
  title: Raspberry Pi and small boards
  group: computer
  credit: Chuck
  when: "raspberry pi/raspberrypi/raspberry/raspbian/orange pi/gpio pins/pi zero/pi 5/pi 4"
---

# Raspberry Pi

What is it for? For a server at home an old mini PC is often cheaper and quicker (```skill home-server```); for lamps and sensors alone a microcontroller for 5 € (```skill microcontrollers```). A Pi is good where both meet: Linux **and** pins, small, 5 watts.

## Set up

1. *Raspberry Pi Imager* (or `dd`; check the drive twice with `lsblk`): system **Lite** without a screen, 64 bit. In its settings beforehand: name, user, WLAN, country, SSH with a key.
2. Start, wait two minutes, `ssh user@name.local`. Not found: look at the router, `nmap -sn 192.168.1.0/24`.
3. `sudo apt update && sudo apt full-upgrade`, `sudo raspi-config` (time zone, I²C, SPI, camera).
4. Its own power supply: a weak one is **the** cause of strange faults. `vcgencmd get_throttled` must say `0x0`; `vcgencmd measure_temp` below 80.

## So that it runs for years

- Cards die from writing: SSD on USB or NVMe, else log into memory (`log2ram`), a good card (A2, "endurance"), never pull the plug (`sudo poweroff`).
- Program as a service that starts again: ```skill services```.
- A copy of the finished card: `sudo dd if=/dev/sdX bs=4M status=progress | gzip > pi.img.gz`, settings in git.
- Security updates by themselves (`unattended-upgrades`), no password sign-in, nothing open to the internet.

## Pins

- **3.3 volts**, never 5 on an input. At most 16 mA each: an LED with 330 Ω, everything larger (motor, relay, strip) through a transistor or driver, own supply, ground connected.
- Numbers: board (1 to 40) and BCM (GPIO17) differ. `pinout` shows both.
- Python `gpiozero`: `LED(17).blink()`, `Button(2).wait_for_press()`. On a Pi 5 the old `RPi.GPIO` doesn't work: `lgpio`.
- I²C: `i2cdetect -y 1` shows the address of what is connected. Nothing there: wires, voltage, switched on?

Switch it off before you change wires. Mains voltage: not by yourself.

## Doesn't start

Red lamp only: card (write anew, another one), power supply, seated properly? Green blinks in groups: the number says why (look it up). Picture missing: the first HDMI socket, plugged in before the start. Starts sometimes: supply or cable, really.
