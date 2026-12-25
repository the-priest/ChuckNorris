<div align="center">

<a href="https://the-priest.github.io/ChuckNorris/"><picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/readme/banner-dark.webp">
  <img src="docs/readme/banner-light.webp" alt="Chuck. Say what you need. Your computer does it." width="100%">
</picture></a>

<br>

**The free assistant that does the work.** It fixes the computer, writes the letter, sorts the photos,<br>
builds the website, and shows you every step.

[![version](https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fthe-priest%2FChuckNorris%2Fmain%2FCargo.toml&query=%24.workspace.package.version&label=version&color=B47B0F&style=for-the-badge&labelColor=161513)](https://github.com/the-priest/ChuckNorris/releases/latest)
[![tests](https://img.shields.io/github/actions/workflow/status/the-priest/ChuckNorris/ci.yml?branch=main&label=tests&style=for-the-badge&labelColor=161513&color=B47B0F)](https://github.com/the-priest/ChuckNorris/actions/workflows/ci.yml)
[![runs on](https://img.shields.io/badge/runs_on-Linux_%26_Windows-B47B0F?style=for-the-badge&labelColor=161513)](#where-it-runs)
[![licence](https://img.shields.io/badge/free-MIT-B47B0F?style=for-the-badge&labelColor=161513)](LICENSE)

**[Get it](#get-chuck)** &nbsp;·&nbsp; **[What it does](#what-it-does)** &nbsp;·&nbsp; **[Its voices](#talk-to-it)** &nbsp;·&nbsp; **[Safety](#you-hold-the-belt)** &nbsp;·&nbsp; **[Windows](#windows)** &nbsp;·&nbsp; **[The guide](docs/GUIDE.md)**

</div>

```bash
curl -fsSL https://raw.githubusercontent.com/the-priest/ChuckNorris/main/install.sh | sh && chucknorris
```

<div align="center">

<a href="https://the-priest.github.io/ChuckNorris/#see"><img src="docs/readme/chuck.webp" alt="Chuck's window: rings run over the first screen, somebody types a question, and the answer writes itself, with headings and steps" width="92%"></a>

<sub>The real thing, a little sped up. <a href="https://the-priest.github.io/ChuckNorris/#see"><b>Watch it with sound</b></a> and hear Chuck read the answer.</sub>

</div>

## If you can text a friend, you can use Chuck

You don't have to know the name of the problem, the right program or a single command. Say it the way you'd say it to
somebody who's good with computers.

| | |
|:--|:--|
| **Make it work** | *"What's wrong with this computer? Fix what you can."* |
| **Help the family** | *"Free up space on Dad's laptop."* · *"Get the pictures off this phone before it dies."* |
| **Study** | *"Explain this chapter so that I get it, then test me."* |
| **Get the job** | *"Here's the ad and my old CV. Make it fit, and practise the interview with me."* |
| **Beat the paperwork** | *"I have to cancel this contract. Write the letter, and tell me by when it has to be there."* |
| **Run a business** | *"Make a spreadsheet of this bank export, with a chart for each month."* |
| **Make things** | *"A poster for our summer party, A3, no clip art."* · *"Turn this book into an audiobook."* |
| **Write code** | *"The parser crashes on empty input. Fix it and add tests."* |
| **Look after servers** | *"Tell me when the disk is above 90%."* |

Then watch. It looks, works, checks what came out, and tells you in plain words what it did.

## What it does

<table>
<tr>
<td width="33%" valign="top">
<img src="docs/readme/done.svg" width="44" alt=""><br>
<b>It finishes</b><br>
What you asked for is written down first, and every point needs a real check with a real result. "Done" is decided by code, not by the AI saying so.
</td>
<td width="33%" valign="top">
<img src="docs/readme/undo.svg" width="44" alt=""><br>
<b>It can go back</b><br>
A snapshot before it changes a project, and one click puts it back, byte for byte. What it deletes elsewhere is kept for 30 days.
</td>
<td width="33%" valign="top">
<img src="docs/readme/skills.svg" width="44" alt=""><br>
<b>It knows how</b><br>
169 skills built in: no sound, lost photos, a CV, a contract, a leaking tap, a hard bug. Thousands more to add, in the format Claude Code, Codex and Cursor use.
</td>
</tr>
<tr>
<td valign="top">
<img src="docs/readme/files.svg" width="44" alt=""><br>
<b>It works with what you have</b><br>
Word, Excel, PowerPoint and PDF without Office. Scans, photos, films, recordings. Your mail and calendar, which it reads and drafts for.
</td>
<td valign="top">
<img src="docs/readme/web.svg" width="44" alt=""><br>
<b>It looks things up</b><br>
Searches the web, reads the pages, uses a real browser. Before you see an answer, it is held against what Chuck really read and ran.
</td>
<td valign="top">
<img src="docs/readme/watch.svg" width="44" alt=""><br>
<b>It keeps watch</b><br>
Reminders, jobs every Sunday at 7, a word when a disk fills up or a service falls over. It works while you don't.
</td>
</tr>
<tr>
<td valign="top">
<img src="docs/readme/devices.svg" width="44" alt=""><br>
<b>It reaches further</b><br>
Android phones over a cable. Other Linux PCs, Macs and Windows PCs over the network. Notion, Todoist, GitLab, Stripe and hundreds more through MCP.
</td>
<td valign="top">
<img src="docs/readme/voice.svg" width="44" alt=""><br>
<b>It talks</b><br>
Press <b>Talk</b>, say it, hear the answer, go on. Listening and speaking happen on your own computer.
</td>
<td valign="top">
<img src="docs/readme/yours.svg" width="44" alt=""><br>
<b>It's yours</b><br>
No account, no ads, no telemetry, no paid version. All of its source is here.
</td>
</tr>
</table>

<img src="assets/screenshots/job-done.png" alt="A finished job: each step in plain words, the Done card with what changed and how it was checked, and on the right its goals, each one ticked" width="100%">

<div align="center"><sub><b>Ctrl+N</b> starts the next job while this one runs &nbsp;·&nbsp; <b>Ctrl+K</b> finds any command &nbsp;·&nbsp; <b>Ctrl+T</b> starts a talk</sub></div>

## Get Chuck

**1. Paste one line.** Open a terminal (look for *Terminal* or *Konsole* in your apps, or press Ctrl+Alt+T), paste this and
press Enter. It's the last command you'll need.

```bash
curl -fsSL https://raw.githubusercontent.com/the-priest/ChuckNorris/main/install.sh | sh && chucknorris
```

**2. Give it a brain.** The first screen lists the AI services, each with a link to the page where you get a key. Not sure
which? Take [SiliconFlow](https://siliconflow.com) with **DeepSeek V4.1 Flash**: it's what Chuck is tuned for, and very cheap.

**3. Tell it what you need.** That's it.

> [!TIP]
> A good first try: click **check it** at the bottom left. Chuck looks your computer over, uses no AI for it, and it costs nothing.

<img src="assets/screenshots/health.png" alt="Asked for a check, Chuck says: 1 thing needs fixing and 2 are worth a look, with a button Fix it" width="100%">

### Windows

Chuck runs on Windows 10 and 11 through **WSL**, the Linux that Microsoft puts inside Windows. It's free.

**1.** Right-click the Start button, open **Terminal (Admin)**, and type this. Restart when it's done, and make up a name and a
password when *Ubuntu* asks for them.

```powershell
wsl --install
```

**2.** Open **Ubuntu** from the Start menu, and paste the same line as above:

```bash
curl -fsSL https://raw.githubusercontent.com/the-priest/ChuckNorris/main/install.sh | sh && chucknorris
```

**3.** Your Windows files are waiting under `/mnt/c`: *"Turn /mnt/c/Users/Sam/Documents/notes.docx into slides."*

<sub>The window opens on your Windows desktop, and <code>chuck</code> does the same work right in the Ubuntu window. Chuck lives in that Linux
and works on your files from there. More on WSL: <a href="https://learn.microsoft.com/windows/wsl/install">Microsoft's guide</a>.</sub>

## Talk to it

Fourteen voices, all made on your own computer. Pick one in **Settings › Voice**, and press **Test** to hear it.

| | |
|:--|:--|
| 🥋 **Chuck** | deep and steady, the one it starts with |
| 🎖️ **Veteran** <sup>new</sup> | an old soldier who has seen worse than your printer |
| 🤠 **Ranger** | a low, dry Texan |
| ✨ **Heart, Bella, Michael, Fenrir, Puck, Onyx, Nicole, Sarah** | American, from bright to low |
| ☕ **George, Fable, Emma** | British |

It reads your books to you, too: *"Turn this into an audiobook"* gives you a file with chapters. *"Make a podcast of this, the
Veteran and Heart talking"* works as well. And it writes down what is said in a recording, in nearly a hundred languages.

## You hold the belt

Chuck does as much as you let it. One click in the box you type in:

| | Access | What it means |
|:--:|:--|:--|
| ⬜ | **Look only** | nothing is changed |
| 🟨 | **Inside the folder** | only the project folder can change |
| 🟦 | **Asks first** | every change to the computer is shown to you before it happens |
| ⬛ | **Full access** | it gets on with it, and still stops before what can't be undone |

- **The brakes are code, not AI.** Wiping a disk, dropping a database, running a script straight off the web: it stops and
  asks, and no clever text on a web page can talk it out of that.
- **Your secrets stay secret.** A password you give it for a job goes where it's needed. The AI never sees it.
- **You set the budget.** Per job, per day, per month.

<img src="assets/screenshots/critical.png" alt="A command that runs a script straight off the web waits: This runs something unchecked. Sure? with Do it anyway and No" width="100%">

<div align="center">

[How it decides, and what to know before you start](docs/GUIDE.md#good-to-know) &nbsp;·&nbsp; [Every protection, one by one](SECURITY.md)

</div>

## Tested the hard way

<table>
<tr>
<td align="center" width="25%"><h3>970+</h3>tests on<br>every version</td>
<td align="center" width="25%"><h3>100%</h3>of a wrecked home folder<br>brought back, byte for byte</td>
<td align="center" width="25%"><h3>9</h3>Linux distributions<br>worked on for real</td>
<td align="center" width="25%"><h3>0</h3>accounts, ads<br>and trackers</td>
</tr>
</table>

One test kills Chuck in the middle of a word and asks whether a single one was lost. One plays an AI that has lost its mind.
One takes away the disk, the memory and the home folder. [Here is what each of them does](docs/TESTING.md).

## What it costs

**Chuck is free.** The AI service you choose costs a little: with DeepSeek V4.1 Flash about **$0.16 for a million tokens read**
and $0.63 for a million written, where a page of text is around 700. Chuck shows what each job cost, to the cent and below.

| Use | |
|:--|:--|
| **SiliconFlow**, DeepSeek V4.1 Flash | what Chuck is tuned for |
| **Claude, GPT, Gemini, DeepSeek, Mistral, Grok, Groq, OpenRouter** | paste a key, pick a model |
| **[Ollama](https://ollama.com)**, or anything that speaks OpenAI's format | on your own machine: free, and your work stays there |

## Where it runs

| You have | You get |
|:--|:--|
| 🖥️ **A desktop**: Ubuntu, Mint, Debian, Fedora, Arch, openSUSE, Rocky, Alpine, Void … | the window, and `chuck` in a terminal |
| 🪟 **Windows 10 or 11** | the same, [through WSL](#windows) |
| 🗄️ **A server, a Raspberry Pi of any age, an old 32-bit PC, a RISC-V board** | `chuck` in a terminal: one file, nothing to install |

It opens in about half a second. Updates show up on the left of the window, and one click puts them in.

## More

<table>
<tr>
<td width="50%" valign="top">

**Learn**
- [Chuck's own page](https://the-priest.github.io/ChuckNorris/), with a sample of its voice
- [The guide](docs/GUIDE.md): every feature, key and command
- [What's new](CHANGELOG.md)

</td>
<td width="50%" valign="top">

**Look inside**
- [Architecture](ARCHITECTURE.md): how it's built
- [Tests](docs/TESTING.md): what each one does, and what it found
- [Security](SECURITY.md)

</td>
</tr>
</table>

<details>
<summary><b>Something's not right?</b></summary>
<br>

Type `/doctor` in the window, or `chuck doctor` in a terminal. It looks at everything Chuck needs, and says what to do.

| You see | Do this |
|:--|:--|
| Answers could be better | Type `/bench`: the AI does twelve small jobs, and you see how good it is. Try another model |
| *Not finished yet*, and the budget is used up | Press **Keep going**, or raise what a job may spend in Settings › Jobs |
| *The daily (or monthly) spending limit is reached* | It's your own limit: Settings › Jobs |
| The voice sounds robotic | `chuck voice install` gets the natural one |
| A page can't be read | Run the installer again if `/doctor` says Camoufox is missing |

Anything else: [open an issue](https://github.com/the-priest/ChuckNorris/issues) with what you asked, what happened, and what
`chuck doctor` says. It prints no keys, but look it over before you post it.

</details>

<details>
<summary><b>Build it yourself</b></summary>
<br>

Rust 1.88+, GTK 4.14+ and libadwaita 1.5+. The tests need no key.

```bash
cargo build --release -p chuck
```

```bash
cargo test --workspace
```

For the terminal only, without GTK, add `--no-default-features` to the build.

</details>

<details>
<summary><b>Licence and thanks</b></summary>
<br>

[MIT](LICENSE): use it, change it, pass it on. Some parts come from others, under their own licences: the dictionaries that tell
the voice how English words are said, from [Misaki](https://github.com/hexgrad/misaki) (Apache-2.0, in
`crates/chuck-voice/src/words`), and the typefaces [Inter](https://github.com/rsms/inter) and
[JetBrains Mono](https://github.com/JetBrains/JetBrainsMono) (SIL Open Font License, in `crates/chuck-ui/fonts`). Whose work the
built-in skills rest on is in [skills/NOTICE.md](skills/NOTICE.md). The Veteran speaks with
[Chatterbox Turbo](https://github.com/resemble-ai/chatterbox) by Resemble AI (MIT), fetched when you set him up; his voice was made
by an AI and is nobody's own.

</details>

<div align="center">
<br>
<img src="assets/gi-224.png" alt="" width="72">

**Chuck doesn't search the web. The web reports to Chuck.**

<sub>If it saved your afternoon, a ⭐ helps others find it.</sub>

</div>
