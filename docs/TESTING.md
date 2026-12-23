# How Chuck is tested

Chuck may do anything you may do on your computer. So the tests don't ask whether it works when everything goes right.
They break things on purpose and look at what is left.

There are nearly 700 tests in 78 programs. Every push to `main` runs all of them on GitHub, and a version that fails one is
never offered to anybody: 19.3.0 failed, so it never came out. You can run the same:

```bash
cargo test --workspace
```

They need no key and no internet. A script plays the AI: it writes broken calls, forgets to finish them, invents what you
say next, repeats itself without end and claims to be done when it isn't, as real ones do now and then.

## The hard ones

Those that work at random print the number they began with, so whatever they find can be done again exactly. The setting
in the last column makes them go on for hours.

| Test | What it does | What must be true afterwards | For longer |
|---|---|---|---|
| [`undo`](../crates/chuck-store/tests/undo.rs) | A project folder full of awkward things: odd names, links, git repositories inside it, files nobody may read. Changes it in every way that came to mind, then at random. Power cuts, full disks and folders that can't be written to in the middle of going back. | Every byte, link, right and empty folder is as it was, or nothing was touched and Chuck says why | `CHUCK_UNDO_SEEDS=1000` |
| [`kept`](../crates/chuck-runtime/tests/kept.rs) | A job with full access destroys files all over a home folder, with every command that can, several at once. | "Bring back" returns all of it, byte for byte | `CHUCK_KEPT_SEEDS=1000` |
| [`vandal`](../crates/chuck-ui/tests/vandal.rs) | Uses the real window wrongly, over many starts: says things twice, deletes and switches while jobs run, opens a second window on the same conversation, kills Chuck, damages and removes its files while it works. | Not a word you wrote or read is lost or there twice, and the window never hangs | `CHUCK_VANDAL_ROUNDS=200` |
| [`monkey`](../crates/chuck-ui/tests/monkey.rs) | Presses whatever there is to press, for hundreds of steps. | It stands, GTK has no complaint, nothing is left running | `CHUCK_MONKEY_STEPS=5000` |
| [`rough`](../crates/chuck/tests/rough.rs) | The terminal Chuck where nothing is right: its output goes to a full disk or to nobody, no home folder, almost no memory or files allowed, rubbish or pipes in place of its settings, words nobody would type. | What can be done is done, the rest is said in plain words, no crash, no waiting for ever | |
| [`chaos`](../crates/chuck-runtime/tests/chaos.rs) | Whole jobs with an AI that answers anything, and a user who talks into it, stops it and comes back later. | The job ends by itself and says how | |
| [`skills`](../crates/chuck-runtime/tests/skills.rs) | Jobs with skills: broken ones, 800 at once, a project whose skill claims the user agreed to everything, archives that try to write elsewhere, a job so long that its beginning is dropped. | The skill is in every request to the end, none opens a door, a bad one is named, an ordinary sentence starts none | |
| [`fuzz_text`](../crates/chuck-runtime/tests/fuzz_text.rs), [`fuzz_readers`](../crates/chuck-runtime/tests/fuzz_readers.rs), `broken` | Everything that reads what others wrote gets it cut, doubled, mixed and damaged: answers, web pages, mail, calendars, Word, Excel and PDF files. | No crash, no waiting for seconds | `CHUCK_FUZZ=50`, `CHUCK_BROKEN=20000` |
| [`parity`](../crates/chuck-sandbox/tests/parity.rs) | 1,371 commands, each with a fixed verdict: harmless, dangerous, or never without your yes. | Not one verdict differs | |
| [`gaps`](../crates/chuck-ui/tests/gaps.rs), [`wide`](../crates/chuck-ui/tests/wide.rs) | Measures every piece of a conversation in the real window, at several widths. | No holes, nothing cut off | |

The browser tests drive a real Chromium on pages made to be difficult, and the documents are opened again with
LibreOffice.

## What they found

Passing at the first try would mean the test is too easy. Some of what these found, all of it put right and kept as a
test:

- Undo left out empty folders, file rights and repositories inside the folder, and changed some line endings. It was
  written anew.
- Two deletions at the same moment could each keep half of a folder. That took `kept` more than a thousand
  rounds to find. It has gone through 3,000 since without losing a byte.
- GTK can hand out an icon it has just thrown away, which ended the window at any moment. Chuck draws its own now.
- What you said to a job in the moment it was stopped was lost.
- `chuck help | head -3` ended in a crash report, and so did any job whose log was on a full disk.
- A folder emptied in one step and deleted with `sudo` in the next wasn't kept.

## What they don't show

- **How good the AI's work is.** They show that Chuck does its part. Judgement comes from the model.
- **Real AI services.** No test has a key, so what a service does differently from its documentation shows only in use.
- **Your computer.** They run on Ubuntu, with a virtual screen and X11. Wayland, real graphics cards, printers, phones and
  sound cards are tried by hand at best, or not at all.
- **Microsoft Office.** Nobody has opened Chuck's documents in it as part of a test.
- **That there are no more mistakes.** There are. If you find one, [say so](https://github.com/the-priest/ChuckNorris/issues).

Nobody outside the project has checked Chuck. It is no replacement for the safeguards where somebody could get hurt.
