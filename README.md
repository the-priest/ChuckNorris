<div align="center">

<a href="https://the-priest.github.io/ChuckNorris/"><picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/readme/banner-dark.webp">
  <img src="docs/readme/banner-light.webp" alt="Chuck. Say what you need. Your computer does it." width="100%">
</picture></a>

<br>

# Chuck on Mac

### Other assistants tell you what to do. Chuck does it.

**The app is free. The AI it starts with is free, too.** Made for the Mac, open source, no card, no ads.

[![for](https://img.shields.io/badge/for-macOS_11_and_newer-B47B0F?style=for-the-badge&logo=apple&logoColor=white&labelColor=161513)](#get-chuck)
[![processors](https://img.shields.io/badge/runs_on-Apple_%7C_Intel-B47B0F?style=for-the-badge&labelColor=161513)](#get-chuck)
[![tests](https://img.shields.io/github/actions/workflow/status/the-priest/ChuckNorris/mac.yml?branch=chuck-on-mac&label=tested%20on%20a%20Mac&style=for-the-badge&labelColor=161513&color=B47B0F)](https://github.com/the-priest/ChuckNorris/actions/workflows/mac.yml)
[![licence](https://img.shields.io/badge/free-MIT-B47B0F?style=for-the-badge&labelColor=161513)](LICENSE)

**[Get it](#get-chuck)** &nbsp;·&nbsp; **[Free AI](#free-app-free-ai)** &nbsp;·&nbsp; **[What it does](#what-it-does)** &nbsp;·&nbsp; **[What macOS asks](#what-macos-asks-you)** &nbsp;·&nbsp; **[Good to know](#good-to-know)** &nbsp;·&nbsp; **[Guide](docs/GUIDE.md)** &nbsp;·&nbsp; **[Linux and Windows](https://github.com/the-priest/ChuckNorris)**

<br>

<img src="docs/readme/mac-done.webp" alt="Chuck's window on a Mac: somebody asked it to fix a parser, and it says what it changed, that three tests passed, and offers Open the folder, What changed and Undo" width="92%">

<sub>Asked, done, checked. Chuck's own window on a Mac (a job played back for the picture).</sub>

### Chuck is ready to take over the world.
It starts with your Mac.

</div>

You type *"my Mac is nearly full, what can go?"* Chuck looks what takes the room, shows you, and clears what you say yes to. If you can write a message to a friend, you can use it.

## Get Chuck

**1. Paste one line.** Open **Terminal** (press <kbd>⌘</kbd> <kbd>Space</kbd>, type *Terminal*, press <kbd>Return</kbd>), and paste this:

```bash
curl -fsSL https://raw.githubusercontent.com/the-priest/ChuckNorris/chuck-on-mac/install-mac.sh | sh
```

It picks the one for your Mac's processor, checks that it is what was published, and puts **Chuck** into your *Applications*. Everything it needs is inside: no Homebrew, nothing else to install.

**2. Give it the free AI.** On the first screen choose [OpenRouter](https://openrouter.ai/keys), click *Make a key here*, sign up, paste the key, press *Connect*. No card.

**3. Tell it what you need.** That's it. Or press <kbd>⌘</kbd> <kbd>T</kbd> and talk with it.

## Free app. Free AI.

| | |
|:--|:--|
| **The app: $0** | Every feature, every voice, every update. There is no paid version |
| **The AI: $0** | **GLM-5.3**, given away by OpenRouter: about 50 requests a day, and a memory of a million tokens, more than a thousand pages at once |
| **When you want more: about 5 cents** | for a million tokens read by **DeepSeek V4.1 Flash** on OpenRouter. A day of small jobs costs cents, and Chuck stops at the limit you set |
| **Your own** | Claude, GPT, Gemini, Mistral, Grok and others with your key, or a model on your own Mac with [Ollama](https://ollama.com) or LM Studio: free for good, and nothing leaves the house |

Good to know: a job takes a few to a few dozen requests, so the free AI is for the small things of a day. Some free models learn from what they are sent, so keep private things for another one. Chuck never goes from a free model to a paid one by itself.

## What it does

<table>
<tr>
<td width="50%" valign="top">
<img src="docs/readme/computer.svg" width="40" alt=""><br>
<b>Use your Mac</b><br>
It sees your screen, uses the mouse and the keyboard, and works in your programs as you would. It finds out why the Mac is slow, hot or full, and puts it right.
<br><sub><i>"Why is my Mac so slow? Fix what you can."</i></sub>
</td>
<td width="50%" valign="top">
<img src="docs/readme/files.svg" width="40" alt=""><br>
<b>Make and change documents</b><br>
Word, Excel, PowerPoint and PDF, finished, with your layout kept. It fills in forms, signs them, reads scans, and tidies folders. No Office needed.
<br><sub><i>"Fill in this form with my details and sign it."</i></sub>
</td>
</tr>
<tr>
<td valign="top">
<img src="docs/readme/code.svg" width="40" alt=""><br>
<b>Write and fix code, and games</b><br>
It finds its way in a project, changes it, runs the tests, and opens what it built. A game it plays with real keys, until it holds.
<br><sub><i>"Make me a tetris, and play it until it works."</i></sub>
</td>
<td valign="top">
<img src="docs/readme/web.svg" width="40" alt=""><br>
<b>Use the web for you</b><br>
It asks several search engines, reads the pages, and answers with links and dates. In a real browser it clicks, types and fills in.
<br><sub><i>"When does the last train to Vienna leave on Friday?"</i></sub>
</td>
</tr>
<tr>
<td valign="top">
<img src="docs/readme/voice.svg" width="40" alt=""><br>
<b>Talk with you while it works</b><br>
A real call: you can talk over it, ask how far it is, or change your mind. Both voices stay on your Mac, nothing of them is uploaded.
<br><sub><i>"How far are you? And make it blue."</i></sub>
</td>
<td valign="top">
<img src="docs/readme/watch.svg" width="40" alt=""><br>
<b>Work while you don't</b><br>
Reminders, jobs on a schedule, and watchers that speak up when something is wrong, also with the window closed.
<br><sub><i>"Tidy my Downloads every Sunday at 7."</i></sub>
</td>
</tr>
<tr>
<td valign="top">
<img src="docs/readme/memory.svg" width="40" alt=""><br>
<b>Remember, and know how it's done</b><br>
What you mentioned on Monday it still knows on Friday. And more than two hundred skills for real life are built in: a contract, taxes, an exam on Friday.
<br><sub><i>"Do it the way we said."</i></sub>
</td>
<td valign="top">
<img src="docs/readme/undo.svg" width="40" alt=""><br>
<b>Take it back</b><br>
Before a job changes a project, Chuck keeps how it was. <i>Rewind</i> brings back every file of it.
<br><sub><i>"Undo that."</i></sub>
</td>
</tr>
</table>

## What macOS asks you

macOS lets no program do these things until you say yes, once. Chuck tells you when it needs one of them, and you find them under *System Settings › Privacy & Security*:

| So that it can | Switch on Chuck under |
|:--|:--|
| see your screen | **Screen & System Audio Recording** |
| use the mouse and keyboard | **Accessibility** |
| hear you | **Microphone** |

You can use Chuck without any of them, for files, code, documents and the web. How much it may do without asking you, you set in its window: from *look only* to *full access*.

## Good to know

- **It is a version of its own**, on a branch of its own, for Macs only. No Mac ever gets the one for Linux, and no Linux or Windows the one for Macs: they are built, tested, published and updated apart from each other.
- **New versions** show up in the window, and one click puts them in. In the Terminal: `chuck update`.
- **Tested on real Macs** before each version comes out, on Apple's processors and Intel's. [What works, and what doesn't yet](docs/MAC.md#how-far-it-is), is written down. If something is off, [tell us](https://github.com/the-priest/ChuckNorris/issues); `chuck doctor` says what it can see itself.
- **Not there yet:** your mail and calendar. And a game it tries out runs on your own desktop, so your mouse moves while it plays.
- **It is signed by nobody** (that costs money every year), so macOS may ask for its yes again after an update.
- **What a job needs goes to the AI you chose**, and to the pages it uses. No account, no ads, no telemetry.

<sub>To be rid of it: put <i>Chuck</i> from your Applications into the Trash, and delete <code>&#126;/.local/bin/chuck</code> and <code>&#126;/.local/share/chucknorris</code>.</sub>

<div align="center">
<br>

[Chuck on Mac, in full](docs/MAC.md) &nbsp;·&nbsp; [The guide](docs/GUIDE.md) &nbsp;·&nbsp; [What's new](CHANGELOG.md) &nbsp;·&nbsp; [Security](SECURITY.md) &nbsp;·&nbsp; [Chuck for Linux and Windows](https://github.com/the-priest/ChuckNorris)

</div>
