# How Chuck is put together

Chuck is an AI agent for Linux desktops, written in Rust. A model elsewhere (or on this machine) does the
thinking. Everything it *does* happens here, in code that runs the tools, asks before what can't be taken
back, records what happened, and decides whether a job is done.

Three ideas hold it together:

1. **One model does the whole job.** It has every tool and the whole conversation. Helpers can look into
   several questions at once, but they only look, and report back.
2. **Done is a fact, not an opinion.** A job in a project ends only through a gate that wants evidence for
   each point, from after the last change.
3. **It keeps going.** Being stuck, a full conversation, a dead connection and a restart each have an
   answer other than giving up.

## A job, from words to done (`chuck-runtime`)

```
 the user ──► lead.rs: the first message has the request, the machine, the project's files,
                 │      standing rules, the facts and how-tos that fit
                 ▼
             agent.rs: one streamed reply, through the kernel (quota, budget, retries)
                 │
                 ▼
             exec.rs: every tool call in the reply, in order
                 │      guard ─► the user's yes, where one is needed ─► run ─► evidence
                 ▼
             what came of it goes back; the gate says what is still open
                 │
                 ├─ a check failed  ─► the next turn thinks before it acts
                 ├─ stuck           ─► start over from what is known, another way (three times)
                 └─ ```done```      ─► the gate: accepted, or exactly what is missing
```

| Module | What it does |
|---|---|
| `lead` | the job itself: turns, what is sent back, being stuck, pausing |
| `exec`, `command` | carrying out a reply; where a command runs and what is asked first |
| `proof` | what the end of a check says about it: `pytest \|\| true` is run without its excuse, `…; kill $server` ends as the check did |
| `used` | was what it made used the way its user will, or did only its checks pass? And tests that say less than before |
| `agent` | a model call, and the conversation kept within the model's context |
| `loops` | finds a reply, a thought or a call that repeats itself, and where it began to |
| `musing` | reads along while the model thinks, and says when a thought is lost: in circles, counting, or no language any more |
| `order` | what the user asked for, piece by piece: now, to keep, only later, how, not. What is only to be kept can't be begun: such calls are taken out of the reply before anything runs |
| `front` | the one who talks on a call while the job is worked on: answers from what it sees of the work (`Live`), keeps, passes on, or stops it. Also the short questions to the AI that nobody sees |
| `given` | what the user names with an `@` (found by `chuck-tools::named`) goes along with their words: text, a folder's contents, a picture; never logins |
| `unread` | tells the model with an edit's result that the file can't be read any more, and where (`chuck-code::broken`); a job isn't done with such a file |
| `facts` | holds an answer against what was run and read, before the user sees it |
| `hints` | the fact that goes with a failure: who holds the port, what the command is called |
| `hands` | other devices, the screen, health checks, programs left running, the plan |
| `apps` | programs with a window: they are started apart from Chuck, and stay when it ends |
| `browse` | the browser, open for the whole job |
| `hear` | what is said in a recording or film: heard once through `chuck-voice`, kept, handed back as text or saved as subtitles |
| `mail` | the user's mail and calendar: asked for once, found and read through `chuck-mail`, answered with a draft in their own program |
| `second` | earlier conversations (`recall`), a second look (`review`), going back (`undo`), notes to itself when the conversation is full |
| `backup` | the user's second AI: takes over while the first can't answer, gives the work back, and is asked when the first is stuck (`second::opinion`) |
| `moving` | Chuck in one file, packed and brought in again (`chuck export`, `chuck import`, `window/moving` in the window); `moving/lock` closes it with a password |
| `scout` | an agent that only looks: helpers of a `team`, and watchers |
| `make` | pictures (`draw`), keys it uses and never sees (`secret`), time to think (`think`) |
| `extras`, `daemon` | pictures and videos shown, reminders, scheduled jobs |
| `skills` | how-tos in the open SKILL.md format: found (project, user, other tools, built in from `skills/`), pointed at, read; let in from GitHub or a folder after a look for what shouldn't be in them (`get`, `risk`, `front`) |
| `resume` | a paused job on disk: conversation, criteria, evidence, checkpoint |
| `words` | every action in words a person reads, the same in the window and a terminal |
| `account`, `setup` | which AI answers; settings into a ready job, the same for window and terminal |
| `prompts`, `schemas` | what the model is told, and its tools as functions |

**Tool calls** are fenced blocks in the reply. Models that prefer functions, or write calls in a format
of their own (DeepSeek's DSML, `<tool_call>`, `<read x>`), are turned into the same blocks by
`chuck-tools::native`, so everything after that sees one thing. A call that can't be read is reported to
the model, never dropped.

**A reply that repeats itself** (`loops`) is cut while it streams. What came before the circle is kept
when it is worth something. Otherwise the model is told what repeated and asked again, with a penalty on
repeating. A call cut that way is never run.

**An answer is checked once** (`facts`) against the conversation and the disk. Doubts go back as a list, and
the words are shown to the user only when they stand. The second answer is final: a check that is wrong
costs one turn, never the job.

**A full conversation** doesn't end a job. Chuck writes itself notes (what is asked, done, open, learned),
and goes on with those and the latest turns.

## Done (`chuck-core::donegate`)

In a project, `DoneGate::check` refuses a finish, with the exact list of what is open, unless:

1. what done means was written down before the first change;
2. each point has evidence: a command with its output and exit code, a test, a look at a page;
3. that evidence is from after the last change;
4. the real difference (the folder against how it was, so shell commands count) has no leftover stubs.

A check that can't fail (`true`, `echo ok`), or whose script never touches the work, proves nothing. After every
reply that changed files, `Exec::glance` runs the goals' own checks that take no time, so they are ticked off as
they are reached. When all of it passes, `used` still asks for two things, twice at most: that a page was worked in a
browser and a program run since its last change, and that no test there before says less now. What nobody tried
in the end stands in the summary (`**Not tried:**`). Saying it's finished isn't finishing. Running
out of budget pauses the job with what is missing, and *Keep going* carries it on.

Work on the computer itself has no folder to compare, so it ends when the model says what it did. Promises
in the last words ("I'll now…") with nothing done count as not finished.

## What needs a yes (`chuck-sandbox`)

`Access` is chosen for everything or per folder:

| Mode | Commands run |
|---|---|
| `Full` (default) | as the user. Asked first: what nothing brings back, reading saved logins, a job that runs later by itself |
| `NoLimits` | as the user, nothing asked |
| `Guarded` | jailed in the project; whatever reaches outside runs once the user says yes |
| `SandboxNet`, `Sandbox` | jailed in the project, with or without network |
| `ReadOnly` | only what looks |

- `safety` sorts commands (critical, dangerous, neither), and reads through `sudo`, `ssh`, `bash -c`,
  scripts and quoting. `system` knows what changes a computer.
- `jail` builds the bubblewrap arguments: the system read-only, the folder writable, its own `/tmp`,
  credentials behind empty mounts, a repository's hooks and config read-only.
- Text from the web, files, devices and earlier conversations is marked as information when it goes to the
  model. What a page can reach is judged request by request: research never touches private addresses.
- A `secret` goes into the environment of the job's commands. It is blanked wherever output is shown,
  stored or sent to the model.

## The AI (`chuck-model`)

One trait, `ChatModel`, with a client per way of talking: `openai` (SiliconFlow, OpenAI, Gemini,
OpenRouter, DeepSeek, Groq, Mistral, xAI, LM Studio, any address), `anthropic`, `ollama`. `provider` lists
the services and which of their models to start with, and `pricing` what they cost. An option one service
refuses is left out from then on. Outages are waited out. `scripted` stands in for a model in tests.

Chuck is tuned for DeepSeek V4.1 on SiliconFlow: the start of the prompt never changes, so nearly all of
it is read from the cache. How hard it thinks is a setting (`setup::Thinking`, six levels). At *Auto* it thinks where
that pays: at the first step of a job that needs a plan, after something failed, and when the model asks for it with
`think`; in a tool loop it doesn't, because there it costs most of the time. At *High* and *Max* it thinks before every
step, always equally deep: a service that is asked for another depth reads the whole conversation anew, at the full price.
How this is asked for differs per service, and `openai.rs` knows each one's way (`Dial`); a level a service doesn't know
becomes the next one it does.

A thought has no clock and no length. `musing::Watch` gets every piece of it as it comes, and has four judges: passages that repeat to the
letter (`loops`), pages in which hardly a word is new, lines that only count, and text that is no language (three samples in a row). Each was
set on 5,000 real texts, code and prose in many languages, until only tables made by machines looked lost to it. A lost thought is cut back to
where it was sound and handed to the model again (`think_on`), with thinking still on: twice, then it is asked to act without. The same way
a thought goes on that filled a whole reply, whose line broke, or into which the user spoke (`Halt::Spoken`).

A reply has a limit, a file hasn't. When a reply ends in the middle of a file, what there is of it is on the disk
already (`agent::on_disk`), its text leaves the conversation (`shelve`), and the model is told the last lines and goes on
from the next one (`torn::goes_on`, `rest_of`). Until the file is whole, the job can't be done.

## Finding out (`chuck-runtime::facts`, `guess`, `chuck-web`)

A model left alone answers from memory and fixes by trying. Two small, plain pieces of code stand against that:

- `facts` holds an answer against what the job really read and ran: links, files, numbers, versions, dates,
  quotations, claims of work done. What nothing bears out goes back once, with why. An answer that was
  researched goes back once more to be held against its pages; "OK" sends it out as it was.
- `guess` counts changes that left the same error. A request about something broken gets a look before its
  first change; two misses, and the next change needs a line `Cause: …`; a wrong cause, and it needs a look-up.
  Nothing waits longer than one reply, so a guard can slow a job down and never stop it.

`dates` reads when a page was written (meta tags, JSON-LD, `<time>`), `html` keeps where it leads and where
its headings are, and a search can ask for news or for the last week.

## Machines (`chuck-device`)

This computer, any PC over SSH, an Android phone over adb, an iPhone (looking only). `health` asks a fixed
set of questions and judges the answers by fixed rules, so a check costs nothing and says the same thing
every time. `kit` is the same check on a USB stick. `screen` shows and works a desktop or an Android
screen; `letters` cuts its picture into the bits that hold text and has `tesseract` (if it is there) read them, a few
at a time side by side, so that a click can name the words it is for. Commands travel encoded, so no shell on the way can change what they say.

`desk` is the way to a desktop without other programs: `x11` and `way` speak to the X server and the Wayland compositor, `kwin` asks
KWin for pictures and windows (it trusts a program that a desktop entry names), `portal` is for the other Wayland desktops, and `keys` finds each letter
on the user's keyboard. `stage` opens a screen of its own for a program (Xwayland, Xephyr or Xvfb) and makes sure that
keys arrive on it, `lane` passes on what Xwayland and the desktop say to each other and keeps a game drawing whose window can't be seen, `play` does what is to be
done and looks at what came of it, `probe` measures the program from outside. The runtime's `trial` puts these together: it
is the tool `try`.

## Later (`chuck-daemon`)

Plain code looks at what is scheduled; an agent wakes only when something is due. `always` runs it with
the window closed (`chuck watch`, started by systemd or the desktop). A lock decides who looks, the window
or the background, so nothing runs twice.

## Documents (`chuck-runtime::papers`, `chuck-office`)

An AI writes a document as the text it is good at, and Chuck sets it: `write report.docx` with Markdown,
`write book.xlsx` with rows and formulas. What comes back is what a person would check: what each formula
comes to, which picture wasn't found, and, when the model can see, the pages themselves. A document that is
read, searched or changed shows up as text everywhere, so a diff of a Word file is a diff of its words.
A file with a password is opened into a place only the job reads, worked on there, and locked again (`chuck-office::lock`).
`write new.docx like old.docx` puts a new text into an old layout, line for line as it was read (`chuck-office::like`).

## The rest

| Crate | What |
|---|---|
| `chuck` | the command: window, jobs and chat in a terminal, setup, devices, `watch`; `md` draws Markdown in a terminal |
| `chuck-ui` | the window: `window/` (conversation, cards, menus, settings; `talks`: several conversations at once; `back`: to before a message; `fold`: work that is over becomes one line), `panel` (what a job is doing), `style` (colours and rules for every look), `md` (Markdown to parts), `words` (text as it is drawn: inline code, changed lines), `code` (colours, and a diff as it is read), `fonts` (the typefaces it brings), `vitals`, `palette`; `window/aloud`: the hands-free talk |
| `chuck-core` | the kernel (a model call is a process with a quota), the gate, evidence, formulas read from TeX (`tex`: drawn by the window's `formula`, in letters in a terminal, in words aloud). No I/O |
| `chuck-tools` | reading a reply into calls, files, edits that survive wrong indentation, commands, the folder snapshot, text files in old encodings (`letters`), a long log told by its kinds of lines (`kinds`) and a long table by its columns (`columns`), a database asked with the program that knows it (`sql`) |
| `chuck-office` | Word, Excel, PowerPoint and PDF: written from Markdown or rows of cells (`docx`, `xlsx`, `pptx`, `html` for the browser to print), read back as text (`read`), changed in place (`edit`), formulas worked out (`formula`). `pdf` takes a PDF apart (a damaged or protected one too), fills in its form, puts words and pictures on its pages, moves pages, and adds the change at the end of the file, or writes it anew when something was taken out. `see` calls the few programs that draw pages and open scans, old formats and films |
| `chuck-mail` | the mail and calendars other programs keep on this computer, read without disturbing them: `boxes` (which programs, which folders; finding), `mime`, `days` and `cal` (calendars, what repeats), `db` (their SQLite files, also while they are locked), `write` (drafts and appointments as files). Nothing in it can send |
| `chuck-web` | search, reading pages, pictures and videos, the browsers (Chromium over DevTools, Camoufox through its bridge). `browser/page` is the connection with its tabs, frames and workers, `browser/act` what is done on a page, `browser/page.js` what runs in it |
| `chuck-code` | language servers, the map of a project, search by what code does |
| `chuck-store` | settings, conversations, the ledger, checkpoints, memory, spending, logs |
| `chuck-mcp` | tool servers (MCP), of all three generations of the protocol: `pipe` (one that is a program here), `web` (one on the web: answers as they come, sessions, streams taken up again), `signin` (OAuth 2.1 with PKCE in the user's browser; passes kept in `mcp-logins.json`), `config` (mcp.json, other programs' lists, well-known services). `Manager` keeps what runs in line with the file |
| `chuck-mac` | what Linux says in `/proc`, asked of macOS: which programs run, whose they are, what they were started with. Empty anywhere else |
| `chuck-voice` | speaking and listening. `room.py`: what the loudspeaker plays is recorded beside the microphone and taken out of it (a Kalman filter for each pitch learns the room), and what is left is silence unless it is somebody. `echo`: his own voice from the loudspeaker told from yours, by the words he is saying. A reply is cut where a sentence ends; `rhythm.py` sets every pause in it by the kind of mark and what stands around it, in the times the voice's model gives for each sound (`kokoro_server.py` asks the model itself, whatever version of kokoro-onnx is there). `cited`: sources, which are for reading and not for hearing; `tables`: what is said of a table. `tongue`: which language a text is in; `voices`: who reads it; `veteran`: the one voice that isn't Kokoro's, a model that speaks as the recordings in `assets/veteran` do (what it heard of them is in `src/words/veteran.npz`, made by `tools/veteran.py`), in a process of its own (`veteran_server.py`) that is asked as Kokoro's is; `english.py`: the sounds of an English text in the alphabet Kokoro was trained on (Misaki's dictionaries, packed in `src/words`, a few rules for words said in two ways, espeak-ng for the rest); `clean` and `other`: what is said for signs, dates and numbers, in English and elsewhere. `listen`: the microphone, cut into sentences and written down as you speak (`stt_server.py`); `hear`: recordings written down, by a model that knows their language |

Each job has its own OS thread and talks to the window over channels. There is no async runtime: a
blocking read of a stream is simple and costs nothing while it waits.

## What is kept, and where

Everything under `~/.config/chucknorris` (settings, keys, rules, devices, schedule) and
`~/.local/share/chucknorris` (conversations, checkpoints, paused jobs, memory, the ledger, the browser's
sign-ins) is readable only by the user. `~/.cache/chuck` can be deleted at any time.

The ledger is a hash chain: each entry carries the hash of the one before, so a changed or missing entry
shows.

Checkpoints are a git repository of Chuck's own for each folder, never the project's, and none of anybody's
git settings count in it. Beside each point stands what git has no words for: ignored files, empty folders,
rights, repositories inside. Going back writes everything out next to the project first, then moves it into
place, so a full disk or a crash in the middle leaves the project as it was or as it is to be. The store is
packed when it has grown, cut at its oldest points beyond 1 GB, and deleted after 90 days without use.
`crates/chuck-store/tests/undo.rs` attacks all of it, with random changes too (`CHUCK_UNDO_SEEDS=1000`).

What checkpoints don't reach is kept another way (`chuck_store::kept`). A job's commands find Chuck's own `rm`
first in their PATH (`rm.sh`): it makes a second name for everything that is about to go, in `kept/`, and then calls
the real one. On the same disk that costs neither time nor room; from another one, up to 200 MB is copied, and for
more the user is asked. What takes files away without `rm` (`>`, `mv`, `sed -i`, `find -delete`, `git reset --hard`,
`sudo rm`) is read from the command before it runs (`takes`). `crates/chuck-runtime/tests/kept.rs` runs every way of
losing a file that came to mind, brings it all back and compares (`CHUCK_KEPT_SEEDS=1000` for more of it).

## Tests

`cargo test --workspace` needs no key and no internet. A scripted model writes calls in odd formats,
forgets to close them, invents the user's next line and stops halfway, as real ones do. A local server
stands in for the web, a fake `adb` for a phone. `cargo run -p chuck-ui --example shot -- run out.png`
draws the real window mid-job (`CHUCK_SHOT_SCALE=2` for pictures people look at).

## Builds

`.github/workflows/ci.yml` runs every test on each push to `main`. What passes is built for x86_64 and
ARM (`tools/package.sh`): `window` (needs GTK 4.14+), `terminal` (static, needs nothing) and
`portable`, the window for systems whose GTK is too old or missing. `tools/portable.sh` puts GTK and
all it loads in an archive of its own, named after its checksum, so an update fetches it only when it
changed; `chuck settle` writes into the program where that lies. The terminal is built for i686,
ARMv6, ARMv7 and RISC-V too. All go to the release called `builds` with a small file, `latest`: the
commit, and each archive's checksum. `install.sh` and `chuck update` read that file; without a build that fits they
compile from the source. A version with notes of its own
(`docs/RELEASE-<version>.md`) becomes a GitHub release, with the same files.
