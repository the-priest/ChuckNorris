---
name: put-online
description: "Get a site or app onto the internet: where to host, domain and DNS, HTTPS, deploy, and check that it really works from outside. Use for hosting, domains, certificates and going public."
license: MIT
metadata:
  title: Putting a website online
  group: code
  credit: Chuck
  hint: hosting, domain, HTTPS
  files: caddyfile, netlify.toml, vercel.json, fly.toml
  when: put/get/bring/make + website online/site online/online/on the internet/public/=live + website/site/page/app/this/project/it, host/hosting + website/site/app/this/free/where/for free/my, domain + connect/point/server/buy/dns/website/transfer/register, https/ssl/certificate/lets encrypt/certbot + get/for my/site/set up/expired/@broken/domain, vercel/netlify/cloudflare pages/github pages/hetzner/render, deploy/publish/host/upload + vps/server/app/site/website/page/hetzner/digitalocean/netlify/vercel/cloudflare/railway/fly
---

# Putting it online

## Where?

- **Only files** (HTML, or a build that ends in a folder): GitHub Pages, Cloudflare Pages, Netlify. Free, quick, HTTPS by itself, every push goes live. Enough for most sites, blogs and portfolios.
- **Next.js, SvelteKit and the like**: Vercel, Netlify, Cloudflare. Look at what costs once it grows, and set a limit.
- **An app with a database**: Render, Railway, Fly.io; or a small server of one's own (Hetzner and others, 4 to 6 euros a month), cheaper and more work: updates, backups, watching.
- PHP, WordPress: any web space, from 3 euros.
- Only to show somebody for an hour: `cloudflared tunnel --url http://localhost:3000`. Anyone with the link gets in; switch it off afterwards.

Prices and free tiers change: ```search``` before you promise. Ask: who will look after it in a year?

They create accounts, pay and sign in themselves; you guide, or go on in ```browse … show```. Keys by ```secret```.

## Domain

Buy at a plain registrar (Porkbun, INWX, Cloudflare, the local one), whois privacy on, renewal automatic. Then DNS, at the place the *name servers* point to (`dig NS example.com`):

- `A` (IPv4) and `AAAA` (IPv6) for the bare name, `CNAME` for `www`. A wrong old `AAAA` is why it works for some and not for others.
- **Don't touch `MX` and `TXT`**, or the mail stops.
- It takes as long as the old TTL. `dig @1.1.1.1 example.com +short` shows the truth, the browser remembers the old.
- One address is the real one, the other forwards with 301.

## A server of one's own

1. SSH with a key, no password: ```skill remote-access```. Firewall: 22, 80, 443. Updates by themselves.
2. The app as a systemd service or by compose, listening on 127.0.0.1, not as root.
3. **Caddy** in front: `example.com { reverse_proxy 127.0.0.1:3000 }`: certificate and renewal by themselves. With nginx: `certbot --nginx`, then `certbot renew --dry-run`.
4. Database not reachable from outside. A backup every night to another place, read back once.
5. New versions: build beside it, switch over, keep the last one to go back.

Certificate doesn't come: DNS doesn't point here yet, port 80 closed, a proxy in between (Cloudflare: "Full (strict)"), too many tries (wait an hour, use staging).

## Check from outside

```bash
curl -sSIL https://example.com | grep -iE '^HTTP|location|server'; curl -sI http://www.example.com | head -3; echo | openssl s_client -connect example.com:443 -servername example.com 2>/dev/null | openssl x509 -noout -dates
```

Then in ```browse``` and on a phone without Wi-Fi: every link, form, picture; 404 page; the form's mail arrives; reload on a subpage works. No `.env`, `.git` or debug page reachable (`curl -I https://example.com/.env`).

Before many come: ```skill shipping```. In Germany and Austria: imprint and privacy page. Leave a note: where is what, what does it cost, when does it renew, how is it updated.
