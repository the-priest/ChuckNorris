---
name: smart-home
description: "Connect lamps, plugs, sensors and heating so that they work together without the cloud: Home Assistant, Zigbee, Matter, automations that don't annoy. Use for smart home plans and trouble."
license: MIT
metadata:
  title: Smart home
  group: computer
  credit: Chuck
  when: "home assistant/homeassistant/zigbee/zigbee2mqtt/z-wave/matter device/esphome/tasmota/shelly/philips hue/smart plug/smart plugs/smart bulb/smart bulbs/smart lights/smart thermostat, smart home/home automation, automate + lights/heating/blinds/lamps"
---

# A home that thinks along

First the wish ("light in the hall when I come home with full hands"), then the thing for it. Not the other way round.

## Before buying

1. **Does it work without the maker's cloud?** Else it dies with the company. Zigbee, Z-Wave, Matter/Thread, Shelly, ESPHome: yes. Many cheap WLAN things: only with their app.
2. A light must always work at its **switch**, too, also for guests and when the server is off. So: smart switch behind the old one rather than smart lamp behind a normal switch.
3. Who else lives there? What they don't like, it's not worth.
4. Anything on the mains in the wall: electrician.

## The middle: Home Assistant

On a mini PC or Raspberry Pi with an SSD (cards die), as its own system (HAOS) or in a container. Zigbee: a USB stick on a **1 m extension**, away from USB 3 and the WLAN box. Zigbee channel that isn't under the WLAN's.

Fixed address, backup every night to somewhere else, update once a month after reading "breaking changes". From outside: VPN (```skill vpn```) or the paid cloud, not an open port.

## Automations

- *Trigger, condition, action*, each with a name that says what it does.
- Movement light: off only after there was no movement for a while; at night 10 %; not when it's bright.
- Something is wrong → a message, once, not each minute. Water, smoke, door open for long, freezer warm: worth the most.
- What if the sensor is dead (`unavailable`)? What after a restart?
- Heating: window open → down; never let a home-made rule be the only thing against frost.
- A switch "leave me alone" that stops all of it.

One by one, a week each. What annoys twice goes.

## Trouble

- *Falls off the network*: Zigbee is a net; things on the mains pass it on, those with batteries don't. One plug in between helps more than a stronger stick. Battery empty? Battery type?
- *Slow or doubled*: two automations against each other: look at the trace.
- *Not found*: WLAN things mostly want 2.4 GHz, and the phone in the same network. Reset it (often 5 × on and off).
- Log: Settings › System › Logs, first red line.

Safety: an own guest network for the cheap stuff, passwords changed, cameras not into the bedroom and not to the cloud, locks with a key that still turns.
