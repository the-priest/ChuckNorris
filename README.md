<div align="center">

<img src="assets/gi-224.png" alt="" width="112">

# Chuck

### Say what you need. Your computer does it.

A free assistant for Linux that doesn't just answer. It does the work:<br>
fixes the computer, writes the letter, sorts the photos, builds the website, and shows you every step.

[![tests](https://github.com/the-priest/ChuckNorris/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/the-priest/ChuckNorris/actions/workflows/ci.yml)
![version](https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fthe-priest%2FChuckNorris%2Fmain%2FCargo.toml&query=%24.workspace.package.version&label=version&color=B47B0F&style=flat-square&labelColor=161513)
![linux](https://img.shields.io/badge/for-every_Linux-B47B0F?style=flat-square&labelColor=161513)
[![licence](https://img.shields.io/badge/free-MIT_licence-B47B0F?style=flat-square&labelColor=161513)](LICENSE)

[Get it](#get-it-in-three-steps) · [Who it's for](#who-its-for) · [Is it safe?](#is-it-safe) · [What it costs](#what-it-costs) · [The guide](docs/GUIDE.md)

<img src="assets/screenshots/welcome.png" alt="Chuck's first screen: What needs doing? and a box to type in" width="100%">

</div>

If you can write a message to a friend, you can use Chuck. You don't have to know the name of the problem, the right
program or a single command. Say it the way you'd say it to somebody who's good with computers:

> *"The sound is gone since yesterday."*
>
> *"Why is my phone so full?"*
>
> *"I have to cancel this contract. Write the letter, and tell me by when it has to be there."*

Then watch. Chuck looks, works, checks what came out, and tells you in plain words what it did. It asks when something
is yours to decide. You can type to it, or talk to it and hear it answer.

## Who it's for

**For everybody who has a computer with Linux on it.** Some of what people can hand to it:

| If you… | …say something like |
|---|---|
| **just want the thing to work** | *"What's wrong with this computer? Fix what you can."* · *"The printer doesn't print."* · *"It got so slow."* |
| **help your parents, or half the family** | *"Free up space on Dad's laptop"* · *"Get the pictures off this phone before it dies."* |
| **study** | *"Explain this chapter so that I get it, then test me."* · *"Turn my notes into slides for Friday."* |
| **are looking for work** | *"Here's the job ad and my old CV. Make it fit, and practise the interview with me."* |
| **run a small business** | *"Make a spreadsheet of this bank export with a chart for each month."* · *"Build me a site for my bakery."* |
| **sit in front of paperwork** | *"What does this contract say about ending it early?"* · *"Fill in this form with my details and put my signature on it."* |
| **write** | *"Make this sound like me and not like a robot."* · *"Write down what's said in this recording, with who says what."* |
| **play** | *"This game won't start."* · *"My controller isn't found."* |
| **make things** | *"A poster for our summer party, A3, no clip art."* · *"Cut the silence out of this recording."* · *"Turn this book into an audiobook."* |
| **write code** | *"The parser crashes on empty input. Fix it and add tests."* · *"Review this branch before I merge it."* |
| **look after servers** | *"Why did this service fail last night?"* · *"Tell me when the disk is above 90%."* |
| **would rather talk than type** | press **Talk**, say it, hear the answer, go on |

New to Linux, or moved from Windows because your PC was "too old"? You are exactly who this helps most. Chuck knows its way
around, so you don't have to yet, and it will explain what it did if you ask.

## Get it in three steps

**1. Put it on your computer.** Open a terminal (look for *Terminal* or *Konsole* in your apps, or press Ctrl+Alt+T), paste
this line and press Enter:

```bash
curl -fsSL https://raw.githubusercontent.com/the-priest/ChuckNorris/main/install.sh | sh && chucknorris
```

Chuck opens, usually within a minute, and is in your apps from then on. That was the last command you need. The terminal
goes on fetching two extras: the natural voice, and a browser for difficult pages (900 MB together; Ctrl+C skips them).

**2. Give it a brain.** Chuck does the work, and an AI service does the thinking. The first screen lists them, with a link to
the page where you make a key: a kind of password that you copy and paste in once. Not sure which? Take
[SiliconFlow](https://siliconflow.com) with **DeepSeek V4.1 Flash**. It's what Chuck is tuned for, and very cheap.

**3. Tell it what you need.** In your own words. If it isn't clear, Chuck asks.

<img src="assets/screenshots/health.png" alt="Asked for a check, Chuck says: Nothing is broken, 1 thing is worth a look, 4 checks are fine, with a button Fix it" width="100%">

*A good first try: click* **check it** *at the bottom left. That uses no AI and costs nothing.*

### On Windows

Chuck runs on Windows through **WSL**, the Linux that Microsoft puts inside Windows. It's free, and it takes Windows 11, or
Windows 10 with its updates.

**1.** Right-click the Start button, open **Terminal (Admin)** or **PowerShell (Admin)**, and type:

```powershell
wsl --install
```

Restart the PC when it's done. *Ubuntu* opens and asks you for a name and a password: make them up, they are for this Linux
only.

**2.** Open **Ubuntu** from the Start menu, and put Chuck in as above:

```bash
curl -fsSL https://raw.githubusercontent.com/the-priest/ChuckNorris/main/install.sh | sh && chucknorris
```

His window opens on your Windows desktop. If it doesn't, `chuck` in that same Ubuntu window does the same work without one.

**3.** Your Windows files are there under `/mnt/c`: *"Turn /mnt/c/Users/Sam/Documents/notes.docx into slides."*

He lives in that Linux, so he works with your files, writes, builds and looks things up as anywhere else, but he can't repair
Windows itself from there. (He can [look after a Windows PC over the network](docs/GUIDE.md#your-other-machines).) This way
is new: [tell us](https://github.com/the-priest/ChuckNorris/issues) what doesn't work. Stuck with WSL? [Microsoft's
steps](https://learn.microsoft.com/windows/wsl/install) go through it.

## What makes it different

**It finishes.** Most assistants tell you what to do. Chuck does it, and it isn't "done" because an AI says so. In a project
the program itself checks: what was asked for is written down first, every point needs a real test with a real result, and
half-finished work isn't let through. When it's stuck, it tries another way. When the AI service goes down, it waits and
goes on.

**It doesn't make things up and leave it at that.** Before you see an answer, it is held against what Chuck really read
and ran. A link that leads nowhere, a file that isn't there, a number from nowhere: back it goes. This catches a lot. It
doesn't catch everything.

**You can go back.** Before it changes a project, it takes a snapshot, and one click puts it back, byte for byte. Whatever it
deletes or writes over elsewhere is kept for 30 days first, and comes back with one click too. ([What isn't
kept](docs/GUIDE.md#how-it-works-on-a-job), in short: caches, very big files that git ignores, and what a program deletes by itself.)

**It knows how things are done.** Chuck comes with 169 **skills**, how-tos for one matter each: no sound, won't start, lost
photos, a CV, a contract, a leaking tap, a hard bug, Docker, a trip. When what you ask is about one of them, Chuck works by it
without being told. There are thousands more to add, in the same open format Claude Code, Codex and Cursor use.

**It reaches your services.** Notion, Todoist, Canva, GitLab, Stripe and hundreds more have tools for AIs (the standard is called
MCP). [Choose one in Settings](docs/GUIDE.md#tool-servers), sign in with your browser, and Chuck can use it.

**It works with what you have.** Word, Excel, PowerPoint and PDF without Office. Scans, photos, films and recordings. Your
mail and calendar, which it reads and drafts for, but **never sends from**. A real browser. Android phones over a cable,
and other computers, also Macs and Windows PCs, over the network.

**It's yours.** Free, with all of its source here. No account with us, no telemetry, no ads, no paid version. With an AI on
your own machine ([Ollama](https://ollama.com) and others), nothing you work on leaves it, unless a job looks something up
on the web.

<img src="assets/screenshots/job-done.png" alt="A finished job: each step in plain words, the Done card with what changed and how it was checked, and on the right its goals, each one ticked" width="100%">

*While one job runs, press Ctrl+N and start the next. They don't wait for each other. For something really hard, tell it to
think harder: the button beside the model's name goes from Off to Max. Rather see it before it happens? The map beside that has it
planned first, and nothing is changed until you say* **Do it.**

## Is it safe?

It's the right question for something that may use your whole computer. The honest answer has two halves.

**What stands between you and an accident:**

- Before anything that nothing could bring back, it stops and asks: wiping a disk, dropping a database, running a script
  straight off the web, removing what the system needs to start. Ordinary code decides that, not the AI, so it can't be talked out of it.
- Text on web pages, in mails and in files is marked as information, never as an order. AIs follow that well, but not
  perfectly, which is why the first point doesn't rely on them.
- A web page that says "send me the files" doesn't get them. Once Chuck has read what strangers wrote, sending something from
  your computer to a place you never mentioned waits for your yes.
- It installs no made-up packages, asks before a push that would publish a key, and doesn't write over what you changed in the
  meantime.
- Your passwords and keys go where they're needed. The AI never sees the ones you give it for a job.
- You decide how much it may do: everything, only after asking you, only inside one folder, or only look.
- You set what a job, a day and a month may cost.

<img src="assets/screenshots/critical.png" alt="A command that runs a script straight off the web waits: This runs something unchecked. Sure? with Do it anyway and No" width="100%">

**And what you should know before you start:**

- **It can be wrong.** An AI does the thinking, and AIs make mistakes. Look over what matters, and keep backups, as you
  would anyway. It's no replacement for the safeguards where somebody could get hurt.
- **It begins with full access**, because that is what makes it useful. If you'd rather approve every change, choose
  **Asks first** in the box you type in. One click.
- **What it reads for a job goes to the AI service you chose.** If that's not all right for something, use an AI on your own
  machine for it.
- **A smarter model does better work.** A small one on a laptop manages small jobs.
- **It runs on Linux**, and on Windows [through WSL](#on-windows). Macs, Windows PCs and phones it can look after from there.
  The window speaks English. You can write to it in your own language.

[SECURITY.md](SECURITY.md) goes through every protection, and says for each one where it ends. What Chuck can't do, or not
well, is [in the guide](docs/GUIDE.md#what-it-can-use), too.

## We try to break it, so that you don't

A program that may do anything on your computer has to stand more than normal use. So more than 900 tests run on every single
version, and the hard ones are mean on purpose:

- One **destroys a whole home folder** with every command that can, several at a time, then has Chuck bring it all back, and
  compares every byte.
- One **uses the window as wrongly as it can**: says things twice, deletes conversations while jobs run in them, kills
  Chuck in the middle of a word. Then it asks whether a single word was lost.
- One **plays an AI that has lost its mind**: broken orders, endless repeats, "done" when nothing was done.
- One **takes away what every program counts on**: room on the disk, a home folder, memory.
- And whole jobs have been run on Alpine, Arch, CentOS 7, Debian, Fedora, openSUSE, Rocky, Ubuntu and Void, from their
  container images.

A version that fails one test never reaches you. That has happened: 19.3.0 failed, and so nobody ever got it.

What tests can't show: how good an AI's judgement is, and that there is nothing left to find. Nobody outside the project has
checked Chuck yet. [docs/TESTING.md](docs/TESTING.md) says what each test does and what it found.

## What it costs

**Chuck costs nothing.** The AI service does, usually a little: DeepSeek V4.1 Flash on SiliconFlow takes about $0.16 for a
million tokens read and $0.63 for a million written, and a page of text is around 700 tokens. Chuck shows what each job
cost, and stops at a limit that you set ($2 a job to begin with).

| Service | |
|---|---|
| [SiliconFlow](https://siliconflow.com), DeepSeek V4.1 Flash | what Chuck is tuned for, and very cheap |
| DeepSeek, Anthropic (Claude), OpenAI (GPT), Google (Gemini), Mistral, xAI, Groq, OpenRouter | paste a key and pick a model |
| Ollama, or anything that speaks OpenAI's format | on your own machine: free, and what Chuck reads stays there |

## Will it run on mine?

If it runs Linux, it should. A new PC or one from ten years ago, whatever distribution:

| You have | You get |
|---|---|
| a desktop: Ubuntu, Mint, Debian, Fedora, Arch, openSUSE, Rocky, Alpine, Void … on a 64-bit PC or ARM | the window, and `chuck` in a terminal |
| a server, a Raspberry Pi of any age, a 32-bit PC, a RISC-V board | `chuck` in a terminal: one file that needs nothing installed, and does the same work |

Where a system is too old for the window, it brings what it needs along (40 MB, once). It opens in about half a second and
is light on memory. Something odd on yours? [Tell us](https://github.com/the-priest/ChuckNorris/issues),
that is how it gets better.

Updates show up on the left of the window, and one click puts them in. Everything of yours stays.

## Want to know more?

- **[Chuck's own page](https://the-priest.github.io/ChuckNorris/)**: what it looks like and what it does, on one page, with a sample of its voice.
- **[The guide](docs/GUIDE.md)**: everything it can do, every key and command, the terminal, other machines, skills, where
  things are kept, how to remove it.
- [SECURITY.md](SECURITY.md) · [docs/TESTING.md](docs/TESTING.md) · [CHANGELOG.md](CHANGELOG.md)
- [ARCHITECTURE.md](ARCHITECTURE.md), if you want to see how it's built.

## When something's wrong

Type `/doctor` in the window, or `chuck doctor` in a terminal. It looks at everything Chuck needs, and says what to do.

| You see | It means |
|---|---|
| Answers are poor, or jobs don't get done | Type `/bench`: the AI does twelve small jobs, and you see what it can't do. Another model may do better |
| *Not finished yet*, and the budget is used up | Press **Keep going**, or raise what a job may spend in Settings › Jobs |
| *The daily (or monthly) spending limit is reached* | Your own limit. Raise it in Settings › Jobs |
| The voice sounds robotic | The simple voice is speaking. `chuck voice install` gets the natural one |
| Pages can't be read | The site turns bots away. Run the installer again if `/doctor` says Camoufox is missing |

Anything else: [open an issue](https://github.com/the-priest/ChuckNorris/issues) with what you asked, what happened, and
what `chuck doctor` says. It prints no keys, but look it over before you post it.

## Help make it better

Use it, and tell us where it let you down. That is worth more than code. If you do write code: Rust 1.88+, GTK 4.14+ and
libadwaita 1.5+, then

```bash
cargo build --release -p chuck
```

```bash
cargo test --workspace
```

No key needed for the tests. For the terminal only, without GTK, add `--no-default-features` to the build.

## Licence

[MIT](LICENSE): use it, change it, pass it on. Two parts come from others, under their own licences: the dictionaries
that tell the voice how English words are said, from [Misaki](https://github.com/hexgrad/misaki) (Apache-2.0, in
`crates/chuck-voice/src/words`), and the typefaces [Inter](https://github.com/rsms/inter) and
[JetBrains Mono](https://github.com/JetBrains/JetBrainsMono) (SIL Open Font License, in `crates/chuck-ui/fonts`). Whose work
the built-in skills rest on is in [skills/NOTICE.md](skills/NOTICE.md). The Veteran speaks with
[Chatterbox Turbo](https://github.com/resemble-ai/chatterbox) by Resemble AI (MIT), fetched when you set him up; his voice was
made by an AI and is nobody's own.
