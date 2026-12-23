Chuck is a free AI agent for your Linux computer. Tell it what needs doing: it does the work, checks it, and keeps going
until it's done. Version 19 is a new Chuck from the ground up: an agent for the whole computer, where 18 was a tool for code.

## Install or update

```bash
curl -fsSL https://raw.githubusercontent.com/the-priest/ChuckNorris/main/install.sh | bash && chucknorris
```

If you have Chuck already, the same line updates it, and so does `chuck update`. Settings, keys, conversations and
memory stay. You need a key for an AI service (DeepSeek V4.1 on SiliconFlow is what Chuck is tuned for, and it is very
cheap), or a model on your own machine.

## What's new since 18

- **It works on the whole computer.** It checks the machine and says what's broken and what's fine, repairs it, tidies
  files, uses other programs' windows, and looks after phones over USB and other PCs over SSH.
- **A new window.** One box that asks what needs doing. Every step in plain words, a running command with what it
  prints, and the answer right under your question. Dark or light, in five colours.
- **It keeps going, and proves it's done.** No limit on steps or time. In a project, "done" is decided by code that
  runs the checks itself, and every answer is held against what was really run and read before you see it.
- **Real documents.** Word, Excel, PowerPoint and PDF, with charts and working formulas. It fills in PDF forms, signs
  them, takes pages out and joins files.
- **The web, checked.** It searches several engines, reads the pages, answers with links, and uses a real browser.
- **Talk to it.** Press Talk, say what you want, and hear the answer. The voice and the listening run on your computer,
  in about thirty languages.
- **Your mail and calendar**, read on your computer. It writes drafts and never sends anything itself.
- **Recordings and films** written down, with subtitles.
- **Later.** Reminders, watchers, and jobs on a schedule.
- **Updates with one click**, tested before you get them.

The full list is in the [changelog](https://github.com/the-priest/ChuckNorris/blob/main/CHANGELOG.md).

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
| `chuck-19.1.0-linux-x86_64.tar.gz` | a PC with a desktop (needs GTK 4.14+ and libadwaita 1.5+) |
| `chuck-19.1.0-linux-aarch64.tar.gz` | the same, on ARM |
| `chuck-19.1.0-linux-x86_64-terminal.tar.gz` | any Linux PC or server: one file that needs nothing installed |
| `chuck-19.1.0-linux-aarch64-terminal.tar.gz` | the same, on ARM (a 64-bit Raspberry Pi, for example) |

Unpack it and run `./chuck`. `SHA256SUMS` has their checksums.
