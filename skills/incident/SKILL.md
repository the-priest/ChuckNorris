---
name: incident
description: "Handle an outage calmly: limit the damage, find what changed, roll back, keep people informed, learn from it. Use when a live system is down, wrong or losing data right now."
license: MIT
metadata:
  title: Production is down
  group: code
  credit: Chuck
  hint: something live is broken now
  when: production/prod/live site/shop/our site/our website/the site/live system/whole system + is down/down/offline/unreachable/outage/customers are complaining/emergency/on fire/broken for everyone, outage, everything is down, customers/users + complaining/cant log in/cant pay/cant order
---

# It's down

**First stop the bleeding, then understand.** Short sentences, one thing at a time, tell the user before each step that changes something.

## The first five minutes

1. **How bad?** All or some? Which part? Since when? Is data being lost or written wrongly? (Then stop writing: maintenance mode, read-only. Wrong data is worse than no service.)
2. See it yourself: `curl -sS -o /dev/null -w '%{http_code} %{time_total}s\n' https://…`, from outside and on the server.
3. **What changed?** Release, settings, certificate, DNS, a job in the night, a payment to the provider, traffic. Nine times out of ten it's that. `git log -5`, deploy history, `journalctl -S -2h -p err`, `last`.
4. The status pages of those you depend on (host, cloud, DNS, payment).
5. Note the time of everything from now on, in a file.

## Bring it back

The quickest step that is safe, in this order:

- **Back to the last version** that worked. No fix forward in a hurry, except when the way back is closed (a database change).
- Switch the faulty part off (flag, route), the rest lives.
- Restart, after saving evidence: logs, stacks, `ps`, memory. If it helps for ten minutes only, it's a leak or a flood.
- Make room: disk full (logs, not databases!), connections, memory, one more instance.
- Slow down whoever floods it: limit, block, cache.
- Certificate, DNS, bill: renew.

Service by service: ```skill server-trouble```. One change, look, next. Two people changing things at once make it worse: who leads? Before anything that deletes, restores or fails over: ask, and have a copy.

## Tell people

Within 15 minutes, even without knowing the cause. Then every 30, also with "nothing new":

> *Since 14:05 many of you can't sign in. We're on it. Your data is safe. Next word at 15:00.*

What they notice, since when, what they can do meanwhile, when they'll hear again. No guesses about causes, nobody blamed, no "a small number of users" if it isn't so. Write the texts for the user; they send them.

## It's back: is it?

Not when the graph looks better, but when a real person can do the real thing: sign in, order, pay. Watch it 30 minutes. What piled up (queues, mails, payments)? What was lost or done twice, and who has to be told? Personal data out: there may be 72 hours to report it (GDPR).

## The day after

Without looking for a guilty one: what happened when (from your notes), what it cost, **the cause and what let it get that far**, what went well, how it was noticed. Three measures at most, each with a name and a date: one so that it can't happen again, one so that it's noticed sooner, one so that it's over faster. "Be more careful" isn't one. ```skill status-update``` helps with writing it.

A backup that was never read back, an alarm that didn't come, a door only one person has the key to: say so now, while it still hurts.
