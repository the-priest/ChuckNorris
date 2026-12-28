---
name: realtime
description: "Build things that update live: WebSockets, server-sent events, presence, chats and multiplayer, reconnecting without losing or doubling anything. Use when users should see changes at once."
license: MIT
metadata:
  title: Live updates
  group: code
  credit: Chuck
  when: "websocket/websockets/socket.io/server-sent events/server sent events/webrtc/long polling/netcode/rollback netcode/multiplayer server, realtime/real-time/real time/live + updates/chat/app/collaboration/cursors/notifications/sync, multiplayer + add/build/make/game/code/network/lag/sync"
---

# Live

## The smallest that does it

1. **Ask again every few seconds**: enough for a dashboard, never breaks.
2. **Server-sent events**: only from server to browser; ordinary HTTP, connects again by itself, knows `Last-Event-ID`. Right for messages, progress, AI text.
3. **WebSocket**: both ways, often. Chat, games, cursors.
4. **WebRTC**: sound, picture, or straight from one to the other.

## What goes wrong is always the same

- **The line breaks**, unseen: phone asleep, tunnel, load balancer after 60 s. A ping every 25 s, both sides hang up when none comes.
- **Connect again** with growing pauses *and chance* (1, 2, 4 … 30 s, ± half): else a thousand come back in the same second after a restart.
- **What was missed?** Give every message a rising number. When coming back: "I have up to 4711", the server sends the rest or says "load everything".
- **Twice**: the sender gives an id, the receiver ignores what it knows.
- **Order**: by the server's number, never by the clock of a device.
- **Several servers**: a message has to reach the others: Redis pub/sub, Postgres `NOTIFY`, NATS.
- Too slow a receiver: limit the queue, drop old positions or hang up, or the memory fills.

State belongs in the database; the live line only says "something changed". Then a reload always shows the truth.

Rights: check at connecting **and at every message**, whether this one may see this room. `Origin` checked, size and number limited. Token not in the address (it lands in logs).

## Working together on one text

Not by yourself: Yjs or Automerge.

## Games

- The **server decides**; clients send *keys*, not places ("I am here" is how cheats begin).
- 20 to 30 states a second, small. Others are shown 100 ms in the past and evenly moved between two states; one's own figure moves at once and is corrected softly.
- Turn-based: all that is much easier: a list of moves.
- Among friends, few players: one of them is the server; NAT: relay (Steam, `playit`).

## Try it for real

Two windows side by side, plug out for 30 s and in again. Bad line: `sudo tc qdisc add dev lo root netem delay 120ms 30ms loss 2%` (and `del` afterwards!). Kill the server in between. A hundred at once: `k6`, `artillery`. Behind nginx: `proxy_http_version 1.1`, `Upgrade` and `Connection` headers, `proxy_read_timeout`.
