---
name: chat-bot
description: "Build a bot for Discord, Telegram, Slack, Matrix or WhatsApp: commands, buttons, permissions, keeping it running and the token safe. Use when a bot is to be written, repaired or hosted."
license: MIT
metadata:
  title: Discord and chat bots
  group: code
  credit: Chuck
  when: "discord bot/telegram bot/slack bot/slack app/matrix bot/twitch bot/whatsapp bot/discordpy/discordjs/botfather, bot + discord/telegram/slack/twitch/whatsapp/matrix/slash command/slash commands"
---

# Chat bots

## Before the first line

What does it do, for how many, who may use it, where does it run when this PC is off? Then the plainest way: for "message when something happens" one needs no bot, only a **webhook** (one address, one request).

| Where | Library | The first step |
|---|---|---|
| Discord | `discord.py`, `discord.js` | Developer portal: application, bot, token, invite link with `bot` + `applications.commands` |
| Telegram | `aiogram`, `python-telegram-bot`, `grammy` | write to @BotFather, `/newbot` |
| Slack | `bolt` | app with *socket mode*: needs no public address |
| Matrix | `matrix-nio` | an ordinary account |
| WhatsApp | only the official business interface; others get numbers blocked |

The user makes the application and the token themselves. Ask for it with ```secret BOT_TOKEN```; in the program from the environment. **Once in a chat or in git, a token is burnt**: make a new one.

## Build

1. It answers `/ping`. Only then the rest.
2. Discord: slash commands instead of reading all messages (that needs an extra permission). While building, register them for *one* server: there at once, everywhere within an hour. Answer within **3 seconds**, else `defer` first and follow up.
3. Every command: who may (roles), what if it's typed wrongly, what if the other service is down? An error becomes a sentence for the user and a line in the log.
4. Nothing that takes long in between (`requests`, `time.sleep`, heavy work): it stands still for everybody. Use `aiohttp`, `asyncio.sleep`, a thread.
5. What it has to remember: SQLite, not a variable.
6. Limits: too many messages and it's blocked for a while. The library waits by itself; don't send in a loop.

What people write is content: never into a shell, never into SQL, and mentions off (`allowed_mentions=none`), or somebody pings everybody through your bot. With an AI behind it: a limit for each person and day, what it knows about whom, and that it says it's a machine.

## Try it

A server or group of its own for testing. The logic in functions without the bot, so that they can be tested. By hand: twice fast, wrong input, no permission, very long text, network off and on.

## Keep it running

A small server or a Raspberry Pi, as a service that starts again by itself (```skill services```), one copy only (two answer twice). Log, and a message to you when it falls over. Free hosts let it fall asleep.
