---
name: microcontrollers
description: "Build with microcontrollers and the Raspberry Pi's pins: wiring, sensors, flashing, Wi-Fi, batteries, and finding out why it doesn't work. Use for Arduino, ESP32, Pico, GPIO projects."
license: MIT
metadata:
  title: Arduino, ESP32, Raspberry Pi
  group: code
  credit: Chuck
  hint: electronics projects, sensors, GPIO
  files: platformio.ini, *.ino
  errors: "failed to connect to esp32, avrdude:"
  when: arduino/esp32/esp8266/raspberry pi pico/microcontroller/platformio/esphome/micropython/gpio/breadboard/stm32/attiny/neopixel, raspberry pi/raspi + pins/pin/led/sensor/gpio/blink/motor/relay, sensor + read/temperature/humidity/motion/wire, arduino/esp32/esp8266/raspberry pi pico/pico/stm32/microbit/micropython + build/make/project/thing/sensor/with an/with a/blink/motor/watering/code
---

# Microcontrollers

Ask for the exact board and parts, and a photo of the wiring (```look``` at it). ```search``` the datasheet or the board's pinout: names on boards and numbers in code differ.

## Safety first

- **3.3 V or 5 V?** ESP32, Pico, Raspberry Pi: 3.3 V. 5 V on a pin kills it. A divider or level shifter for signals from 5 V parts.
- A pin gives about 20 mA (Pi: 16): LED with a resistor (220 to 470 Ω), motors, relays and strips through a transistor or driver, with their own supply and **common ground**. Coils need a flyback diode.
- Mains voltage: not on a breadboard, not by a beginner. A finished smart plug or relay box that's certified; the rest belongs to an electrician.
- LiPo batteries: with a protected charger board, never bent, never unattended at first charging.
- Wire only with the power off. Check supply and ground twice.

## Get going

`pipx install platformio`, or `arduino-cli`. The user in the group `dialout` (Arch: `uucp`), then log in again. `pio device list`.

First **blink**, then "hello" over the serial line, then the sensor alone with the library's own example, then together. One step at a time; what worked is committed.

## Upload fails

- Many USB cables only charge. Try another first.
- Port wrong or in use (serial monitor open; `brltty` grabs CH340 chips on Ubuntu: remove it).
- ESP32: hold BOOT while it starts, let go. Pins 0, 2, 5, 12, 15 decide how it boots: nothing may pull them. Pico: hold BOOTSEL while plugging in.
- Wrong board chosen, or the old bootloader (Nano clones).

## Doesn't work

1. **Power**: measure at the part, under load. "Brownout detector": supply or cable too weak; a capacitor of 470 µF. Restarts when Wi-Fi switches on: the same.
2. **Ground** connected everywhere? Breadboards have gaps in the rails and bad contacts.
3. I²C: a scanner sketch shows the address (0x76 or 0x77 …); pull-ups 4.7 kΩ; SDA and SCL not swapped. Nothing found means wiring.
4. A button: `INPUT_PULLUP`, and debounce it. A pin not connected gives noise.
5. Values that are plausible but wrong: warmth of the board itself, a sensor not calibrated, integer division (`5/9 == 0`).
6. ESP32: analogue pins of ADC2 don't work with Wi-Fi. "Guru Meditation": decode the backtrace (`monitor_filters = esp32_exception_decoder`).

## Code that runs for months

No `delay()` in the loop: `millis()` with subtraction. No `String` that grows; fixed buffers. Watchdog on. Wi-Fi and MQTT come back by themselves after a cut. Settings and passwords in a file of their own that isn't in git. Update over the air **before** it's screwed to the ceiling. On battery: deep sleep, wake up every ten minutes; measure the current and work out the days.

For the home: **ESPHome** with Home Assistant instead of own code: ten lines of YAML. On the Raspberry Pi: `gpiozero`; as a systemd service; logs not on the SD card.

Give them: parts list with prices, wiring as a table (part, its pin, the board's pin, colour), the code, how to see that it works.
