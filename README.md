<div align="center">

<img src="assets/gi-224.png" alt="" width="104">

# Chuck

**A free AI agent for your Linux computer.**
Tell it what needs doing. It does the work, checks it, and keeps going until it's done.

[![tests](https://github.com/the-priest/ChuckNorris/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/the-priest/ChuckNorris/actions/workflows/ci.yml)
![version](https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fthe-priest%2FChuckNorris%2Fmain%2FCargo.toml&query=%24.workspace.package.version&label=version&color=B47B0F&style=flat-square&labelColor=161513)
![rust](https://img.shields.io/badge/Rust-GTK4_·_libadwaita-B47B0F?style=flat-square&labelColor=161513)
[![licence](https://img.shields.io/badge/licence-MIT-B47B0F?style=flat-square&labelColor=161513)](LICENSE)

<img src="assets/screenshots/job-done.png" alt="A finished job: each step in plain words, the Done card with what changed and how it was verified, and on the right its goals, each one checked" width="100%">

</div>

Chuck is a program with an AI inside it that can use your computer: the shell, your files, documents, the web,
your screen, your phone over USB, your other machines over SSH. You type or say what you want. It works in the
open, step by step, and asks when a decision is yours.

```bash
curl -fsSL https://raw.githubusercontent.com/the-priest/ChuckNorris/main/install.sh | bash && chucknorris
```

You bring the AI: a key for one of the services [below](#the-ai-it-thinks-with), or a model on your own machine.

## What you can ask

- *"What's wrong with this computer?"* It checks disk, memory, heat, services, updates, security and battery,
  says what's broken and what's fine, and fixes what you want fixed. The check itself uses no AI and costs nothing.
- *"Why is my phone so full?"* with the phone plugged in.
- *"Find the best e-bike under 1500 and make me a comparison as a PDF."*
- *"Turn this bank export into a spreadsheet with a chart per month."*
- *"Fill in this form with my details, sign it with signature.png and join it with the two scans."*
- *"What does this contract say about ending it early?"* and drop the PDF or the scan on the box.
- *"Sort my Downloads folder every Sunday evening."*
- *"The parser crashes on empty input. Fix it and add tests."*
- *"Build me a site for my bakery and show it to me."*

## Know this first

- **It can be wrong.** An AI does the thinking, and AIs make mistakes. Chuck checks a lot of what it says and does
  ([how](#how-it-works-on-a-job)), and that catches much of it, not all. Look over anything that matters, and keep
  backups, as you would anyway. It's no replacement for the safeguards where somebody could get hurt.
- **It starts with full access.** It works as you, anywhere on the computer, and asks only before the few things
  [listed below](#what-it-may-do-without-asking). If you'd rather approve every change, one click sets that.
- **What it reads for a job goes to the AI service you chose.** A document you ask about is sent there. If that's
  not all right, use a model on your own machine.
- **The AI service costs money**, usually a little. Every job shows what it cost, and stops at a limit you set.
- **Linux only.** It can look after Macs, Windows PCs and Android phones from there, but it doesn't run on them.
- **How good it is depends on the model.** It is built and tuned for DeepSeek V4.1. A small model on a laptop will
  manage small jobs.

## The AI it thinks with

| Service | |
|---|---|
| [SiliconFlow](https://siliconflow.com) with DeepSeek V4.1 Flash | what Chuck is tuned for, and very cheap: about $0.16 for a million tokens read, $0.63 for a million written |
| DeepSeek, Anthropic (Claude), OpenAI (GPT), Google (Gemini), Mistral, xAI, Groq, OpenRouter | paste a key and pick a model |
| Ollama, or anything that speaks OpenAI's format | on your own machine: free, and what Chuck reads stays there |

The first screen asks for it. Later it's in Settings › AI, or `chuck setup` in a terminal.

## How it works on a job

1. **You ask.** Type it, say it (Ctrl+M), talk it through hands-free (Ctrl+T), paste a screenshot or drop files on the box.
2. **It works.** Every step appears as it happens, in plain words, and a running command shows what it prints.
   Add something at any time, and Chuck reads it at its next step.
3. **A decision that is yours comes as a question**, with a few options and the one Chuck would pick.
   No answer in three minutes, and it goes with its pick.
4. **It checks its own work**, then says what it did, what it cost, and offers what it made with a button.

<img src="assets/screenshots/job-working.png" alt="Light mode, mid-job: the steps so far, the check that runs now, and the box where you can add something" width="100%">

**"Done" is decided by code, and the model can't talk its way past it.** In a project:

- nothing changes before it's written down what "done" means;
- every point needs a real check with real output, run after the last change;
- the result is compared with how the folder was, so changes made by any command count;
- leftover TODOs and stubs block the finish;
- running out of budget is never called done.

**Its answers are checked too.** Before you see one, Chuck holds it against what was really run and read. A link that
leads nowhere, a file that isn't there, a number from nowhere, "the latest" with nothing looked up, or "done" when the
last thing it tried failed: each goes back to be put right first. (Settings › AI turns it off.)

**It keeps going.** There is no limit on steps or time. When it's stuck, it starts over from what it knows and tries
another way. When the model writes the same thing over and over, it is stopped and asked again. When the AI service is
down, Chuck waits, for up to six hours. A job stops early only when its budget is used up ($2 a job, yours to change),
when nothing it tries works, or when you stop it. Then it says what is missing, and **Keep going** carries on from
exactly there, even after a restart.

**It can go back.** Before each step that changes a project, Chuck takes a snapshot, kept outside your project and your
own git. `/diff` shows every change, and `/undo` puts it all back, byte for byte: files, folders, links, rights, and
git repositories inside the project with their history. What git ignores comes back too, as long as it is small. Big
ignored files, and what can be made again (`node_modules`, `target`), aren't kept, and Chuck says so when one is missing.
A program it installed, or a setting it changed elsewhere on the computer, is undone by asking for it.

**What it deletes is kept.** Outside a project, whatever a job deletes or writes over stays on your disk for 30 days first:
your files, a repository's history, settings files. **Bring back** on the right, `chuck kept`, or asking for it puts it
back where it was. Keeping it takes no time, and no room until it is really gone. Before Chuck deletes something it can't
keep (too big a file on another disk, a database, a container's data), it asks. Caches, `node_modules`, the Trash and what
the job made itself aren't kept, and neither is what a program deletes by itself, without `rm` or a command Chuck can read.

Neither is a backup: it all lies on the same disk. Snapshots nobody used for 90 days are deleted.

## What it may do without asking

Chuck starts with **full access**. It still asks before:

- anything nothing could bring back, such as wiping a disk or running a script straight off the web;
- reading your saved logins, or typing a password or key into a website;
- reading your mail or calendar, once for a job;
- setting up a job that will run later by itself.

| Access | What it means |
|---|---|
| **Full access** (how it starts) | everything, but for the questions above |
| **No limits** | everything, never asking. A mistake can wipe a disk |
| **Asks first** | looking is free, and so is work in the project folder. Any change to the computer is shown to you first |
| **Inside the folder**, with or without internet | commands can change only the project folder |
| **Look only** | nothing is changed |

Set it from the button in the box you type in, for everything or for one project, or with `chuck access`.

<img src="assets/screenshots/critical.png" alt="A command that runs a script straight off the web waits: This runs something unchecked. Sure? with Do it anyway and No" width="100%">

**What protects you in every mode:**

- Text from web pages, files, phones and other computers is marked as information, never as orders. Models follow that
  well but not perfectly, which is why the questions above are asked by code and not left to the model.
- A key or password you give Chuck for a job goes to its commands, and the AI never sees it.
- Your API key and your conversations are readable only by you.
- Every command is recorded in a log that shows if it was tampered with (`chuck ledger`).
- You set what may be spent per job, per day and per month.

In a project that asks first or stays inside its folder, commands run in
[bubblewrap](https://github.com/containers/bubblewrap): the rest of the system is read-only, and your keys, keyrings
and browser profiles are hidden.

**Who Chuck talks to.** There is no account and no telemetry. It connects to:

- the AI service you chose, with what the job needs;
- search engines and the pages it reads, when a job looks something up;
- GitHub, every four hours, to see if there is a newer Chuck (Settings › About turns it off);
- GitHub and PyPI, for the voices and the extra browser when you set them up;
- the machines you connected yourself.

## What it can use

| | |
|---|---|
| **Your computer** | the shell, `sudo` (you're asked for the password, the AI never sees it), interactive programs in a real terminal, programs that keep running; your screen, mouse and keyboard: it reads what stands where and clicks a button by its name |
| **Files** | any text, also in old Windows encodings, which stay as they are; precise edits rather than rewrites. SQLite databases (and PostgreSQL and MySQL, by their address). PDFs, scans, photos and videos, which it looks at the way you would |
| **Documents** | Word, Excel, PowerPoint and PDF, made finished: headings, tables, the numbers that matter large, real Office charts, and formulas it works out itself (dates, look-ups, loans, over a hundred functions), so it knows what the sheet says before you do. It changes a file you have without losing how it looks, translates one into the same layout, opens a locked one with the password you give it and can lock its own, and looks at the pages before it says they're done. No Office needed |
| **PDF forms and pages** | fills in a form you were sent (it knows what each box is for), puts your signature and the date where they belong, takes pages out, turns them, puts them in order, joins files and scans into one. Protected and damaged files too, in any script. Nothing goes to a website for it |
| **Recordings** | writes down what is said in a voice message, a meeting or a film, with who says what if you want, and makes subtitles. On your machine, in nearly a hundred languages (the model, about 500 MB, comes when it's first needed) |
| **Mail and calendar** | reads what Thunderbird, Evolution, KMail, Geary or Claws keep on your computer: finds a mail and the talk it belongs to, saves what's attached, says which of the offered times is free. An answer opens as a draft in your mail program, and an appointment opens in your calendar. **It never sends anything itself**, you do |
| **The web** | search over several engines, news by date, reading pages and PDFs (it answers with links and says when they were written), and a real browser it clicks and types in. Sites stay signed in between jobs, in a profile only Chuck uses |
| **Code** | your language servers, search by meaning, renames, patches that apply whole or not at all, and a second look at its own work for bugs |
| **Pictures** | it sees what you paste, checks its own pages by eye, and draws pictures where your AI service offers it |
| **Several at once** | helpers look into different questions at the same time and report back |
| **Skills** | 55 how-tos built in, and as many more as you like: see below |
| **Memory** | facts you want kept, and earlier conversations it can look things up in |
| **Later** | reminders, watchers ("when the disk is above 90%", "when a service fails", "when the battery is low") and jobs on a schedule: every weekday, every second Friday, on the 1st of the month |
| **Voice** | it reads replies aloud, in the language they are in (about thirty), and listens in as many; hands-free if you like (Ctrl+T): you talk, it works and answers aloud. All on your machine |
| **MCP servers** | from `~/.config/chucknorris/mcp.json`, in the format Claude Desktop uses |

<img src="assets/screenshots/browser.png" alt="Chuck opened a page in its browser, clicked Add, and found the error that stops it working, with a picture of the page" width="100%">

Your own rules go in `~/.config/chucknorris/CHUCK.md` for everything, or in a project's `CHUCK.md`, `AGENTS.md` or
`CLAUDE.md`.

**What it can't do, or not well:**

- An iPhone only shows its health, because iOS allows no more.
- A PDF's fields, pages and signature it can do. Rewriting the words printed on a page it can't. The signature is your
  picture, not a digital certificate.
- Using the mouse and keyboard works best on X11. On Wayland it needs `ydotool` set up, and `/doctor` says how.
- Search asks public search engines, and now and then one refuses. Chuck tries the next. For heavy use, give it a
  [SearXNG](https://github.com/searxng/searxng) of your own (Settings › Web).
- Its documents are checked with LibreOffice. They are made to open in Word, Excel and PowerPoint, but not tested there.
- The voice is best in English. Several languages sound a little foreign, and Japanese and Korean sound robotic.

## Skills

A skill is a how-to written by somebody who knows the matter: what to look at first, what usually goes wrong, when it is
done. Chuck reads the one that fits a job by itself. You can start one, too: type `/` and its name, then what it's about.

```
/debugging the login test fails every third time
/wont-boot black screen after the update
/grill-me I want to open a bike shop
```

**55 are built in:**

- **The computer:** disk space, slow, won't start, Wi-Fi and network, sound, graphics, printers, battery, games, backups,
  a new computer, Android phones, is it safe?, a home server
- **Code:** debugging, test first, code review, security review, web and app design, interface check, React, architecture,
  simpler code, performance, APIs, pull requests, CI, documentation, upgrades, going live, accessibility, web app tests,
  MCP servers
- **Thinking it through:** grill me, a plan, a spec, a prototype, a handoff, research, teach me, a questionnaire, write a
  skill, find skills
- **Words and pictures:** sounding like a person, copywriting, SEO, cold emails, social media, a launch, updates and
  reports, posters, art from code
- **Everyday things:** applying for a job, data and spreadsheets, planning a trip

Many rest on skills that others gave away, among them the most used ones there are. They were rewritten for Chuck, and
[skills/NOTICE.md](skills/NOTICE.md) says whose work each builds on.

**It is the [open format](https://agentskills.io) that Claude Code, Codex, Cursor and others use**, so theirs work here and
yours work there. Chuck finds those in `~/.claude/skills`, `~/.agents/skills` and in a project's `.claude/skills` or
`.agents/skills` by itself. More come from GitHub, in Settings › Skills or in a terminal:

```bash
chuck skills add obra/superpowers --look
```

```bash
chuck skills add obra/superpowers brainstorming
```

What a skill says is followed, so a stranger's is looked at first: Chuck shows what is in it, and warns of hidden
characters, scripts run straight off the web, keys sent away and "don't tell the user". With such a warning it takes a
person who types yes, and a job can never let one in by itself. A project's own skills advise. They allow nothing.

## The window

<img src="assets/screenshots/chat.png" alt="An answer in light mode: the figure asked for in bold, the formula behind it drawn as one, and a table with its numbers lined up" width="100%">

Dark, light or the same as your desktop, in five colours, with text as big as you like it: Settings › Look.
Ctrl+K finds any command by what it does, and `/help` shows them all.

**As many conversations as you like, at the same time.** Chuck opens with a new one; the earlier ones are in the list on
the left. While one works, press Ctrl+N and give another task: each has its own job, its own stop button and its own
undo, and none waits for the others. What Chuck remembers about you is shared by all of them. A conversation in which
you asked nothing isn't kept, but what you had typed and not sent yet is still in its box the next time.

| Key | Does |
|---|---|
| Enter · Shift+Enter | send · new line |
| Esc | stop everything |
| Ctrl+K | find any command |
| Ctrl+N | a new conversation |
| Ctrl+M | dictate: what you say is written into the box |
| Ctrl+T | a hands-free talk: say it, hear the answer, go on |
| Ctrl and + · − · 0 | bigger text · smaller · as it was |
| Ctrl+V | paste a picture |

<details>
<summary><b>Every command</b></summary>
<br>

| Command | Does |
|---|---|
| `/check [device]` · `/fix [device] [what]` | what's wrong and what's fine · repair it |
| `/devices` | connect a phone or another PC |
| `/access [full, ask or look]` · `/model [name]` · `/connect` | what it may do · which AI thinks · your key |
| `/folder [path]` | the folder it works in |
| `/continue [what to add]` | carry on a job that stopped early |
| `/diff` · `/undo` | every change of the last job · put it all back |
| `/remind <when>: <what>` | a reminder; `/remind me to call Mum tomorrow at 9` does it too |
| `/job <when>: <what>` | a job that is done by itself then |
| `/daemon <when>: <what>` | something to look at then; it reports to the Inbox |
| `/doctor` | does everything Chuck needs work? |
| `/export` · `/cost` · `/clear` | save the conversation · what was spent · start a new one |
| `/help` | every command and key; a click uses one |
| `/update` · `/restart` | get the newest Chuck · open it |

</details>

**With the window closed.** Closing Chuck ends everything it started. To have reminders and scheduled jobs run anyway,
from login on, switch on Settings › Jobs › Keep working in the background, or:

```bash
chuck watch on
```

<img src="assets/screenshots/daemons.png" alt="A reminder in the conversation, and on the right the Inbox with a watcher's report and what is scheduled" width="100%">

## The terminal

The same Chuck, with the same settings, conversations and limits. `chuck chat` is a conversation, and
`chuck "free up some disk space"` does one job.

<details>
<summary><b>Every command</b></summary>
<br>

| Command | Does |
|---|---|
| `chuck "free up some disk space"` | do it |
| `chuck chat` | a conversation, one thing after another |
| `chuck ask "what changed in GTK 4.16?"` | an answer; nothing is changed |
| `chuck run -C DIR "fix the failing test"` | a job in a folder (`--max-usd N`, `-i picture.png`, `--no-limits`, `-v`) |
| `chuck continue` · `chuck rewind` | carry on a job · put a folder back |
| `chuck kept` | what it deleted or wrote over elsewhere: bring it back |
| `chuck check [NAME]` · `chuck fix [NAME]` | a health check · repair what it found |
| `chuck devices` · `connect` · `on` · `kit` | your other machines |
| `chuck setup` · `key` · `models` · `access` | the AI, its key and model, and what Chuck may do |
| `chuck voice install` · `chuck voice say "hello"` | set the voice up · hear it (`install german` fetches a language's voice ahead) |
| `chuck remind 'friday at 9: call the bank'` · `chuck job 'every sunday at 19: tidy my Downloads'` | a reminder · a job done by itself then |
| `chuck watch on` · `daemons` · `inbox` | background jobs, and what they reported |
| `chuck doctor` · `ledger` · `update` | is everything all right · what was run · the newest Chuck |

`chuck help` lists it all. Exit status: 0 done, 2 not finished (with what is missing), 1 failed.

</details>

## Your other machines

**A phone.** Plug it in. An Android phone needs USB debugging on, and then Chuck can check it, clean it, copy files,
install apps and use its screen.

**Another PC.** Linux, Mac or Windows, over SSH:

```bash
chuck connect sam@192.168.1.20 --name laptop
```

Then ask for it by name: *"free up space on laptop"*. Each machine has its own setting for what Chuck may change on it.

**A PC with no network.** This puts a checker on a USB stick. Run it there, bring the stick back, and Chuck reads what
it found:

```bash
chuck kit /media/usb
```

## Install, update, uninstall

GitHub builds and tests every version, and the installer fetches the newest one that passed, checks its checksum and
puts it in your home folder. It takes seconds. If system packages are missing, it installs them, and that is when you're
asked for your password. Then Chuck opens, and the installer goes on with two extras: a browser for pages that turn bots
away (about 300 MB) and the natural voice (about 600 MB). Ctrl-C skips them, and so do `CHUCK_CAMOUFOX=0` and
`CHUCK_VOICE=0`.

| Your machine | What you get |
|---|---|
| Arch, CachyOS, Fedora 40+, Ubuntu 24.04+, Debian 13+, openSUSE Tumbleweed, on a PC or ARM | the window, and `chuck` in a terminal |
| an older Linux, a server, a Raspberry Pi (64-bit) | `chuck` in a terminal: one file that needs nothing installed, and does the same work |

It opens in about half a second. The program is 25 MB, and the window takes about 35 MB of memory besides what GTK and
your graphics driver use.

To read the installer before you run it:

```bash
curl -fsSLO https://raw.githubusercontent.com/the-priest/ChuckNorris/main/install.sh && less install.sh
```

```bash
bash install.sh
```

**Updating.** When there is a newer version, a row on the left of the window says so, and a click puts it in. `/update`
and `chuck update` do the same. Settings, keys, conversations and memory stay. A version that was just pushed is tested
first, so it takes about 15 minutes to arrive.

<details>
<summary><b>Uninstalling</b></summary>
<br>

```bash
chuck watch off
```

```bash
rm -f ~/.local/bin/chuck ~/.local/bin/chucknorris ~/.local/share/applications/org.thepriest.chucknorris.desktop ~/.local/share/icons/hicolor/*/apps/org.thepriest.chucknorris.png
```

Your conversations, settings and keys too:

```bash
rm -rf ~/.local/share/chucknorris ~/.config/chucknorris ~/.cache/chuck ~/.cache/camoufox
```

</details>

<details>
<summary><b>Where things live</b></summary>
<br>

| Path | What |
|---|---|
| `~/.config/chucknorris/settings.json` | settings and API keys, readable only by you |
| `~/.config/chucknorris/CHUCK.md` · `skills/` | your rules · your skills |
| `~/.config/chucknorris/devices.json` · `mcp.json` | machines you connected · MCP servers |
| `~/.config/chucknorris/daemons.json` · `inbox.json` | what is scheduled · what was reported |
| `~/.local/share/chucknorris/fleet-chats/` | conversations |
| `~/.local/share/chucknorris/checkpoints/` · `resume/` | snapshots to go back to · jobs that can carry on |
| `~/.local/share/chucknorris/kept/` | what jobs deleted or wrote over outside a project, for 30 days |
| `~/.local/share/chucknorris/memory/` | facts it was told to keep |
| `~/.local/share/chucknorris/browser/` | the browser's sign-ins (Settings › Web clears them) |
| `~/.local/state/chucknorris/chuck.log` | errors, with keys blanked |

</details>

## How it is tested

A program that may do anything on your computer has to stand more than normal use. So many of Chuck's nearly 700 tests are no
demonstrations. They try to break it:

- **One destroys files** in a whole home folder with every command that can, several at a time, then has Chuck bring them
  back and compares every byte. Before 19.5.0 came out it did that for 3,000 rounds without losing
  one. The last mistake it found had taken more than a thousand rounds to show.
- **One uses the window wrongly**: it says things twice, deletes conversations while jobs run in them, opens two windows on
  the same one, kills Chuck in the middle of a word and damages its files. Then it asks whether a single word was lost.
- **One plays an AI that has lost its mind**: broken calls, endless repeats, "done" when nothing was done.
- **One takes away what every program counts on**: a disk with room, a home folder, somebody who reads what it says.
- **One holds the safety check to its word** on 1,371 commands.

Every push to `main` goes through all of them, and a version that fails one isn't offered to you. That has happened: there
was never a 19.3.0 to download.

What they can't show: how good an AI's judgement is, how a real AI service behaves on a bad day (no test has a key), and
that there is nothing left to find. Nobody outside the project has checked Chuck.

[docs/TESTING.md](docs/TESTING.md) says what each test does, what it found and how to run it for hours.
[SECURITY.md](SECURITY.md) says what protects you, and for each point where that protection ends.

## When something's wrong

Start with `/doctor` or `chuck doctor`. It checks the AI connection, the sandbox, search, browser, voice, MCP and
language servers, and says what to do about each problem.

| You see | It means |
|---|---|
| *Not finished yet*, and the budget is used up | Press **Keep going**, or raise what a job may spend in Settings › Jobs |
| *The daily (or monthly) spending limit is reached* | Your own limit. Raise it in Settings › Jobs |
| The voice sounds robotic | espeak-ng is speaking. Run `chuck voice install` for the natural one |
| Pages can't be read | The site turns bots away. Run the installer again if `/doctor` says Camoufox is missing |
| It was built here and that failed | The log is `~/.local/share/chucknorris/rust-build.log`. The Chuck you had keeps working |

Anything else: [open an issue](https://github.com/the-priest/ChuckNorris/issues) with what you asked, what happened, and
what `chuck doctor` says. It prints no keys, but look it over before you post it.

## Building and testing

You need Rust 1.88+, GTK 4.14+ and libadwaita 1.5+. In a clone of the repository, `./install.sh` builds and installs it. By hand:

```bash
cargo build --release -p chuck
```

```bash
cargo test --workspace
```

The terminal only, with no GTK needed:

```bash
cargo build --release -p chuck --no-default-features
```

[ARCHITECTURE.md](ARCHITECTURE.md) explains how Chuck is put together, and [CHANGELOG.md](CHANGELOG.md) what changed.

## Licence

[MIT](LICENSE): use it, change it, pass it on. Two parts come from others, under their own licences: the dictionaries
that tell the voice how English words are said, from [Misaki](https://github.com/hexgrad/misaki) (Apache-2.0, in
`crates/chuck-voice/src/words`), and the typefaces [Inter](https://github.com/rsms/inter) and
[JetBrains Mono](https://github.com/JetBrains/JetBrainsMono) (SIL Open Font License, in `crates/chuck-ui/fonts`).
