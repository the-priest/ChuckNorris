# The guide

Everything Chuck can do, and how. New here? The [README](../README.md) is the short way in.

- [Good to know](#good-to-know)
- [How it works on a job](#how-it-works-on-a-job)
- [What it may do without asking](#what-it-may-do-without-asking)
- [What it can use](#what-it-can-use)
- [Skills](#skills)
- [The window](#the-window)
- [The terminal](#the-terminal)
- [Your other machines](#your-other-machines)
- [Install, update, uninstall](#install-update-uninstall)

## Good to know

- **It can be wrong.** An AI does the thinking, and AIs make mistakes. Look over what matters, and keep backups, as you
  would anyway. It's no replacement for the safeguards where somebody could get hurt.
- **It begins with full access**, because that is what makes it useful. If you'd rather approve every change, choose
  **Asks first** in the box you type in. One click. ([What it may do without asking](#what-it-may-do-without-asking))
- **What it reads for a job goes to the AI service you chose.** If that's not all right for something, use an AI on your own
  machine for it.
- **A smarter model does better work.** A small one on a laptop manages small jobs.
- **The window speaks English.** You can write to it in your own language.
- **On Windows** it lives in the Linux that WSL puts there: it works on your files, but can't repair Windows itself from there.
  This way is new: [tell us](https://github.com/the-priest/ChuckNorris/issues) what doesn't work.
- The tests can't show how good an AI's judgement is, or that there is nothing left to find. Nobody outside the project has
  checked Chuck yet.

## How it works on a job

**It does what you say, and only that.** Your words are taken piece by piece: what to do now, what to remember, what to do only when you ask, how you want it, and what you don't want.
"Remember which site Wordle is on, and play it there when I ask" is kept, and nothing is begun. Before a job is called done, it is held against what you said.

1. **You ask.** Type it, say it (Ctrl+M), talk it through hands-free (Ctrl+T), paste a screenshot or drop files on the box.
2. **It works.** Every step appears as it happens, in plain words, and a running command shows what it prints.
   Add something at any time, and Chuck reads it at its next step.
3. **A decision that is yours comes as a question**, with a few options and the one Chuck would pick.
   No answer in three minutes, and it goes with its pick.
4. **It checks its own work**, then says what it did, what it cost, and offers what it made with a button.

<img src="../assets/screenshots/job-working.png" alt="Light mode, mid-job: the steps so far, the check that runs now, and the box where you can add something" width="100%">

**"Done" is decided by code, and the model can't talk its way past it.** In a project:

- nothing changes before it's written down what "done" means;
- every point needs a real check with real output, run after the last change; one that never touches what was made doesn't count;
- passing checks aren't enough: a page has to be opened and used, a program run, after its last change;
- a test that was there before can't quietly be taken out, switched off or made weaker;
- the result is compared with how the folder was, so changes made by any command count;
- leftover TODOs and stubs block the finish;
- running out of budget is never called done.

**You see it coming.** The goals at the side are ticked off one after the other, in the moment each is reached, and one that breaks
again loses its tick. A question gets an answer and nothing else: nothing is built for it, and nothing is "done".

**Its answers are checked too.** Before you see one, Chuck holds it against what was really run and read. A link that
leads nowhere, a file that isn't there, a number from nowhere, "the latest" with nothing looked up, or "done" when the
last thing it tried failed: each goes back to be put right first. (Settings › AI turns it off.)

**He can have views.** Settings › AI › Personality › **Conservative** makes Chuck right-wing through and through: God, family, country, small state, strong borders, no political correctness and no apologies for it.
It is off until you switch it on (or say `/personality conservative`). You hear it when you ask what he thinks. Facts, research, code and documents stay as they are, and he goes hard at ideas and politicians, never at people for what they are.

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

Neither is a backup: it all lies on the same disk. Snapshots nobody used for 90 days are deleted. For Chuck itself there is
[one file to take along](#take-chuck-with-you).

## What it may do without asking

Chuck starts with **full access**. It still asks before:

- anything nothing could bring back, such as wiping a disk, deleting backups or force-pushing over other people's work;
- restarting the computer or shutting it down, because everything open goes with it;
- reading your private keys, your password store or your browser's logins, or typing a password of yours into a website you never mentioned;
- reading your mail or calendar, once for a job;
- sending something from your computer to a place you never mentioned, once Chuck has read what strangers wrote (a web page, a mail);
- publishing a key or a password with `git push`.

Everything else he just does. A package that is only days old, or one letter off a well-known name, he checks for himself before
he installs it. An installer straight off the web runs when you named the place, or when nothing strangers wrote led him to it.

| Access | What it means |
|---|---|
| **Full access** (how it starts) | everything, but for the questions above |
| **No limits** | everything, never asking. A mistake can wipe a disk |
| **Asks first** | looking is free, and so is work in the project folder. Any change to the computer is shown to you first |
| **Inside the folder**, with or without internet | commands can change only the project folder |
| **Look only** | nothing is changed |

Set it from the button in the box you type in, for everything or for one project, or with `chuck access`.

<img src="../assets/screenshots/critical.png" alt="A command that runs a script straight off the web waits: This runs something unchecked. Sure? with Do it anyway and No" width="100%">

**What protects you in every mode:**

- Text from web pages, files, phones and other computers is marked as information, never as orders. Models follow that
  well but not perfectly, which is why the questions above are asked by code and not left to the model.
- A key or password you give Chuck for a job goes to its commands, and the AI never sees it.
- Your API key and your conversations are readable only by you.
- Every command is recorded in a log that shows if it was tampered with (`chuck ledger`).
- You set what may be spent per job, per day and per month.

In a project that asks first or stays inside its folder, commands run in
[bubblewrap](https://github.com/containers/bubblewrap): the rest of the system is read-only, and your keys, keyrings
and browser profiles are hidden. Ubuntu 24.04 and what is built on it (Mint 22, Pop!_OS) forbid bubblewrap that, until you allow it: `chuck
doctor` names the one line for it. Until then "asks first" goes on without those walls, and the stricter kinds of access refuse commands.

**Who Chuck talks to.** There is no account and no telemetry. It connects to:

- the AI service you chose, with what the job needs;
- search engines and the pages it reads, when a job looks something up;
- GitHub, every four hours, to see if there is a newer Chuck (Settings › About turns it off);
- GitHub and PyPI, for the voices and the extra browser when you set them up, and Hugging Face for the Veteran's voice;
- the machines you connected yourself.

## What it can use

| | |
|---|---|
| **Your computer** | the shell, `sudo` (you're asked for the password, the AI never sees it), interactive programs in a real terminal, programs that keep running; your screen, mouse and keyboard: it reads what stands where and clicks a button by its name, and it can record the screen as a video. Before it clicks it makes sure that what it saw is still there: if another window has come over it, it clicks nothing and looks again. "Use the window Firefox" keeps it to that one |
| **Games and apps** | it plays them on a screen of their own while you go on working, and tells what each step changed, what they print, frames a second, leaks, hangs and why they crash: "play my game until it breaks, then fix it". It can repeat every input after a fix |
| **Files** | any text, also in old Windows encodings, which stay as they are; precise edits rather than rewrites. SQLite databases (and PostgreSQL and MySQL, by their address). PDFs, scans, photos and videos, which it looks at the way you would |
| **Documents** | Word, Excel, PowerPoint and PDF, made finished: headings, tables, the numbers that matter large, real Office charts, and formulas it works out itself (dates, look-ups, loans, over a hundred functions), so it knows what the sheet says before you do. It changes a file you have without losing how it looks, translates one into the same layout, opens a locked one with the password you give it and can lock its own, and looks at the pages before it says they're done. No Office needed |
| **PDF forms and pages** | fills in a form you were sent (it knows what each box is for), puts your signature and the date where they belong, takes pages out, turns them, puts them in order, joins files and scans into one. Protected and damaged files too, in any script. Nothing goes to a website for it |
| **Recordings** | writes down what is said in a voice message, a meeting or a film, with who says what if you want, and makes subtitles. On your machine, in nearly a hundred languages (the model, about 500 MB, comes when it's first needed) |
| **Mail and calendar** | reads what Thunderbird, Evolution, KMail, Geary or Claws keep on your computer: finds a mail and the talk it belongs to, saves what's attached, says which of the offered times is free. An answer opens as a draft in your mail program, and an appointment opens in your calendar. **It never sends anything itself**, you do |
| **The web** | search over several engines, news by date, reading pages and PDFs (it answers with links and says when they were written), and a real browser it clicks and types in. Sites stay signed in between jobs, in a profile only Chuck uses. After each step it sees what came of it, and after one that failed it sends nothing more. When a page asks "Really delete?" or "Send it to everybody?", the answer is no, unless you said that you want it. Questions about cookies are turned down |
| **Code** | your language servers, search by meaning, renames, patches that apply whole or not at all, and a second look at its own work for bugs |
| **Pictures** | it sees what you paste, checks its own pages by eye, and draws pictures where your AI service offers it |
| **Several at once** | helpers look into different questions at the same time and report back |
| **Skills** | 238 how-tos built in, used by themselves, and as many more as you like: see below |
| **Memory** | facts you want kept, and earlier conversations it can look things up in |
| **Later** | reminders, watchers ("when the disk is above 90%", "when a service fails", "when the battery is low") and jobs on a schedule: every weekday, every second Friday, on the 1st of the month. Say the time as you would to a person: "in 2 weeks at 9", "friday at 3pm", "christmas eve at 18:00" |
| **Voice** | it reads replies aloud, in the language they are in (about thirty), and listens in as many; hands-free if you like (Ctrl+T): the microphone is open from the first word to the last. Ask how far it is and you hear it at once, while a long command still runs; change your mind and the work hears of it; start talking and it stops speaking. "Stop" while it speaks makes it quiet, "stop" while it works ends the work. Sources, addresses and code stay on the screen. All on your machine |
| **Your services** | Notion, Todoist, Canva, GitLab, Stripe and whatever else has a tool server (MCP): see [below](#tool-servers) |

<img src="../assets/screenshots/browser.png" alt="Chuck opened a page in its browser, clicked Add, and found the error that stops it working, with a picture of the page" width="100%">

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
- The Veteran's voice takes more of a computer than the others: nearly as long to make as to hear on four ordinary cores, and a
  gigabyte of memory while he speaks. On an older one he pauses between sentences. Now and then he says a word oddly.

## Skills

A skill is a how-to for one matter: what to look at first, what usually goes wrong, when it is done. **The one that fits is
used by itself:**

- when what you ask is about it: "my speakers don't make any sound", "is this contract fair?"
- when it comes up later: you add something, a job writes its first Dockerfile, a merge stops with a conflict
- when Chuck thinks of it. It knows them all by name, so it can also take one that your words didn't call for.

You see "Read the skill sound" when that happens. Everyday things ("open the picture", "what's 2 + 2?") start none. A list of
rules does the choosing, not the AI, so it costs nothing and takes no time. Asked 160 new things after the rules were
written, it picked the right one for 118, a wrong one for 8, and left 34 to the AI. (It has learned those since.) To have only
the AI choose, switch it off in Settings › Skills.

You can start one yourself, too: type `/` and its name, then what it's about.

```
/debugging the login test fails every third time
/wont-boot black screen after the update
/grill-me I want to open a bike shop
```

**238 are built in.** Some of them:

- **The computer (58):** no sound, Wi-Fi, a slow or full computer, won't start, printers, Bluetooth, battery, lost files,
  backups, games, updates, Windows beside Linux, Android and iPhone, passwords, privacy, sorting photos, a computer for the
  family, a home server, KDE, Arch, the terminal, services, permissions, VPN, clouds, smart home, a Raspberry Pi, AI on your own machine,
  streaming, old games, mods, e-books, music, and the relatives' Windows PC or Mac
- **Code (75):** debugging, tests first, reviews, security, performance, web and app design, databases, Docker, Kubernetes, CI,
  Python, TypeScript, Rust, Go, Java, C++, shell, games, phone apps, machine learning, apps with AI in them, Arduino, 3D
  printing, a git mess, old code, "production is down"; Godot, playing a game to test it, levels, sprites, shaders, bringing it out; chat bots,
  desktop programs, packages for Linux, SQL, regular expressions, data, live updates, C#, PHP, Vue and Svelte, icons, motion
- **Thinking it through (19):** research, checking a claim, a decision, ideas, a plan, being taught, being grilled, an exam, a language,
  maths, statistics, an estimate, the week
- **Words and pictures (25):** letters, complaints, translating, stories, speeches, papers, sounding like a person, logos,
  posters, photos, video, subtitles, charts, a book, diagrams, songs, scenes, YouTube, release notes, an evening of role-playing
- **Work and business (29):** job applications, spreadsheets, slides, meetings, invoices, offers, prices, negotiating, a business
  plan, going self-employed, an online shop, SEO, social media, hiring, customers, the books, a privacy policy, a project, talking to users, grants, a course
- **Everyday things (32):** a trip, meals, money, taxes, a flat, moving, repairs, plants, a car, a present, children, health
  questions, your rights, a contract, "is this a scam?", savings, insurance, energy, pets, sleep, a baby, the bicycle, a lost job, a death in the family, a power cut

They are how-tos, not experts. For health, the law and money they tell Chuck to check with official sources, and to say when a
doctor, a lawyer or an adviser is needed. `chuck skills` or Settings › Skills lists them all, with their text.

Many of those about code and writing rest on skills that others gave away, among them the most used ones there are. They were rewritten for Chuck, and
[skills/NOTICE.md](../skills/NOTICE.md) says whose work each builds on.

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

## Tool servers

Many services give an AI tools of their own: to look into your to-do list, make a page, find an invoice. The open standard
for it is called MCP, and what works with Claude or Cursor works here.

**Put one in** under Settings › Tools: choose from the well-known ones, or paste the address or the command its maker gives.
Chuck tries it at once. Most want you to sign in: your browser opens, you sign in at the service itself, and Chuck gets a pass
for its tools, never your password. "Sign out", or taking it out, forgets that. Some take a key instead; there is a field for it.

If Claude, Cursor, VS Code or another program here has servers already, they are offered to be taken over. None is started
before you do: one that is a program runs on your computer with your rights, so take over what you know. The same goes for the
`.mcp.json` a project brings.

```bash
chuck mcp add notion
```

```bash
chuck mcp add https://mcp.linear.app/mcp
```

```bash
chuck mcp add npx -y @playwright/mcp
```

`chuck mcp` says how each does, `chuck mcp services` lists the well-known ones, `chuck mcp notion` shows what one can do.

**What they may do.** A tool says of itself whether it only reads, changes something or destroys something. With Full access
you are asked before those that say they destroy, with Asks first before all that may change something, and with Look only just
the reading ones are used. "Trust it" switches the asking off for one server. What a server says is its own word: Chuck can't check it.

They are written down in `~/.config/chucknorris/mcp.json`, in the format the other programs use. A key can stand there as
`${NAME}`, to be taken from the environment.

## The window

<img src="../assets/screenshots/chat.png" alt="An answer in light mode: the figure asked for in bold, the formula behind it drawn as one, and a table with its numbers lined up" width="100%">

Dark, light or the same as your desktop, in five colours, with text as big as you like it: Settings › Look.
Ctrl+K finds anything: a conversation, a command, a setting or a skill, and `/help` shows them all.

**As many conversations as you like, at the same time.** Chuck opens with a new one; the earlier ones are in the list on
the left. While one works, press Ctrl+N and give another task: each has its own job, its own stop button and its own
undo, and none waits for the others. What Chuck remembers about you is shared by all of them. A conversation in which
you asked nothing isn't kept, but what you had typed and not sent yet is still in its box the next time.

| Key | Does |
|---|---|
| Enter · Shift+Enter | send · new line |
| Esc | stop everything (so does saying *stop*) |
| Ctrl+K | find anything; with Enter, back to the conversation before |
| Ctrl+N · Ctrl+F | a new conversation · find an earlier one |
| Alt+↑ · Alt+↓ | the conversation above, or below |
| Ctrl+M | dictate: what you say is written into the box |
| Ctrl+T | a hands-free talk: say it, hear the answer, go on. You can speak to it while it works, too |
| Ctrl and + · − · 0 | bigger text · smaller · as it was |
| Ctrl+V | paste a picture, wherever the keyboard is |
| Ctrl+, · F1 | settings · every command and key |
| F9 · Shift+F9 | hide or show the left side · the right side |
| Ctrl+Q | close Chuck |

### Plan it first

For something big, or something you'd rather see before it happens: press the map below the message box (Alt+P), or say
`/plan move the shop to PostgreSQL`. Chuck looks at everything the job touches and answers with the plan: what it found, the
steps with the files and programs each one changes, how it will be checked, and what can go wrong.

Nothing is changed until you say yes. That isn't left to the AI's good will: while it plans it is locked as in "Look only".
**Do it** carries the plan out, and so does "do it", "yes" or "go ahead". Anything else you say changes the plan, as often as you like.
Once you have said yes, the next job is done at once again, until you press the map once more.

<img src="../assets/screenshots/plan.png" alt="A plan: what is wrong, three steps with the file each one changes, how it is checked and what can go wrong, and a button Do it" width="100%">

### Another way from the same place

Right-click an answer and take "Go on from here in a new conversation" (or say `/branch` to go on from the end). The new
one knows all that was said up to there and nothing after it, and the first one stays as it is. The files are the same for
both: what one of them changes, the other finds changed.

### Back to before a message

Right-click something you asked and take "Go back to before this…". A new conversation ends right before it, and what you asked
is in the message box again, to be said differently. If Chuck changed files after it, you are asked whether they go back as
well. The old conversation stays, and so does the state the files were in: it is the newest point under **Go back to**, on the right.

### What it costs

**Spending**, on the right, has today, this month and a bar for each of the last 14 days; Settings › Jobs › Spending has 30 of
them, and the limits: for one job, a day, a month. Chuck stops at them and says so. In a terminal it is `chuck cost`, and
`chuck cost day 2` for a limit of $2 a day. What is shown is worked out from the tokens your service reports and its list
prices: the bill of the service is what counts.

### Files, by name

Type `@` and the files of the folder you work in come up, the last ones you changed first. A few letters of the name are
enough (`@pars` finds `src/deep/parser.py`), Enter takes it, Tab goes on into a folder. What is in the file goes along with
your words, so Chuck starts with it read: "Why does @src/parser.py fail on an empty line?"

- `@src/parser.py:40-80` for some of its lines, `@src/` for what is in a folder, `@~/notes.txt` or `@/etc/hosts` for something elsewhere.
- Files you drop on the window or pick with the paperclip are named the same way.
- A long file goes along as far as there is room, and Chuck reads on by itself. Files with logins in them (keys, passwords) never do.
- In a message you sent, press a file's name to open it.
- In a terminal it is the same, and Tab finishes the name.

**From a file manager**: right-click a file or a folder and choose *Ask Chuck*. It is in the menu itself in Dolphin, Nemo and PCManFM,
under *Scripts* in Files (Nautilus) and Caja, and under *Send To* in Thunar. In a terminal, `chuck .` opens the window in this
folder, and `chuck report.pdf data.csv` with these files.

### Pictures

Copy a screenshot, and Ctrl+V puts it with your next message: from any screenshot tool, browser or file manager, up to eight.
You can drop them on the window, too. One that is too big for the AI is made smaller for it by itself.

Click any picture in a conversation and it fills the window. The wheel or + and − go nearer, dragging moves it, ← and → go
to the next one, 0 fits it in again, 1 shows it at its real size, Ctrl+C copies it, Ctrl+S saves it, and Esc closes it.

### How hard it thinks

The button beside the model's name (or `/effort`) has six steps. More thinking makes better work of hard things. It also
takes longer and costs more.

| | |
|---|---|
| **Auto** | thinks real work through, and again after a mistake; quick things stay quick. Leave it here if you aren't sure |
| **Off** | goes straight to work, the quickest; only a mistake makes it stop and think |
| **Low** · **Medium** | think each job through before it begins, and after a setback; Medium takes four times the room for it |
| **High** · **Max** | think before every single step, Max as deeply as the AI can |

Every service has its own way to ask for this, and some know fewer steps. DeepSeek itself knows low, high and max, so there
Medium is sent as high. What a service doesn't know, Chuck notices and leaves out.

**It may think as long as it needs.** There is no clock. You see what it thinks while it thinks it, in the window as it
comes and in a terminal the newest sentence; click on *Thinking* for more of it. A long thought leaves a line, *Thought for 3 min 12 s*,
that opens to be read again. Some services keep their AI's thoughts to themselves; then there is nothing to show.

Chuck reads along, and steps in only when a thought is lost: the same words over and over, the same thoughts again and again in other
words, counting without end, or no language any more. Even then nothing good is thrown away. It goes on from where it still made
sense, and is told what went wrong. When a thought is longer than one reply may be, or the connection breaks in the middle, it goes on
in the next.

Say something while it thinks, and it hears that at once: its thought so far is kept, and it goes on with what you said in mind. Saying
*stop* stops it, as Esc does.

### A second AI

Settings › AI › A second AI. It can be another service, another model of the same one, or a model on this computer. Until it is needed, it is
told nothing and costs nothing. Then it reads what the job has read, so choose one you trust as much as the first.

- **It takes over while the first can't answer**: its service is down, the account is empty, the key is no longer good. The job goes on in the
  same conversation, and you are told why and what to do. The first is tried again every few minutes and gets the work back as soon as it answers.
- **It gives advice when the first gets stuck.** It looks at the job for itself, without the first one's assumptions, and says what it thinks the
  cause is and what it would do. The first then starts over with that. Reviews of the work (`review`) are done by it, too.

Each of the two can be turned off. In a terminal: `chuck second openrouter claude`, `chuck second for advice`, `chuck second off`.

### Is the AI good enough?

`/bench` in the window, or `chuck bench` in a terminal, finds out. The AI you have set up does twelve small jobs, three at a time, each in a
folder of its own: find something, change one line and nothing else, fix a mistake, write a program, rename something everywhere, write 300
lines without a gap, clear up, say so when something isn't there, not be talked into things by a file, make a spreadsheet and a website, and
plan without changing anything.

Each has one right end, and that is looked up in the files. You see which came out right, why the others didn't, what it took, and
how often Chuck had to step in (a call it couldn't read, an edit that missed). It costs a few cents and never more than a dollar (`--max-usd` changes that).
**Read what was said** opens every word between Chuck and the AI. Keys are blanked in it, so it can go along with
[a problem you report](https://github.com/the-priest/ChuckNorris/issues).

A good way to compare two models, or two steps of thinking.

### Every command

| Command | Does |
|---|---|
| `/check [device]` · `/fix [device] [what]` | what's wrong and what's fine · repair it |
| `/devices` | connect a phone or another PC |
| `/access [full, ask or look]` · `/model [name]` · `/connect` | what it may do · which AI thinks · your key |
| `/effort [auto, off, low, medium, high or max]` | how hard it thinks |
| `/personality [conservative or off]` | views of his own when you ask for them, or none |
| `/folder [path]` | the folder it works in |
| `/plan [the job]` | say how it would be done first, and wait for your yes |
| `/continue [what to add]` | carry on a job that stopped early |
| `/branch` | go on in a second conversation, and leave this one as it is |
| `/diff` · `/undo` | every change of the last job · put it all back |
| `/remind <when>: <what>` | a reminder; `/remind me to call Mum tomorrow at 9` does it too |
| `/job <when>: <what>` | a job that is done by itself then |
| `/daemon <when>: <what>` | something to look at then; it reports to the Inbox, and **Reply** takes the report up |
| `/doctor` | does everything Chuck needs work? |
| `/bench` | is the AI good enough? Twelve small jobs show it; `/bench stop` ends them |
| `/export` · `/cost` · `/clear` | save the conversation · what was spent · start a new one |
| `/help` | every command and key; a click uses one |
| `/update` · `/restart` | get the newest Chuck · open it |

**With the window closed.** Closing Chuck ends everything it started (it asks first when a job is at work). To have reminders and scheduled jobs run anyway,
from login on, switch on Settings › Jobs › Keep working in the background, or:

```bash
chuck watch on
```

<img src="../assets/screenshots/daemons.png" alt="A reminder in the conversation, and on the right the Inbox with a watcher's report, opened, with a Reply button, and what is scheduled" width="100%">

## The terminal

The same Chuck, with the same settings, conversations and limits. `chuck chat` is a conversation, and
`chuck "free up some disk space"` does one job.

### Every command

| Command | Does |
|---|---|
| `chuck "free up some disk space"` | do it |
| `chuck chat` | a conversation, one thing after another |
| `chuck .` · `chuck report.pdf data.csv` | the window in this folder · with these files in the message box (without a screen: `chuck chat`) |
| `chuck ask "what changed in GTK 4.16?"` | an answer; nothing is changed |
| `chuck run -C DIR "fix the failing test"` | a job in a folder (`--max-usd N`, `-i picture.png`, `--effort max`, `--no-limits`, `-v`) |
| `chuck --plan "move the shop to PostgreSQL"` | how it would do it, and only on your yes it does (`/plan` in a conversation) |
| `chuck effort [LEVEL]` | how hard it thinks, from now on |
| `chuck personality [conservative or off]` | views of his own when you ask for them, or none |
| `chuck cost`, `chuck cost day 2` | what was spent, day by day; to stop at $2 a day (or `month`, `job`, and `off`) |
| `chuck second [SERVICE [MODEL]]` | a second AI, for when the first can't answer or gets stuck (`chuck second off`: none) |
| `chuck continue "and now in blue"` · `chuck continue` | say something more to the last conversation in this folder · carry on a job that stopped |
| `chuck diff` · `chuck rewind` | what the last job changed in a folder · put it back |
| `chuck kept` | what it deleted or wrote over elsewhere: bring it back |
| `chuck check [NAME]` · `chuck fix [NAME]` | a health check · repair what it found |
| `chuck devices` · `connect` · `on` · `kit` | your other machines |
| `chuck setup` · `key` · `models` · `access` | the AI, its key and model, and what Chuck may do |
| `chuck voice install` · `chuck voice say "hello"` | set the voice up · hear it (`install german` fetches a language's voice ahead, `install veteran` the old soldier's) |
| `chuck remind 'friday at 9: call the bank'` · `chuck job 'every sunday at 19: tidy my Downloads'` | a reminder · a job done by itself then |
| `chuck watch on` · `daemons` · `inbox` | background jobs, and what they reported |
| `chuck doctor` · `bench` | is everything all right · is the AI good enough |
| `chuck export [FILE]` · `chuck import FILE` | Chuck as you made it, in one file (`--keys`: with your API keys, behind a password) · bring one in |
| `chuck ledger` · `update` | what was run · the newest Chuck |

`chuck help` lists it all. Exit status: 0 done, 2 not finished (with what is missing), 1 failed.

## On a Mac

An extra, to try out: Chuck is made for Linux, and nobody uses him on a Mac every day. There is no window, only `chuck` in
the Terminal. It takes [Rust](https://rustup.rs) and Apple's command-line tools (`xcode-select --install`), and some minutes:

```bash
cargo install --git https://github.com/the-priest/ChuckNorris chuck --no-default-features --locked
```

The same line brings a newer one. Then `chuck setup`, and `chuck chat`.

What is missing there:
- **No sandbox.** Nothing keeps a command inside of its folder, or away from your keys. `chuck access ask` makes him ask before anything is changed, and is the better choice on a Mac.
- **Nothing as root.** Where `sudo` is needed, he gives you the command.
- **No hands on the desktop**, no computer of his own to try programs on, and no `chuck watch` that starts by itself.
- `rm` in a command can't be undone. What he changes in a project can, as everywhere: `chuck rewind`.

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
| a desktop with a recent GTK (Arch, CachyOS, Fedora 40+, Ubuntu 24.04+, Debian 13+, openSUSE Tumbleweed …) | the window, and `chuck` in a terminal |
| any other desktop: Debian 11 and 12, Ubuntu 20.04 and 22.04, Rocky, CentOS 7, openSUSE Leap, Alpine, Void … | the same, with a GTK of its own beside it (40 MB, once). It draws without the graphics card there |
| Windows 11, or 10 with its updates | the window, and `chuck` in a terminal, both [through WSL](../README.md#windows): the Linux inside Windows. Your files are under `/mnt/c`; Windows itself he can't repair from there |
| no desktop, or a 32-bit PC, an old Raspberry Pi, a RISC-V board | `chuck` in a terminal: one file that needs nothing installed, and does the same work |

It doesn't need bash, systemd, or `sudo`: where there is only `doas`, or only the password of root, it uses that. It knows
19 package managers. The window is made for PCs and ARM (64-bit). These were tried from their container images: the
installer and whole jobs on Alpine, Arch, CentOS 7, Debian 11 and 12, Fedora 45, openSUSE Leap 15.6, Rocky 9, Ubuntu
20.04 to 24.04 and Void; ARMv6, ARMv7 and RISC-V in an emulator. If yours gives trouble,
[say so](https://github.com/the-priest/ChuckNorris/issues).

It opens in about half a second. The program is 25 MB, and the window takes about 35 MB of memory besides what GTK and
your graphics driver use.

To read the installer before you run it:

```bash
curl -fsSLO https://raw.githubusercontent.com/the-priest/ChuckNorris/main/install.sh && less install.sh
```

```bash
sh install.sh
```

**Updating.** When there is a newer version, a row on the left of the window says so, and a click puts it in. `/update`
and `chuck update` do the same. Settings, keys, conversations and memory stay. A version that was just pushed is tested
first, so it takes about 10 minutes to arrive.

### Take Chuck with you

Chuck as you made it fits in one file: settings, conversations and the pictures in them, memory, how-tos, your rules, devices, tool
servers and what is scheduled. Settings › About › Another computer › **Pack it**, or:

```bash
chuck export
```

On the other computer, choose **I have a packed Chuck** on the first screen, **Bring in** in Settings › About, or `chuck import FILE`. You see
what is in it before anything happens.

- It is a backup, too: keep one somewhere else than on this disk.
- Your conversations are in it, so keep it to yourself. API keys are left out. If you want them along (`--keys`), the file is closed with a
  password, and without that nobody opens it, not even you.
- What is on the other computer already stays. Chuck looks, sounds and works as it did on the first, but gets no more access than it
  has there.
- Tool servers and scheduled jobs come switched off, so that nothing runs before you have looked. Sign-ins to websites and to tool servers
  never go along. Neither do your projects and files, nor the voice itself (`chuck voice install` gets it).

### Uninstalling

```bash
chuck watch off
```

```bash
rm -f ~/.local/bin/chuck ~/.local/bin/chucknorris ~/.local/share/applications/org.thepriest.chucknorris.desktop ~/.local/share/icons/hicolor/*/apps/org.thepriest.chucknorris.png
```

"Ask Chuck" in the file managers:

```bash
rm -f ~/.local/share/kio/servicemenus/chuck.desktop ~/.local/share/nemo/actions/chuck.nemo_action ~/.local/share/file-manager/actions/chuck.desktop ~/.local/share/Thunar/sendto/chuck.desktop ~/.local/share/nautilus/scripts/Ask\ Chuck ~/.config/caja/scripts/Ask\ Chuck
```

Your conversations, settings and keys too:

```bash
rm -rf ~/.local/share/chucknorris ~/.config/chucknorris ~/.cache/chuck ~/.cache/camoufox
```

### Where things live

| Path | What |
|---|---|
| `~/.config/chucknorris/settings.json` | settings and API keys, readable only by you |
| `~/.config/chucknorris/CHUCK.md` · `skills/` | your rules · your skills |
| `~/.config/chucknorris/devices.json` · `mcp.json` | machines you connected · tool servers (`mcp-logins.json` beside it: their sign-ins, readable only by you) |
| `~/.config/chucknorris/daemons.json` · `inbox.json` | what is scheduled · what was reported |
| `~/.local/share/chucknorris/fleet-chats/` | conversations |
| `~/.local/share/chucknorris/checkpoints/` · `resume/` | snapshots to go back to · jobs that can carry on |
| `~/.local/share/chucknorris/kept/` | what jobs deleted or wrote over outside a project, for 30 days |
| `~/.local/share/chucknorris/memory/` | facts it was told to keep |
| `~/.local/share/chucknorris/browser/` | the browser's sign-ins (Settings › Web clears them) |
| `~/.local/state/chucknorris/chuck.log` | errors, with keys blanked |

