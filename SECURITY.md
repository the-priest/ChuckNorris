# Security

Chuck gives an AI the use of your computer. This page says what stands between a mistake, or somebody's trick, and your
files, and where that ends.

## What stands in the way

| Danger | What Chuck does | Where it ends |
|---|---|---|
| The AI runs something that can't be undone | Code, not the AI, reads each command first, through `sudo`, `ssh`, `bash -c` and scripts. Wiping a disk, running a script off the web that strangers' text led to, dropping a database, deleting backups, force-pushing, removing what the system needs to start (its kernel, C library, package manager …), restarting the computer under your open programs and the like wait for your yes. | It reads commands, not minds: what a program does by itself, once started, it can't see. "No limits" never asks. |
| Files deleted or written over | In a project, Undo gives back every byte. Elsewhere they are kept for 30 days first. | It's on the same disk, so it's no backup. What a program deletes by itself, without a command Chuck can read, isn't kept. |
| A web page, mail or file that tells the AI what to do | Marked as information in everything the AI gets. Pages Chuck reads for research can't reach addresses in your own network. | Models follow the marking well, not always. |
| A trick that wants your files sent somewhere | Once a job has read what strangers wrote, a command, script, page, address or tool server that would send something from this computer to a place you never mentioned waits for your yes, with the place named. "Remember this" isn't kept when it would open a door in later jobs. | It reads commands and scripts, and a program can hide what it does. Places you mentioned aren't asked about, and "No limits" never asks. |
| A folder that has git start a program | A project's own `.git/config` can name programs that git starts by itself, even for `git status`. With full access Chuck does without that program and says so. With Asks first he shows which setting it is and what it starts, and does without it if you say no. Git LFS, pagers, editors and other usual ones ask nothing. | Hooks that run when you commit or push are the project's own and aren't asked about. A git that another program starts isn't seen. |
| A package that isn't what it seems | New packages from PyPI, npm, crates.io and RubyGems are looked up before they are installed. One that doesn't exist is refused. One that is days old, or a letter off a well-known name, isn't installed at once: Chuck has to look into it first, and with Asks first it waits for your yes. | It knows age and name, not what is inside. If the index can't be reached, nothing is said. What your project already lists isn't asked about. |
| A key that gets published | Commits are looked through for keys, passwords and files like `.env`, and a push that would publish one waits for your yes. | Keys are known by their form. A password that looks like a word isn't seen, unless you gave it to the job as a secret. |
| Your own edits written over | Chuck knows how each file stood when it last saw it. What you changed since is shown to the AI before it writes. | A command that changes files without naming them can still do it. In a project, Undo brings that back. |
| A skill somebody shares | Before you let one in, Chuck shows what is in it and warns of hidden characters, scripts straight off the web, keys sent away, and words that want something kept from you. With a grave warning only a person can let it in. A job always asks. Skills that come with a project advise and allow nothing. | The warnings know patterns. A clever text gets past them, so read what you let in. |
| A tool server (MCP) that means harm | None runs before you put it in, also not those a project or another program brings. What it says of its tools and what they give back is marked as information. A sign-in goes only to who the server's own papers name, over HTTPS, and its pass only to that server. | A tool says itself whether it only reads or destroys something: Chuck can't check that. One that is a program has your rights. |
| Your keys and passwords | Readable only by you. A secret you give to a job goes to its commands and is blanked in everything shown, stored or sent to the AI. | They are stored as text in your home folder: any program that runs as you can read them, as with `~/.ssh`. |
| Your password for `sudo` | You type it into Chuck, never into the chat. It stays in memory until the job ends, is never written down, and the AI never gets it. It goes to `sudo` itself as the command starts. When `sudo`, `doas` or `su` asks later on, it is typed into a terminal of the command's own, only while that program is asking, as root, and nobody else has that terminal open. | For the rest of that job, commands that need root get it without asking you for it again. A root command can do anything. |
| A command that should stay in the project | Commands run in [bubblewrap](https://github.com/containers/bubblewrap): the system read-only, your keys and browser profiles hidden, with or without internet. | Only if you choose that kind of access. Chuck starts with full access. |
| Somebody changes the record of what was done | Each entry of the log carries the hash of the one before (`chuck ledger`). | It shows tampering, it can't prevent it: who can write the file can write all of it anew. |
| A bad download | The installer and the updates come over HTTPS and must match their checksum. | Checksum and program come from the same place, GitHub, and there's no separate signature. |
| A packed Chuck (`chuck export`) that somebody made to harm you | It can't give Chuck more access or replace what is there. Tool servers come switched off, scheduled jobs paused, skills with a warning switched off, and you see what is in it first. | What it says about how to work is followed, as your own rules are. Only bring in a file you packed yourself. |
| A packed Chuck that gets lost | API keys are in it only if you want, and then all of it is encrypted (Argon2id, AES-256, HMAC-SHA256) with your password, which is asked for and never stored. Only you can read the file. | Without `--keys` it isn't encrypted, and your conversations are in it. A weak password can be guessed. |
| Costs that run away | A limit per job, per day and per month. | The prices are those known when that version came out. A model without one is counted as $1 per million tokens read and $5 written, and Chuck says so. |

## What to do with it

- Choose **Asks first**, or **Inside the folder**, for work on code or documents you don't know or trust.
- Use a model on your own machine for what nobody else may see.
- Keep backups.

## Found a hole?

If telling everybody would put people at risk, don't write how it works in public. Open an
[issue](https://github.com/the-priest/ChuckNorris/issues) that says only that you found one and in which part, and you'll be asked for the
rest. Everything else can go in the issue straight away, with what `chuck version` says. Only the newest version gets fixes.
