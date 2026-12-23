The icons are back, and every start is a fresh conversation. If you have 19.1 on a newer Linux (Fedora, Arch, Ubuntu
25.04 and later), this is the version you want: there the Talk button had no icon and others were blots.

## Install or update

```bash
curl -fsSL https://raw.githubusercontent.com/the-priest/ChuckNorris/main/install.sh | bash && chucknorris
```

If you have Chuck already, the same line updates it, and so does `chuck update`. Settings, keys, conversations and
memory stay. You need a key for an AI service (DeepSeek V4.1 on SiliconFlow is what Chuck is tuned for, and it is very
cheap), or a model on your own machine.

## What's new since 19.1

- **Every icon is there again** on computers with a newer GTK (4.18 and later), and arrows and window buttons look the
  same on every desktop.
- **Chuck opens with a new conversation.** The earlier ones are in the list on the left, one in which nothing was asked
  isn't kept, and after an update you are back where you were.
- **Two windows no longer write over each other's conversations.** Each conversation has a file of its own from the
  start.
- **A job that paused says so** in the list, and `/continue` in a new conversation opens it and goes on there.
- **Commands meant for you** (how to take something back later, say) are shown, and not run by Chuck itself.
- **Merge conflicts, long numbers and careful edits**: a file with conflict markers is edited where you mean, numbers are
  read as they are written, and what a killed Chuck left running is ended by the next one.
- Deleting a conversation deletes the copy its paused job kept, too.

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
| `chuck-19.2.0-linux-x86_64.tar.gz` | a PC with a desktop (needs GTK 4.14+ and libadwaita 1.5+) |
| `chuck-19.2.0-linux-aarch64.tar.gz` | the same, on ARM |
| `chuck-19.2.0-linux-x86_64-terminal.tar.gz` | any Linux PC or server: one file that needs nothing installed |
| `chuck-19.2.0-linux-aarch64-terminal.tar.gz` | the same, on ARM (a 64-bit Raspberry Pi, for example) |

Unpack it and run `./chuck`. `SHA256SUMS` has their checksums.
