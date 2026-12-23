---
name: home-server
description: "Run your own services at home or on a rented server: photos, films, files, ad blocking, smart home, a website - safely. Use for self-hosting, Docker Compose, NAS or a Raspberry Pi."
license: MIT
metadata:
  title: A home server
  group: computer
  credit: Chuck
  when: home server, homeserver, self-host, selfhosted, self-hosted, jellyfin, nextcloud, immich, pi-hole, pihole, adguard, home assistant, reverse proxy, my nas, a nas, my vps, a vps, my raspberry pi, a raspberry pi, plex server, my plex, own cloud, media server, instead of google drive/instead of google photos/instead of dropbox, block ads + house/home/network/pi, raspberry pi + server/block ads/cloud/what can i do/set up, old pc/old laptop/old computer + server, set up + jellyfin/nextcloud/immich/plex/pihole/home assistant/adguard, for the whole house, my own/own/self hosted/selfhosted + netflix/cloud/dropbox/google photos/spotify/server at home/mail server/vpn/wiki/git server/media server + at home/want/instead/host/run/set up
---

# A server of one's own

Ask: what for, for whom, on which machine, from outside, too? Then the smallest thing that does it. An old laptop is enough for most.

**Known good ones**: photos Immich; films Jellyfin; files Nextcloud, or only Syncthing or Samba; ads Pi-hole or AdGuard Home; house Home Assistant; passwords Vaultwarden; documents Paperless-ngx; watch over it Uptime Kuma. Read its own install page today (```fetch```): the compose file there is the right one, not the one you remember.

## Set it up

1. **System**: Debian or what is there, updates by themselves, a fixed address (best in the router), SSH with keys.
2. **Docker or Podman** with one folder per service: `~/services/<name>/compose.yaml` and `.env`. Everything that matters is in this folder (`./data:/…`), so that it can be saved and moved.
```yaml
services:
  app:
    image: example/app:2.4        # a fixed version, not latest
    restart: unless-stopped
    env_file: .env                # chmod 600, long passwords made with openssl rand -base64 32
    volumes: ["./data:/data"]
    ports: ["127.0.0.1:8080:80"]  # without 127.0.0.1 Docker opens it to all, past ufw
```
3. Check: `docker compose config -q`, `up -d`, `ps` (healthy?), `logs --tail 50`, `curl -I localhost:8080`, then restart the machine: does it come back?

## From outside

- Only for you and the family: **Tailscale or WireGuard**. No open port, the simplest and safest.
- For everybody: a domain, Caddy (gets certificates by itself), only 80 and 443 open. A provider with CGNAT gives you no port: Cloudflare Tunnel or a small rented server.
- Never directly on the internet: databases, SMB, Docker's socket, admin pages, the router. Change default passwords **before** it can be reached.

## So that it keeps running

- **Backup** of the folders *and* dumps of the databases (`pg_dump`, not the files of one that is running), onto another device, tried once: ```skill backups```.
- **Updates**: read what changed, backup, `docker compose pull && docker compose up -d`, look at the log. Databases across major versions only by dump.
- **Notice**: disk full, service down, certificate runs out: Uptime Kuma, or ```daemon every 2h: is Jellyfin answering?```.
- Power: an old PC with 60 W costs real money in a year; work it out for them.

## Mail

Don't run your own mail server at home. Really.

At the end write a `README.md` in `~/services`: what runs where, addresses, how to update, how to restore. No passwords in it.
