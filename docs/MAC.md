# Chuck on Mac

`Chuck.app`, with his window, and the command `chuck` for the Terminal. It is a version of its own, on a branch of its own,
`chuck-on-mac`, and it is young: made for Linux first, and tested on GitHub's Macs, not by people who use one every day.

```bash
curl -fsSL https://raw.githubusercontent.com/the-priest/ChuckNorris/chuck-on-mac/install-mac.sh | sh
```

It puts Chuck into *Applications*, for Macs with an Apple or an Intel processor. A macOS that is too old for the window gets the
Chuck for the Terminal; `CHUCK_WINDOW=0` before `sh` asks for that one. New versions come with the button in the window, or
`chuck update`: each is tested on a real Mac before it is put out, and its checksum is looked at before it takes the old one's place.

## How far it is

As of the end of December 2026, tried on real Macs (macOS 15 and 26, Apple's processors and Intel's):

| | |
|:--|:--|
| It installs with one line, opens, and updates itself | works |
| Conversations, files, documents, code, the web, undo in projects | works |
| Seeing the screen, mouse and keyboard, working in other programs | works, after your yes in System Settings |
| Its voice, and reading aloud | works |
| A call, with you talking over it | works in tests; nobody has tried it with a microphone in a room yet |
| Reminders and schedules with the window closed | works |
| The sandbox | works |
| Trying out games and programs | early: on your own desktop, hardly tested |
| Some corners of the window | of its 51 tests on a Mac 33 pass; the others are being gone through, and several are only about how a test presses keys |
| Taking back an `rm` outside a project | not yet |
| Mail and calendar | not yet |

## What macOS asks you

macOS lets no program do these things until you say yes, once, in *System Settings › Privacy & Security*:

| For | Switch on Chuck under |
|:--|:--|
| seeing your screen | **Screen & System Audio Recording** |
| using mouse and keyboard | **Accessibility** |
| hearing you | **Microphone** (it asks by itself) |
| files in Desktop, Documents and Downloads | it asks by itself |

In the Terminal it is the Terminal that needs them. Chuck is signed by nobody (that costs money every year), so after an update
macOS may ask once more: take the old entry out with the minus and let it ask again.

## What is different here

- **The sandbox is Apple's own** (`sandbox-exec`): a command writes only into its folder, can't read your keys, and starts no other program outside. The folder for temporary files is the one of the whole Mac, and offline it still reaches this Mac itself.
- **A program he tries out runs on your own desktop**, and your mouse moves while he plays it. (On Linux it gets a screen of its own.)
- **No mail and no calendar.** He can write the mail for you, and you put it into your program.
- **`rm` in a command can't be undone.** What he changes in a project can, as everywhere: *Rewind*.

## From the source

With [Homebrew](https://brew.sh) and [Rust](https://rustup.rs):

```bash
brew install gtk4 libadwaita pkgconf
```

```bash
git clone -b chuck-on-mac https://github.com/the-priest/ChuckNorris && cd ChuckNorris && cargo build --release -p chuck && tools/mac/app.sh target/release/chuck .
```
