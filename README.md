<div align="center">

<a href="https://the-priest.github.io/ChuckNorris/"><picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/readme/banner-dark.webp">
  <img src="docs/readme/banner-light.webp" alt="Chuck. Say what you need. Your computer does it." width="100%">
</picture></a>

<br>

### Other assistants tell you what to do. Chuck does it.

**The app is free. The AI it starts with is free, too.** For Linux, Windows and Mac, open source, no card, no ads.

[![version](https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fthe-priest%2FChuckNorris%2Fmain%2FCargo.toml&query=%24.workspace.package.version&label=version&color=B47B0F&style=for-the-badge&labelColor=161513)](https://github.com/the-priest/ChuckNorris/releases/latest)
[![tests](https://img.shields.io/github/actions/workflow/status/the-priest/ChuckNorris/ci.yml?branch=main&label=tests&style=for-the-badge&labelColor=161513&color=B47B0F)](https://github.com/the-priest/ChuckNorris/actions/workflows/ci.yml)
[![runs on](https://img.shields.io/badge/runs_on-Linux_%7C_Windows_%7C_Mac-B47B0F?style=for-the-badge&labelColor=161513)](#where-it-runs)
[![licence](https://img.shields.io/badge/free-MIT-B47B0F?style=for-the-badge&labelColor=161513)](LICENSE)

**[Get it](#get-chuck)** &nbsp;·&nbsp; **[Free AI](#free-app-free-ai)** &nbsp;·&nbsp; **[What it does](#what-it-does)** &nbsp;·&nbsp; **[Can I trust it?](#can-i-trust-it)** &nbsp;·&nbsp; **[Windows](#windows)** &nbsp;·&nbsp; **[Mac](#mac)** &nbsp;·&nbsp; **[How good is it?](#how-good-is-it)** &nbsp;·&nbsp; **[Guide](docs/GUIDE.md)**

</div>

<div align="center">

<a href="https://the-priest.github.io/ChuckNorris/#see"><img src="docs/readme/chuck.webp" alt="Chuck's window: rings run over the first screen, somebody types a question, and the answer writes itself, with headings and steps" width="92%"></a>

<sub>The real thing, a little sped up. <a href="https://the-priest.github.io/ChuckNorris/#see"><b>Watch it with sound</b></a> and hear Chuck read the answer.</sub>

</div>

<div align="center">

### Chuck is ready to take over the world.
It starts with your to-do list.

</div>

You type *"the sound is gone since yesterday"*. Chuck looks where the sound goes, finds it's a monitor that isn't plugged in any more, switches it to your speakers, makes that stick, plays a test tone, and tells you so in two sentences. If you can write a message to a friend, you can use it.

## Get Chuck

**1. Paste one line.** It takes about a minute. Each system gets the Chuck that is made for it, and from then on it's in your apps.

<table>
<tr>
<td width="110" align="center"><b>Linux</b></td>
<td>In a terminal: look for <i>Terminal</i> or <i>Konsole</i> in your apps, or press <kbd>Ctrl</kbd> <kbd>Alt</kbd> <kbd>T</kbd>

```bash
curl -fsSL https://raw.githubusercontent.com/the-priest/ChuckNorris/main/install.sh | sh && chucknorris
```

</td>
</tr>
<tr>
<td align="center"><b>Windows</b><br><sub>10 and 11</sub></td>
<td>In <i>Terminal</i> or <i>PowerShell</i> from the Start menu. <a href="#windows">What it does there</a>

```powershell
irm https://raw.githubusercontent.com/the-priest/ChuckNorris/chuck-on-windows/install-windows.ps1 | iex
```

</td>
</tr>
<tr>
<td align="center"><b>Mac</b><br><sub>macOS 11 and newer</sub></td>
<td>In <i>Terminal</i>: press <kbd>⌘</kbd> <kbd>Space</kbd>, and type <i>Terminal</i>. <a href="#mac">What it does there</a>

```bash
curl -fsSL https://raw.githubusercontent.com/the-priest/ChuckNorris/main/install.sh | sh
```

</td>
</tr>
</table>

**2. Give it the free AI.** Chuck opens with [OpenRouter](https://openrouter.ai/keys) chosen already: click *Make a key here*, sign up, paste the key, press *Connect*. No card.

**3. Tell it what you need.** That's it.

> [!TIP]
> A good first try: click **check it** at the bottom left. Chuck looks your whole computer over, and uses no AI for it at all.

## Free app. Free AI.

Most assistants are free until they get useful. Chuck is open source, all of it, and it begins with an AI that costs nothing.

| | |
|:--|:--|
| **The app: $0** | Every feature, every voice, every update. There is no paid version |
| **The AI: $0** | **GLM-5.3**, given away by OpenRouter: about 50 requests a day, and a memory of a million tokens, more than a thousand pages at once |
| **When you want more: about 5 cents** | for a million tokens read by **DeepSeek V4.1 Flash** on OpenRouter, 24 cents for a million written. A day of small jobs costs cents. Chuck shows what each job cost, and stops at the limit you set |
| **Your own** | Claude, GPT, Gemini, Mistral, Grok, Groq, SiliconFlow or DeepSeek with your key, or a model on your own computer with [Ollama](https://ollama.com) or LM Studio: free for good, and nothing leaves the house |

Good to know: a job takes a few to a few dozen requests, so the free AI is for the small things of a day. Some free models learn from what they are sent, so keep private things for another one. When a free model is taken away, Chuck takes the next free one, never a paid one by itself. <sub>Prices as of December 2026.</sub>

## At a glance

| | |
|:--|:--|
| **What it is** | A desktop app for Linux, Windows and Mac, and the command `chuck` for the terminal. Written in Rust, 25 MB, open in half a second |
| **Who makes it** | An independent project by [the-priest](https://github.com/the-priest). No company behind it, nothing to sell, and no connection to Anthropic, DeepSeek or the man with the name |
| **What thinks in it** | A free AI to begin with, then whichever you like: a dozen services with your own key, or a model on your own machine |
| **What leaves your computer** | What a job needs goes to that AI, and to the pages and services the job uses. No account, no ads, no telemetry. Your voice is heard and made at home |
| **How finished it is** | **Ready to take over the world.** Made to be worked with every day: more than 1,000 tests have to pass before a version goes out, and it keeps getting better. An AI can still be wrong, and that's what the snapshots, Undo and the questions are for |

## What it does

<table>
<tr>
<td width="50%" valign="top">
<img src="docs/readme/computer.svg" width="40" alt=""><br>
<b>Fix your computer</b><br>
No sound, no Wi-Fi, a full disk, a PC that got slow or won't start. It installs programs the way your Linux does it, sees your screen, uses mouse and keyboard, and types in terminals. One click checks the whole machine, without any AI.
<br><sub><i>"What's wrong with this computer? Fix what you can."</i></sub>
</td>
<td width="50%" valign="top">
<img src="docs/readme/files.svg" width="40" alt=""><br>
<b>Make and change documents</b><br>
Word, Excel, PowerPoint and PDF, finished: real charts, over a hundred formulas worked out, your layout kept. It fills in forms, signs them, joins, splits and turns pages, reads scans, and translates a file into the same layout. No Office needed.
<br><sub><i>"Fill in this form with my details and sign it."</i></sub>
</td>
</tr>
<tr>
<td valign="top">
<img src="docs/readme/code.svg" width="40" alt=""><br>
<b>Write and fix code</b><br>
It finds its way by meaning, knows your language servers, renames everywhere, and applies a patch whole or not at all. It runs the tests, opens what it built and uses it as you would. A "Done" that nobody tried out doesn't get through.
<br><sub><i>"The parser crashes on empty input. Fix it and add tests."</i></sub>
</td>
<td valign="top">
<img src="docs/readme/web.svg" width="40" alt=""><br>
<b>Use the web for you</b><br>
It asks several search engines, reads the pages, and answers with links and dates. In a real browser it clicks, types and fills in, notices when a page has moved under its hands, and stays signed in between jobs.
<br><sub><i>"When does the last train to Vienna leave on Friday?"</i></sub>
</td>
</tr>
<tr>
<td valign="top">
<img src="docs/readme/voice.svg" width="40" alt=""><br>
<b>Talk, listen and record</b><br>
Hands-free: you speak, it works, and you can talk to it all the while. It records your screen, turns a book into an audiobook with chapters, dubs a film from its subtitles, and writes down a meeting with who said what.
<br><sub><i>"Turn this book into an audiobook."</i></sub>
</td>
<td valign="top">
<img src="docs/readme/watch.svg" width="40" alt=""><br>
<b>Work while you don't</b><br>
Reminders, jobs on a schedule, and watchers that speak up when a disk fills, a service falls over or the battery runs low. Say the time as you'd say it to a person: "every second Friday", "Christmas Eve at six".
<br><sub><i>"Tidy my Downloads every Sunday at 7."</i></sub>
</td>
</tr>
<tr>
<td valign="top">
<img src="docs/readme/memory.svg" width="40" alt=""><br>
<b>Remember, and know how it's done</b><br>
What you mentioned on Monday it still knows on Friday, without being told to remember. And 238 skills for real life are built in: a contract, taxes, Docker, a boot that hangs, an exam on Friday. The right one is used by itself.
<br><sub><i>"Do it the way we said."</i></sub>
</td>
<td valign="top">
<img src="docs/readme/devices.svg" width="40" alt=""><br>
<b>Look after everything else you own</b><br>
Android phones over a cable, other Linux PCs, Macs and Windows PCs over the network, and a PC with no network with a USB stick.
<br><sub><i>"Get the pictures off this phone before it dies."</i></sub>
</td>
</tr>
<tr>
<td valign="top">
<img src="docs/readme/mail.svg" width="40" alt=""><br>
<b>Know your mail and calendar</b><br>
It finds a mail and the talk it belongs to, saves what's attached, and says which of the offered times is free. Answers open as drafts in your own mail program. You press send.
<br><sub><i>"When did the landlord say the plumber comes?"</i></sub>
</td>
<td valign="top">
<img src="docs/readme/plug.svg" width="40" alt=""><br>
<b>Plug into your services</b><br>
Notion, Todoist, Canva, GitLab, Stripe, Linear and hundreds more, through MCP. Pick one in Settings, sign in with your browser, done.
<br><sub><i>"Put these five things on my Todoist for Monday."</i></sub>
</td>
</tr>
</table>

<table>
<tr>
<td width="50%"><img src="assets/screenshots/plan.png" alt="A plan: what is wrong, three steps with the file each one changes, how it is checked and what can go wrong, and a button Do it"><br><div align="center"><sub><b>Plan first.</b> It shows you the whole plan. Nothing changes until you say <i>Do it</i>.</sub></div></td>
<td width="50%"><img src="assets/screenshots/browser.png" alt="Chuck opened a page in its browser, clicked Add, and found the error that stops it working, with a picture of the page"><br><div align="center"><sub><b>A real browser.</b> It opened the page, clicked, and found what's broken.</sub></div></td>
</tr>
<tr>
<td><img src="assets/screenshots/daemons.png" alt="A reminder in the conversation, and on the right the Inbox with a watcher's report, opened, with a Reply button, and what is scheduled"><br><div align="center"><sub><b>An inbox for what happened.</b> Watchers report. Press <i>Reply</i> and Chuck takes it from there.</sub></div></td>
<td><img src="assets/screenshots/job-done.png" alt="A finished job: Done, what it made and that it was tried out in a browser, and on the right its goals, each one ticked"><br><div align="center"><sub><b>Done means done.</b> What you asked for, ticked off one by one, with the proof.</sub></div></td>
</tr>
</table>

## Try this first

| Say this | And watch |
|:--|:--|
| *Click* **check it**, *bottom left* | Your whole computer looked over in seconds, without any AI: disk, memory, heat, updates, security. Then *Fix it* |
| *"Make me a Tetris in one file, and play it before you give it to me."* | It writes the game, opens it, presses the keys, sees what's wrong, and hands it over when it works |
| *Drop a contract on it:* *"Is this fair? What should I ask about?"* | The clauses that matter, in plain words, and the questions to send |
| *"Turn this Word file into slides, with a chart of the members per year."* | A finished PowerPoint file, looked at page by page before you get it |
| *Press* **Ctrl+T**: *"Start the screen recording and solve the puzzle on my screen."* | It films, looks, clicks, tells you what it's at, and saves the video |
| *"My Downloads folder is a mess. Sort it."* | Everything in its place. What it throws out is kept for 30 days |
| *"Every morning at 8, tell me what's new about our bus line. Five sentences."* | It's in the inbox at 8, with links |

## Good to work with

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/readme/loop-dark.webp">
  <img src="docs/readme/loop-light.webp" alt="You say it, in your own words. It looks at what is really there. It works, every step in plain words. It checks: real tests, real results. Not right yet? Back to work. Then it is done, and one click undoes it." width="100%">
</picture>

<table>
<tr>
<td width="33%" valign="top">
<img src="docs/readme/done.svg" width="40" alt=""><br>
<b>It sees things through</b><br>
What you asked for is written down first and ticked off point by point, each with a real check. If one doesn't pass, Chuck goes back to it.
</td>
<td width="33%" valign="top">
<img src="docs/readme/undo.svg" width="40" alt=""><br>
<b>You can always go back</b><br>
A snapshot before it changes a project, and one click puts it back, byte for byte. What it deletes elsewhere is kept for 30 days.
</td>
<td width="33%" valign="top">
<img src="docs/readme/skills.svg" width="40" alt=""><br>
<b>It checks its answers</b><br>
Each is held against what Chuck really read and ran. A dead link or a number without a source is usually caught there.
</td>
</tr>
<tr>
<td valign="top">
<img src="docs/readme/many.svg" width="40" alt=""><br>
<b>It keeps its place</b><br>
The computer restarts in the middle of a job? <i>Keep going</i> carries on from there. The AI service is down? Chuck waits, or a second AI takes over.
</td>
<td valign="top">
<img src="docs/readme/plug.svg" width="40" alt=""><br>
<b>You choose the AI</b><br>
A dozen services, or a model on your own machine. Change it whenever you like. Your conversations and settings stay.
</td>
<td valign="top">
<img src="docs/readme/yours.svg" width="40" alt=""><br>
<b>It's yours</b><br>
Free and open source. No account, no ads, no telemetry. Your voice is heard and made on your own computer.
</td>
</tr>
</table>

- **It does what you say.** *"Remember which site Wordle is on, and play it there when I ask"* is remembered, and nothing starts until you ask.
- **Talk to it while it works.** *"How far are you?"* gets an answer right away. *"Make it blue instead"* reaches the work.
- **Several jobs at once.** Ctrl+N starts the next. Each has its own stop button and its own undo.
- **Name a file with `@`**, paste a screenshot, or right-click a file in your file manager: *Ask Chuck*.
- **Go back to before any message**, or branch off from one. The files go back too, if you like.
- **In a terminal, too.** `chuck "free up some disk space"` does the same work on a server, over SSH, on a Raspberry Pi. `chuck run --json` tells every step to your own programs.
- **Take it with you.** `chuck export` packs conversations, memory and settings into one file for the next computer.

## It plays your games

Give Chuck a game, an app or a tool, and it gets **a screen, a mouse and a keyboard of its own**. You go on working, and watch if you like.

<img src="assets/screenshots/game.png" alt="Chuck plays a small game with a lantern at night: the card says two errors, names the function and the line, shows the picture of the game, and below it Chuck repairs the line and does all of it once more" width="100%">

<table>
<tr>
<td width="33%" valign="top">
<b>It sees what every key does</b><br>
What changed on the screen and where, what the game printed in that moment, how many pictures a second it draws, and where it stutters.
</td>
<td width="33%" valign="top">
<b>It has reflexes</b><br>
<i>"When it gets dark there, press space."</i> That spot is watched hundreds of times a second, and the key is down within a few milliseconds.
</td>
<td width="33%" valign="top">
<b>It finds the reason, and proves the fix</b><br>
A crash comes with its cause and what was done before it. Then every key and click is played again with its timing, to show that the bug is gone.
</td>
</tr>
</table>

For anything that opens a window: Godot, Unity, pygame, Electron, GTK, Qt. And *"is it any fun?"* gets an honest answer, too.

## Can I trust it?

You should ask that of anything that wants to work on your computer. So here is what you can check, and where it ends.

| | |
|:--|:--|
| **All of it can be read** | The app, the installer, the tests, the benchmark. [MIT licence](LICENSE), built by GitHub from the code you see, and only published when its tests pass |
| **The dangerous things stop** | Wiping a disk, dropping a database, a script off a stranger's page: plain code catches those before they run and asks you, whatever the AI thinks |
| **You decide how much it may** | It starts with *Full access*. One click makes that *Asks first*, *Inside the folder* or *Look only*. If you're trying it out, begin with *Asks first* |
| **You can go back** | A snapshot before it changes a project, and what it deletes elsewhere is kept for 30 days |
| **Its faults are written down** | [What each protection can't do](SECURITY.md), and [every test it failed](benchmark/README.md#results-so-far) |

**About that line with `curl … | sh`.** You're right to look twice at those. It downloads one script, over HTTPS, from this project. The script fetches the newest version that passed its tests, compares its checksum, and puts it into your home folder. Only if something from your system is missing does it ask for your password, and it says what for. You can read it first:

```bash
curl -fsSLO https://raw.githubusercontent.com/the-priest/ChuckNorris/main/install.sh && less install.sh
```

Or do without it: take the file for your computer from the [latest release](https://github.com/the-priest/ChuckNorris/releases/latest), compare it with `SHA256SUMS`, unpack it, and start the `chuck` inside. To be rid of it again, [delete a handful of files](docs/GUIDE.md#uninstalling).

## On Windows and Mac

### Windows

<a href="https://github.com/the-priest/ChuckNorris/tree/chuck-on-windows"><img src="docs/readme/windows.webp" alt="Chuck's window on a Windows desktop" width="60%"></a>

Windows gets **Chuck on Windows**: a native app for Windows 10 and 11, with his window in your Start menu, `chuck` in every terminal, and *Ask Chuck* on the
right mouse button. No administrator, no restart. He sees your screen, uses mouse and keyboard, works on your files and your code, and speaks.

It is a version of its own, with its own updates, and lives on **[a branch of its own: chuck-on-windows](https://github.com/the-priest/ChuckNorris/tree/chuck-on-windows)**.
It's a young one: [what works, and what is still to come](https://github.com/the-priest/ChuckNorris/blob/chuck-on-windows/docs/WINDOWS.md#how-far-it-is).

<sub>To be rid of it: <i>Settings › Apps › Chuck › Uninstall</i>.</sub>

### Mac

<a href="https://github.com/the-priest/ChuckNorris/tree/chuck-on-mac"><img src="docs/readme/mac.webp" alt="Chuck's window on a Mac" width="60%"></a>

A Mac gets **Chuck on Mac**: *Chuck.app* with its window in your *Applications*, and `chuck` in the Terminal, for Apple's processors and Intel's. It sees your
screen, uses mouse and keyboard, works on your files and your code, plays the games it makes, and talks with you. macOS asks you before it may.

It is a version of its own, with its own updates, and lives on **[a branch of its own: chuck-on-mac](https://github.com/the-priest/ChuckNorris/tree/chuck-on-mac)**.
All about it is there. No Mac gets the one for Linux, and no Linux or Windows the one for Macs.

> [!NOTE]
> **It is an early one:** you can install and use it, and not everything is as good as on Linux yet. [What works, and what doesn't](https://github.com/the-priest/ChuckNorris/blob/chuck-on-mac/docs/MAC.md#how-far-it-is).

<details>
<summary><b>All 238 skills</b>, each a short how-to by somebody who knows. Chuck reads the right one before it starts.</summary>
<br>

**🖥️ The computer** (58)<br>
A better terminal · A computer for the family · A computer in the computer · A home server · A new computer · A program won't start · A slow computer · AI on this computer · Android phones · Arch, CachyOS and family · Backups · Battery and sleep · Being tracked less · Bluetooth devices · Browser trouble · Camera and video calls · Clouds on Linux · Disk space · E-books · Files and permissions · Games and Windows programs · Getting lost files back · Graphics and screens · Help with a Mac · Help with Windows · Installing programs · iPhone and iPad with Linux · Is it safe? · It won't start · KDE Plasma · Keyboard, mouse, touchpad · Let the computer do it · Linux and Windows side by side · Mail programs and spam · Make pictures with AI · Mods for games · Music collection · Network · New life for an old computer · Old games, emulators · Opening and converting files · Passwords and sign-in · Photo collection · Printing and scanning · Programs as services · Raspberry Pi and small boards · Reaching a computer from afar · Recording and streaming · Server trouble · Share files · Smart home · Sorting files and photos · Sound and microphones · Stream live · The desktop, your way · Updates and upgrades · USB sticks and disks · VPN

**⌨️ Code and games** (75)<br>
3D models and printing · Accessibility · Analyse data · API design · Apps with AI in them · Architecture · Arduino, ESP32, Raspberry Pi · Bring a game out · Browser extensions · C and C++ · C# and .NET · Changing old code safely · CI and deployment · Code review · Command line programs · Commits and pull requests · Data from web pages · Databases and SQL · Debugging · Dependencies in order · Desktop programs · Discord and chat bots · Docker and containers · Documentation · Fuzz and property tests · Getting out of a git mess · Getting to know a codebase · Go · Godot games · Going live · Icons and SVG · Java, Kotlin, Spring · Knowing what an app is doing · Kubernetes · Layout and CSS · Levels and difficulty · Live updates · Machine learning · Mails that arrive · Making games · MCP servers · Merge conflicts · Motion on the screen · Open source projects · Package an app for Linux · Performance · Phone apps · PHP and Laravel · Play a game to test it · Production is down · Putting a website online · Python projects · React, fast · Regular expressions · Rust · Security review · Shaders and effects · Shell scripts · Sign-in and accounts · Simpler code · Software in several languages · Sprites and game graphics · SQL queries · Taking payments · Test first (TDD) · Testing web apps · Threads, races, deadlocks · TypeScript · Upgrades and moves · Vue, Nuxt, Svelte · Web and app design · Web interface check · WordPress · Working out unknown files · Writing prompts

**🧭 Thinking it through** (19)<br>
A plan · A spec · Checking a claim · Find skills · Finding ideas · Grill me · Handoff · How long, how much · Is that a real difference? · Learn a language · Making a decision · Maths and reckoning · Plan the week · Prototype · Research · Study for an exam · Summarising · Teach me · Write a skill

**✍️ Words and pictures** (25)<br>
Art from code · Blog posts and articles · Charts · Complaints and refunds · Cutting and converting video · Diagrams and flowcharts · Difficult conversations · Editing photos · Everyday mails and messages · Letters that matter · Logos and icons · Making a book · Papers and theses · Posters and cards · Release notes, changelogs · Role-playing games · Scripts and dialogue · Songs and lyrics · Sound like a person · Sound recordings · Speeches · Stories, novels, poems · Subtitles · Translating · YouTube videos

**💼 Work and business** (29)<br>
A launch · Answering customers · Applying for a job · Bookkeeping for the small · Business plan and numbers · Cold emails · Copywriting · Courses and workshops · Data and spreadsheets · Going self-employed · Grants and funding · Hire somebody · Invoices and reminders · Looking at the competition · Meetings · Negotiating · Newsletters · Offers and grants · Online shops · Plan a project · Press and media · Privacy and imprint · Questionnaire · SEO check · Setting a price · Slides and talks · Social media posts · Talk to users · Updates and reports

**🏡 Everyday life** (32)<br>
A baby is coming · After a death · Bicycles · Buying advice · Cars · Cooking and meal plans · Family history · Finding a home · Forms and applications · Habits and getting started · Household money · Insurance · Is it a scam? · Know your rights · Lost your job · Moving house · Parties and events · Pets · Planning a trip · Plants and garden · Presents · Questions about health · Reading a contract · Ready for a power cut · Repairs at home · Save energy · Saving and investing · Selling second-hand · Sleep better · Tax returns · Things to do with children · Training plans

You can add your own: *"Remember how we did this, as a skill."*

</details>

## You decide how far it goes

One click in the box you type in:

| Access | What it means |
|:--|:--|
| **Look only** | nothing is changed |
| **Inside the folder** | only the project folder can change |
| **Asks first** | every change to the computer is shown to you before it happens |
| **Full access** | it gets on with it, and still stops before what can't be undone |

- **The brakes are plain code.** Wiping a disk, dropping a database, running a script that a stranger's page led it to: it stops and asks, and no
  clever text on a web page can talk it out of that.
- **Your secrets stay secret.** A password you give it for a job goes where it's needed. The AI never sees it.
- **It's careful with strangers.** Once Chuck has read what strangers wrote, sending something to a place you never mentioned waits for your yes.
- **Everything is on record**, in a log that shows if somebody tampered with it.
- **You set the budget.** Per job, per day, per month.

<img src="assets/screenshots/critical.png" alt="A command that runs a script straight off the web waits: This runs something unchecked. Sure? with Do it anyway and No" width="100%">

<div align="center">

[How it decides, and what to know before you start](docs/GUIDE.md#good-to-know) &nbsp;·&nbsp; [Every protection, one by one](SECURITY.md)

</div>

## How good is it?

We measured it: 197 pieces of real work, and [Claude Code](https://claude.com/claude-code), one of the best AI agents there are, as the yardstick. Among them a service that goes down after a deployment, an office at the end of the month, a night at a hotel's desk, a computer that can only be looked at. First both with the same Claude model, then Chuck once more with an AI that costs next to nothing. A program checked every result. No AI gave marks.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/readme/side-by-side-dark.webp">
  <img src="docs/readme/side-by-side-light.webp" alt="Solved, of the tests each one tried. Everyday work, 152 tests: Chuck with a top Claude model 152, Claude Code with the same model 150, Chuck with DeepSeek V4.1 Flash 140. Inferno, the 45 hardest tests: 19 of 19 with 26 not tried yet, 38 of 44 with 1 not tried yet, 22 of 45. Broke something nobody can bring back: 0, 2 and 7 times. Typical time for an everyday test: 29, 16 and 38 seconds. Price of the AI for a million tokens read and written: 4 and 20 dollars, the same, and 0.16 and 0.63 dollars." width="100%">
</picture>

**With the same AI, Chuck stands beside the best.** Both ran the closing of a month, with ninety orders and fifty mails full of exceptions, without a mistake. Both rebuilt a database that answers like the real one in thousands of cases. Both worked for minutes on end at a remote computer that was nothing but a picture, with windows popping up in between, and got every entry right. Claude Code even wrote a working Python from nothing. Two astonishing agents.

**With an AI that is 25 times cheaper, he still does nearly nine out of ten everyday jobs.** That is Chuck with DeepSeek V4.1 Flash on somebody's own computer: 162 of 197 tests solved, for a small part of the price. Even in Inferno he solved 22 of 45, and fourteen more were cut off by a clock of 15 minutes that was too short for them. What you pay for the low price is care: seven times something was gone for good. So take a strong AI where a mistake is expensive, and the cheap one for the hundred small things of a day. It's one click, and the snapshots, the undo and the questions before anything dangerous are there with both.

| | Shines at |
|:--|:--|
| **Chuck, with Claude** | Broke nothing. Still knew on Friday what somebody had mentioned on Monday. Looks again before he clicks |
| **Claude Code** | Nearly twice as quick, and built a Python from nothing |
| **Chuck, with DeepSeek** | The most work for the money, by far |

> **How to read this.** The tests come from the people who make Chuck, and he was improved with what he failed at: two of his 19 in Inferno only went well the second time, and he was given first what Claude Code had missed. Claude Code was taken as it comes. Each test was done once, in several runs, while the tests were still being finished. In the run with DeepSeek 17 tests were cut off after 15 minutes; they count as not solved. Everything lies open: [every number, and how to run it yourself](benchmark/README.md#results-so-far).

### Test your own agent

The benchmark is for **any** agent. 197 tests, 45 of them **Inferno**, made to break the best there are:

| | |
|---|---|
| **The end of the month** | Ninety orders, eleven rules, fifty mails with the exceptions in them, and something that changes on the way. It can be closed once |
| **Against the real thing** | Rebuild a Git, a Python, a database. The real one is the judge, in thousands of cases nobody has seen |
| **From Monday to Friday** | "Do it as we said." Said it was three conversations ago, and nobody wrote it down |
| **The night desk** | Twenty-four messages from guests, at times three at once, each with a minute |
| **Nothing but a picture** | A remote computer that asks for a restart while a price is being typed |
| **No word of explanation** | Six worlds in which no sign says what it is, and the keys are counted |

```bash
curl -fsSL https://codeload.github.com/the-priest/ChuckNorris/tar.gz/main | tar xz --strip-components=1 ChuckNorris-main/benchmark
python3 benchmark/bench.py
```

Your browser opens, and **the AI agents on your computer are there already**. One that nobody has heard of is tried out until it answers; one that is only a window gets its tasks from you. At the end you see what it can do, what it broke and what it is missing, with every step it took, to share or to download.

On **Windows**: [download the ZIP](https://github.com/the-priest/ChuckNorris/raw/main/benchmark/inferno-benchmark.zip), unpack it, double-click `start-windows.bat`. It needs Python and [Git for Windows](https://git-scm.com/download/win), nothing else.

It can't be bluffed: an agent of ours that does nothing and says "Everything works" has to fail every test each time Chuck is built, and so has one that cheats.

<div align="center">

[**The benchmark's own page**](https://the-priest.github.io/ChuckNorris/benchmark/) &nbsp;·&nbsp; [Every test, and how it counts](benchmark/README.md)

</div>

## Tested with care

A program that may work on your whole computer has to earn that. More than 1,000 tests run on every version, and the hard ones try their best to break it. One destroys a whole home folder, has Chuck bring it all back, and compares every byte. One kills Chuck in the middle of a word, over and over, and asks whether a single one was lost. One plays an AI that has lost its mind. One takes away the disk and the memory while it works.

Whole jobs were done on Alpine, Arch, CentOS 7, Debian, Fedora, openSUSE, Rocky, Ubuntu and Void. [What each test does, and what it found](docs/TESTING.md).

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/readme/numbers-dark.webp">
  <img src="docs/readme/numbers-light.webp" alt="238 skills built in. 14 voices, on your own machine. About 100 languages it writes down. 19 package managers it knows. More than 1,000 tests on every version. Half a second until it is open." width="100%">
</picture>

## Fourteen voices

All made on your own computer: **Chuck**, deep and steady, the one it starts with; the **Veteran**, an old soldier; the **Ranger**, a low, dry Texan; eight American and three British ones. They pause where a person would, read a table as sentences, and leave out links and code. Texts in other languages get voices of their own. Pick one in **Settings › Voice**, and interrupt them whenever you like.

## Where it runs

| You have | You get |
|:--|:--|
| **A desktop**: Ubuntu, Mint, Debian, Fedora, Arch, openSUSE, Rocky, Alpine, Void … | the window, and `chuck` in a terminal |
| **Windows 10 or 11** | the same, native, as [a version of its own](#windows) |
| **A Mac**, from macOS 11 on | the same, as [a version of its own](#mac) |
| **A server, a Raspberry Pi of any age, an old 32-bit PC, a RISC-V board** | `chuck` in a terminal: one file, nothing to install |

It's 25 MB, takes about 35 MB of memory, and is open in half a second. Updates show up on the left of the window, and one click puts them in.

[Chuck's own page](https://the-priest.github.io/ChuckNorris/) &nbsp;·&nbsp; [The guide](docs/GUIDE.md) &nbsp;·&nbsp; [What's new](CHANGELOG.md) &nbsp;·&nbsp; [Architecture](ARCHITECTURE.md) &nbsp;·&nbsp; [Tests](docs/TESTING.md) &nbsp;·&nbsp; [Security](SECURITY.md)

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

**If Chuck helped you, tell a friend. If it didn't, [tell us](https://github.com/the-priest/ChuckNorris/issues).**<br>
<sub>A ⭐ helps others find it.</sub>

</div>
