The version that was attacked on purpose. New tests press, type, kill, damage and delete at random, over many starts and in
several windows at once, and everything they broke is fixed. Undo is written anew and gives back every byte. And Chuck has a
new icon.

## Install or update

```bash
curl -fsSL https://raw.githubusercontent.com/the-priest/ChuckNorris/main/install.sh | bash && chucknorris
```

If you have Chuck already, the same line updates it, and so does `chuck update`. Settings, keys, conversations and
memory stay. You need a key for an AI service (DeepSeek V4.1 on SiliconFlow is what Chuck is tuned for, and it is very
cheap), or a model on your own machine.

## What's new since 19.2

- **New icons**: Chuck's own, on a dark squircle with a gold rim, and squircles for the buttons and marks in the window.
- **A crash is gone** that could end the window at any moment. It was in the way GTK keeps icons, and Chuck no longer
  uses that.
- **Undo gives back exactly what was there**: line endings, links, empty folders, repositories inside your project, and small
  files like `.env`. It works after a power cut, with a full disk and while a program is still writing. What it couldn't keep
  a copy of, it names.
- **Nothing you wrote gets lost.** Unsent text is still in its box after a restart or a crash, and what you say in the very
  moment a job is stopped is kept.
- **Two windows with the same conversation** add to it together, and neither writes over the other.
- **Undo brings back every conversation you deleted**, not only the last. One in which a job works isn't deleted at all.
- **The installer** no longer fetches what you have already, and says when a newer version is on its way.
- **Commands** work while a job runs, a mistyped one is pointed out, and `/folder`, `/model` and `/access` take what you want
  right behind them.
- **Reminders** are understood the way you'd say them: "me to call Mum tomorrow at 9".

What came with 19 as a whole is in the [notes of 19.1](https://github.com/the-priest/ChuckNorris/releases/tag/v19.1.0),
and everything in the [changelog](https://github.com/the-priest/ChuckNorris/blob/main/CHANGELOG.md).

## Good to know

- An AI does the thinking, and it can be wrong. Look over anything that matters, and keep backups.
- Chuck starts with full access to your computer and asks before what can't be taken back. One click makes it ask
  before every change.
- What it reads for a job goes to the AI service you chose. There is no account and no telemetry.

The [README](https://github.com/the-priest/ChuckNorris#readme) says what it can't do yet.

## The files below

The installer picks the right one for you. By hand:

| File | For |
|---|---|
| `chuck-19.4.0-linux-x86_64.tar.gz` | a PC with a desktop (needs GTK 4.14+ and libadwaita 1.5+) |
| `chuck-19.4.0-linux-aarch64.tar.gz` | the same, on ARM |
| `chuck-19.4.0-linux-x86_64-terminal.tar.gz` | any Linux PC or server: one file that needs nothing installed |
| `chuck-19.4.0-linux-aarch64-terminal.tar.gz` | the same, on ARM (a 64-bit Raspberry Pi, for example) |

Unpack it and run `./chuck`. `SHA256SUMS` has their checksums.
