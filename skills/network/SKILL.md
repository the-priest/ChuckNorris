---
name: network
description: Get Wi-Fi, cable, DNS or a VPN working again and find what slows it down. Use when there is no internet, it drops, is slow, or one site or device can't be reached.
license: MIT
metadata:
  title: Network
  group: computer
  credit: Chuck
  when: no internet, internet doesn't work, internet is slow, slow internet, can't connect, connection drops, no network, vpn doesn't work, my wifi, my wi-fi, wifi doesn't, wifi drops, wifi is, wifi keeps, wi-fi is, wi-fi keeps, no wifi, no wi-fi, my router, my dns, dns doesn't work, ethernet doesn't work, vpn won't connect, slow wifi, wifi/internet/network/router/ethernet/lan/hotspot + @broken/no page/loads/slow/signal, download speed/upload speed + @broken/why/low, dns + error/@broken, vpn + @broken, 5ghz + network/wifi, connected + no internet/no page loads, website/websites/page/pages/youtube + dont load/doesnt load/wont load/not loading/loads forever/unreachable + some/internet/wifi/browser/others/any/no
---

# Network

Go up from the bottom and stop at the first thing that is broken. (No internet for you either? Then work with what is here, and ask them to use their phone as a hotspot for a download.)

```pc
ip -br link; ip -br addr; ip route; nmcli -t device status 2>/dev/null; rfkill list
cat /etc/resolv.conf; resolvectl status 2>/dev/null | head -20
GW=$(ip route | awk '/default/{print $3; exit}'); ping -c3 -W2 "$GW"; ping -c3 -W2 1.1.1.1; getent hosts kernel.org; curl -sSI -m 8 https://kernel.org | head -1
```

| First thing that fails | Then |
|---|---|
| no Wi-Fi device at all | driver or firmware: `lspci -nnk`, `lsusb`, `journalctl -k | grep -iE 'firmware|wlan|iwl|brcm|rtw|ath'`. Look up the id with ```search``` |
| blocked | `rfkill unblock wifi`; a switch or an Fn key |
| device there, no address | wrong password, or no DHCP: `nmcli con up …`, `journalctl -u NetworkManager -b | tail -40`. Two programs quarrel over it (NetworkManager, dhcpcd, connman, iwd)? One stays |
| the router doesn't answer | too far, router hangs: is it the same for other devices? |
| 1.1.1.1 doesn't answer | router or provider. Restart the router; it is not this computer |
| only names fail | DNS: `resolvectl query kernel.org`, try with `@1.1.1.1`. A leftover of a VPN in `/etc/resolv.conf`? |
| only HTTPS fails | clock wrong (`timedatectl`), a proxy (`env | grep -i proxy`), a login page of a hotel (open `http://neverssl.com`) |
| only one site | their fault, a filter, `/etc/hosts`; IPv6: `curl -4` against `curl -6` |

## It drops, or is slow

- How strong: `nmcli dev wifi list` or `iw dev … link` (better than −67 dBm is good, worse than −75 bad). 5 GHz near, 2.4 GHz far. Is a cable just as slow? Then it's not the Wi-Fi.
- `ping` to the router and to 1.1.1.1 at the same time, for a minute: where do the gaps begin?
- Power saving is a common culprit: `iw dev … get power_save`; off for good through a file in `/etc/NetworkManager/conf.d/` with `wifi.powersave = 2`.
- Measure with a big download from a near server, several times. Others in the house who upload something make everything slow.
- Only big pages hang: MTU (common with VPNs): `ping -M do -s 1472 1.1.1.1`.

## Something here can't be reached

`ss -tlnp` (does it listen, and only on 127.0.0.1?), the firewall (`sudo ufw status`, `firewall-cmd --list-all`, `nft list ruleset`), then from another device. Guest networks keep devices apart.

Remember what a setting was before you change it; if you're connected over SSH, don't cut the branch you sit on: undo by timer. At the end restart the connection once (and best the computer) to see that it lasts. Say what it was: computer, router or provider.
