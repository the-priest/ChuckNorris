---
name: vpn
description: "Reach home or work from outside and be safe in foreign networks: WireGuard, Tailscale, OpenVPN files, leaks, and what a paid VPN does and doesn't do. Use to set up or repair a VPN."
license: MIT
metadata:
  title: VPN
  group: computer
  credit: Chuck
  when: "vpn/wireguard/tailscale/openvpn/headscale/zerotier/wg-quick/mullvad/nordvpn/protonvpn/ovpn, a vpn/vpn worth"
---

# VPN

Three different wishes with one name. Which?

1. **Home from outside** (files, server, cameras): own tunnel.
2. **Work**: their file or program, their rules. Don't change the routes behind their back.
3. **Hide where I am, foreign Wi-Fi, other country**: a paid service.

## 1. Home

**Tailscale** first (or ZeroTier, Headscale by yourself): install on both, sign in, done, also behind a router that lets nothing in. One device at home as *subnet router* reaches the rest.

**WireGuard** by hand, when nothing foreign is to be between: needs an address that can be reached from outside (IPv6, or no "DS-Lite/CGNAT": does the address in the router equal the one a "what is my IP" page shows?), one UDP port let through. Many routers have it ready.

```
# /etc/wireguard/wg0.conf (at home)                 # on the laptop
[Interface]                                         [Interface]
Address = 10.8.0.1/24                               Address = 10.8.0.2/32
ListenPort = 51820                                  PrivateKey = …
PrivateKey = …                                      DNS = 192.168.1.1
[Peer]                                              [Peer]
PublicKey = <laptop>                                PublicKey = <home>
AllowedIPs = 10.8.0.2/32                            Endpoint = name.example:51820
                                                    AllowedIPs = 10.8.0.0/24, 192.168.1.0/24
                                                    PersistentKeepalive = 25
```

`wg genkey | tee priv | wg pubkey > pub` (`umask 077` before). `sudo systemctl enable --now wg-quick@wg0`. At home also `net.ipv4.ip_forward=1`. A file for the phone: as a QR code with `qrencode -t ansiutf8 < phone.conf`. One key for each device: a lost one is simply taken out.

`AllowedIPs = 0.0.0.0/0, ::/0` sends *everything* through it.

## 3. Paid

It moves the trust from the network to the seller. Against the hotel's Wi-Fi and for another country: yes. Against tracking (cookies, accounts), viruses, or "anonymous": no. Free ones live on your data. Look for: checked by outsiders, pays without a name, open programs. On Linux with NetworkManager import the `.conf` or `.ovpn`: `nmcli connection import type wireguard file wg.conf`.

## Doesn't work

- `sudo wg`: *latest handshake* missing → key, port, address, firewall (UDP!). There, but nothing goes through → `AllowedIPs`, forwarding, same network numbers on both sides (192.168.1.x twice: change one).
- Small pages work, big ones hang: `MTU = 1280`.
- Names don't resolve: DNS, `resolvectl status`; `openresolv` or systemd-resolved.
- Leak: `curl -4 ifconfig.co; curl -6 ifconfig.co` with and without. IPv6 goes past it: put `::/0` in.

A private key never leaves its device; not into a chat, not into git.
