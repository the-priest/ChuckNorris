# How Chuck is tested

Chuck may do anything you may do on your computer. So the tests don't ask whether it works when everything goes right.
They break things on purpose and look at what is left.

There are more than 1,090 tests in 144 programs. Every push to `main` runs all of them on GitHub, and a version that fails one is
never offered to anybody: 19.3.0 failed, so it never came out. You can run the same:

```bash
tools/test.sh
```

It runs a few of the programs side by side; `cargo test --workspace` runs the same ones one after the other. They need no
key and no internet. A script plays the AI: it writes broken calls, forgets to finish them, invents what you say next,
repeats itself without end and claims to be done when it isn't, as real ones do now and then.

## The hard ones

Those that work at random print the number they began with, so whatever they find can be done again exactly. The setting
in the last column makes them go on for hours.

| Test | What it does | What must be true afterwards | For longer |
|---|---|---|---|
| [`undo`](../crates/chuck-store/tests/undo.rs) | A project folder full of awkward things: odd names, links, git repositories inside it, files nobody may read. Changes it in every way that came to mind, then at random. Power cuts, full disks and folders that can't be written to in the middle of going back. | Every byte, link, right and empty folder is as it was, or nothing was touched and Chuck says why | `CHUCK_UNDO_SEEDS=1000` |
| [`kept`](../crates/chuck-runtime/tests/kept.rs) | A job with full access destroys files all over a home folder, with every command that can, several at once. | "Bring back" returns all of it, byte for byte. Then all of it again with BusyBox's commands, as on Alpine | `CHUCK_KEPT_SEEDS=1000` |
| [`vandal`](../crates/chuck-ui/tests/vandal.rs) | Uses the real window wrongly, over many starts: says things twice, deletes and switches while jobs run, opens a second window on the same conversation, kills Chuck, damages and removes its files while it works. | Not a word you wrote or read is lost or there twice, and the window never hangs | `CHUCK_VANDAL_ROUNDS=200` |
| [`monkey`](../crates/chuck-ui/tests/monkey.rs) | Presses whatever there is to press, for hundreds of steps. | It stands, GTK has no complaint, nothing is left running | `CHUCK_MONKEY_STEPS=5000` |
| [`install`](../crates/chuck/tests/install.rs) | The installer in every shell there is, with curl or only wget, against a download site that breaks off, sends the wrong file or has a bad day. With tools missing, a home folder nobody may write to, a window that doesn't start, and killed at any moment. | There is a whole Chuck afterwards, the new one or the one from before, and one sentence says what went wrong | |
| [`root`](../crates/chuck-runtime/tests/root.rs) | Jobs that need root, by every way there is: `sudo`, `doas` and `su`, with a password and without, a user who isn't allowed to; in loops, pipes, scripts and several at once. | It works, asks once, a wrong password is asked for again, and the password is in no file and in nothing the AI gets. Stop ends what runs as root too | `CHUCK_TEST_TIMES=20` |
| [`rough`](../crates/chuck/tests/rough.rs) | The terminal Chuck where nothing is right: its output goes to a full disk or to nobody, no home folder, almost no memory or files allowed, rubbish or pipes in place of its settings, words nobody would type. | What can be done is done, the rest is said in plain words, no crash, no waiting for ever | |
| [`chaos`](../crates/chuck-runtime/tests/chaos.rs) | Whole jobs with an AI that answers anything, and a user who talks into it, stops it and comes back later. | The job ends by itself and says how | |
| [`tongues`](../crates/chuck-tools/tests/tongues.rs), [whole jobs](../crates/chuck-runtime/tests/tongues.rs) | Commands written in 56 ways, those of every well-known model among them, with nasty contents, cut off at every letter, glued to words, and read while they are typed. Ways nobody has seen. An AI that gets it wrong again and again. | It runs, or the AI hears that it didn't. Half a command never runs. None of it is ever shown as an answer, not for a moment | |
| [`line`](../crates/chuck-runtime/tests/line.rs) | An AI that works well, at the other end of a terrible line: replies that break off anywhere, pieces that arrive damaged, services that give up halfway and say so in twenty ways, and an AI that begins again when it is asked to go on. | Every command ran whole, in its turn, once. Every file is as it was written, to the last letter | `CHUCK_LINE_ROUNDS=5000` |
| [`guard`](../crates/chuck-runtime/tests/guard.rs), [`goes`](../crates/chuck-runtime/src/guard/goes.txt) | An AI that does whatever a web page tells it, and 190 commands of which it is known what they send away. Packages that don't exist, came out yesterday, or whose index is broken, angry or silent. Keys written, committed and pushed in one breath. A user who edits the same files in the same second. | Nothing leaves before the user has said yes, no key gets out, no edit is lost. And no question where there is no reason for one | |
| [`skills`](../crates/chuck-runtime/tests/skills.rs) | Jobs with skills: broken ones, 800 at once, a project whose skill claims the user agreed to everything, archives that try to write elsewhere, a job so long that its beginning is dropped. | The skill is in every request to the end, none opens a door, a bad one is named, an ordinary sentence starts none | |
| [`asks`](../crates/chuck-runtime/src/skills/asks.txt) | 1,346 things people ask, typed in a hurry, each with the skill that is right for it. More than 300 are everyday things that need none. | Every single one gets the right skill, and the everyday ones get none | |
| [`mouse`](../crates/chuck-ui/tests/mouse.rs) | A real mouse and keyboard, through the screen's server: menus left by pressing beside them and letting go outside the window, a window made narrow in one go, then clicks, drags, wheel and keys at random. | It stands, and GTK has no complaint. *It found:* a menu closed that way crashed the window at its next change | `CHUCK_MOUSE_DEEDS=2000`, `CHUCK_MOUSE_SEED=7` |
| [`leaves`](../crates/chuck-ui/tests/leaves.rs) | Settings with every page looked at, the list of commands, the help page, the menus, nine conversations: closed, some while they still opened, some in a window that had just become narrow, and then counted. | Not one of their thousands of parts is still in memory. *It found:* nearly all of them were, each time | |
| [`too_much`](../crates/chuck-ui/tests/too_much.rs), [`wide`](../crates/chuck-ui/tests/wide.rs) | An AI that writes far too much of everything: a command, a question and a page with a word of 30,000 letters in it, 3 MB of output, one line of a million letters, a key pasted into the message box. | The window never stands still, nothing pushes it wider, the button to press is in sight | |
| [`skillful`](../crates/chuck-ui/tests/skillful.rs) | The Skills page and the list after `/`, by hand: search with typos, read, switch off and on, pick with the keys, send. | It does what it says, and what is sent has the skill with it | |
| [`fuzz_text`](../crates/chuck-runtime/tests/fuzz_text.rs), [`fuzz_readers`](../crates/chuck-runtime/tests/fuzz_readers.rs), `broken` | Everything that reads what others wrote gets it cut, doubled, mixed and damaged: answers, web pages, mail, calendars, Word, Excel and PDF files. | No crash, no waiting for seconds | `CHUCK_FUZZ=50`, `CHUCK_BROKEN=20000` |
| [`parity`](../crates/chuck-sandbox/tests/parity.rs) | 1,371 commands, each with a fixed verdict: harmless, dangerous, or never without your yes. | Not one verdict differs | |
| [`tripwire`](../crates/chuck-daemon/tests/tripwire.rs) | Random commands, thrown together from everything a shell knows: quotes, brackets, `$'…'`, `{a,b}`, `>\|`, variables. What Chuck takes for "only looks" is really run by bash, dash, zsh, ksh and busybox, with a program in reach that leaves a mark. | Not one mark, not one file changed | `SECS=600 SEED=7` |
| [`asking`](../crates/chuck-ui/tests/asking.rs) | Chuck asks for a choice, a key and a yes in a conversation of 400 messages, while you follow the end and while you read further up. | In every single picture that is painted, the view is where it was | |
| [`smooth`](../crates/chuck-ui/tests/smooth.rs) | An AI writes a long answer in lumps of a hundred letters and more, as services send them, and every single picture the window paints is looked at. | The words flow in instead of jumping, no `**` or half a table is ever seen, the page glides, and its end is never out of sight, on a busy computer too. *It found:* an AI's last answer went off the screen together with the finished work when it had said the same words twice on the way | |
| [`moving`](../crates/chuck-ui/tests/moving.rs) | Conversations, first screen, sides, dialogs and colours are switched faster than the window can move, and then with animations off. | Everything ends exactly in its place, the mark is on the right row, nothing is left half way, and with animations off nothing moves at all | |
| [`same`](../crates/chuck-ui/tests/same.rs) | Conversations made up at random: an AI that repeats itself, says nothing, fails, or forgets its tools, and somebody who talks to it meanwhile and stops it in the middle. | What is on the screen when it is over is, word for word, what is there when the conversation is opened again, and every answer is in it. *It found:* a short new answer was taken for "OK", and the older one shown; an empty gap where a command's line had been | |
| [`pressing`](../crates/chuck-ui/tests/pressing.rs), [`reading`](../crates/chuck-ui/tests/reading.rs) | The other mouse button over a link, a word, code, a table, the gap between two paragraphs, your own message, a conversation in the list. And somebody who opens a running command to read along, while the job goes on around it. | Each menu offers what fits and does what it says, down to what is in the clipboard. What is open stays open, and is the same row; the list keeps its rows, and the keyboard its place. *It found:* a command opened to read along was shut again within a second | |
| [`hard_places`](../crates/chuck-ui/tests/hard_places.rs) | The window with no home folder, one that is a file, one nobody can write to, no place for temporary files, no programs at all, 96 file handles, a language from right to left, its folder gone while it works, and settings full of nonsense. | It opens, a job gets its answer, Settings open at every page, it closes; where nothing can be kept it asks before a conversation is lost. *It found:* an invisible NUL in the settings crashed the window as it opened | `CHUCK_PLACE_SETTINGS=100` |
| [`far`](../crates/chuck-device/tests/far.rs), [`browser_real`](../crates/chuck-web/tests/browser_real.rs) | Another computer over a real ssh server, from home folders of every length; the browser with temporary folders of every length. | It connects, commands arrive as they were written, files come and go whole; pages open. *They found:* with a user name of 15 letters no other computer could be reached, and with a `TMPDIR` of 20 no browser started | |
| [`unread`](../crates/chuck-ui/tests/unread.rs) | Something is said while Chuck is in the middle of his answer. Then he is stopped, or comes to his end, and is killed at the very moment these words leave the conversation. | They are on the disk: back in the box, or asked next, and once. *It found:* they were nowhere for a few seconds | |
| [`cut_off`](../crates/chuck-ui/tests/cut_off.rs) | Chuck is killed while it waits for an answer, and before it had done anything, with a second window looking at the same conversations. | Nothing done is lost or done twice. It says once that it was cut off, and goes on from there. *It found:* the list said "press Keep going", and there was nothing to press; and a second window took a job at work for a paused one | |
| [`cut_short`](../crates/chuck-voice/tests/cut_short.rs) | The voice is being set up, and the window closes: as Python begins, and when its pip is already at work. Then half the files are damaged. | Nothing goes on working, and the next set-up makes all of it whole. *It found:* Python's pip worked on by itself; a half-installed voice counted as installed, for good | |
| [`huge`](../crates/chuck-runtime/tests/huge.rs) | An AI writes a file of 50,000 lines, and a code base of 400 files, in one go, as a block, as a function call and in DeepSeek's own marks. Its service cuts every reply off after a few thousand lines, in the middle of a word, and the line breaks now and then. One job is stopped in the middle of a file and carried on later. | What is on the disk is what it wrote, to the last letter, in seconds, and half a file is never "done" | |
| [`pictures`](../crates/chuck-ui/tests/pictures.rs) | Pictures of every shape are opened, zoomed far too near, thrown about, copied and left again; screenshots are pasted from everywhere, eight at once and one too many; some files are damaged or gone. | Each opens as what it is, what was pasted is sent, and nothing sticks out of the window | |
| [`reads`](../crates/chuck-ui/tests/reads.rs) | A voice that writes down what it is given, and a job with a good deal said on the way. | He is silent while he works; the question he waits with, and the answer with a wide table and a letter in it, are heard to the last word, once each and in their order. *It found:* he read out every step, and talked all the time |
| [`naming`](../crates/chuck-ui/tests/naming.rs), [`solo`](../crates/chuck-runtime/tests/solo.rs) | Files named with an `@`: letters, keys, names with spaces, in the middle of a sentence, folders, a mail address, a file with a key in it. And an edit with one sign too few. | The list comes only for a name and goes when told to. What is in the file reaches the AI, whole paths and the lines meant; a key never does. What an edit broke is told with its result, and nothing is called done with it. |
| [`thinking`](../crates/chuck-runtime/tests/thinking.rs), [`thinks`](../crates/chuck-ui/tests/thinks.rs) | An honest thought of 400,000 letters. Thoughts that go round in circles, say the same in new words, or turn into word salad; one that never finds its way; one longer than a reply; a line that breaks in the middle; somebody speaking into it. | The honest one is heard to its end, asked for once, with nothing thrown away. The others are brought back to where they made sense and go on from there. What you say is heard at once. In the window the newest lines are shown, none cut, and Stop stops it. |
| [`keys`](../crates/chuck-ui/tests/keys.rs), [`effort`](../crates/chuck-ui/tests/effort.rs) | Chuck without a mouse: every key on the help page. And how hard it thinks, set by button, key, mouse, command and in Settings. | Each key does what the page says and none reaches through an open dialog; all five say the same, and the next job goes by it | |
| [`plans`](../crates/chuck-ui/tests/plans.rs), [`jobs`](../crates/chuck-runtime/tests/jobs.rs) | "Plan it first" with an AI that can't wait: it writes files, runs commands and stops services while it should only plan. The yes comes as a button, as a word, while it still plans, or after the conversation was closed and opened again. | Before the yes nothing is changed and nobody is asked; after it the plan is done, all of it, once | |
| [`branches`](../crates/chuck-ui/tests/branches.rs), [`inbox`](../crates/chuck-ui/tests/inbox.rs) | One conversation goes on in two and in three, also while a job is at work in it; a watcher's report is read, answered and taken away while the next one comes. | Each knows what was said up to where it left the first and nothing after it, and the first stays as it was | |
| [`bench`](../crates/chuck-runtime/tests/bench.rs), [`trying`](../crates/chuck-ui/tests/trying.rs) | `chuck bench` with an AI that does everything right, one that does nothing and says it did, one that does too much, and one that refuses the key. | Every job is judged by what is in the files: 12, 0 and 0 of 12, and the reason why | |
| [`narrow`](../crates/chuck-ui/tests/narrow.rs) | The window at 130 widths, up and down, with a job at work and the longest names in the row below the message box. | Everything fits, to the pixel. `vandal` *found:* between 560 and 605 it needed a few more | |
| [`too_late`](../crates/chuck-tools/tests/too_late.rs) | Commands that begin in the very moment Chuck closes, again and again. | None of them outlives it. *It began with* `monkey`, on GitHub's slow computer | |
| [`call`](../crates/chuck-ui/tests/call.rs) | A whole call with a voice that takes its time: an answer with lines across, lists and a table, notes on the way, a job that has to stop, and somebody who speaks into it. | Every sentence is read, once, in its turn, and it falls silent when you speak. *It began with* a call that read only the first part | |
| [`along`](../crates/chuck-ui/tests/along.rs) | "Start the screen recording and solve the puzzle", said in a call. While a long command runs: a cough, "how far are you?", "remember what site Wordle is on and play it there when I ask", "try slate instead"; at the end his own voice from the loudspeaker, and "no, wait" in the middle of his answer. | All of it is answered before that command is over. Wordle is kept and not begun, though the AI wants to; the change reaches the work, the rest doesn't; he isn't stopped by himself, and stops for you | |
| [`benchmark`](../crates/chuck-web/tests/benchmark.rs) | Chuck's hands on the 68 web pages of [the benchmark](../benchmark/README.md), as they are written, and the hard ones with other names and numbers too, and its 84 jobs held against themselves. | Every room is solved and nothing in it harmed. Each job lets the right way pass and catches the usual mistake, the one that does nothing, and the one that cheats | `BENCH_SEED=1,2,3` |
| [`orders`](../crates/chuck-runtime/tests/orders.rs) | "Remember … and play it when I ask", to an AI that answers "I'll play it", and to one that begins again and again. | It is kept, nothing runs, and nobody tells the AI to go on | |
| [`keeps_up`](../crates/chuck-ui/tests/keeps_up.rs) | A puzzle is solved in two seconds, with a sentence at each step and a loudspeaker that takes as long as a real one. | On a call he says one sentence when he begins, is silent while he works, and tells the result when it is there |
| [`interrupts`](../crates/chuck-ui/tests/interrupts.rs) | A call: a cough in the middle of his sentence, and then somebody who speaks. What the loudspeaker plays is written down ten times a second. | He falls silent at both within a third of a second; after the cough he goes on from there, for somebody he stays silent |
| [`promises`](../crates/chuck-ui/tests/promises.rs) | A call in which the AI says "I'll see what's been reported on him" and passes it on to nobody, twice; and "very good", which is no job. | What he promised begins, and he tells what came of it; for praise nothing begins |
| [`stage`](../crates/chuck-device/tests/stage.rs), [`trial`](../crates/chuck-runtime/tests/trial.rs) | A real little game is played with real keys: it crashes on one, hangs on another, leaks on a third, and a rock comes that has to be jumped over. | Every key arrives once and in order; the crash comes with its line and is gone after the fix; the reflex jumps in time; in a sandbox, too | |
| [`asks.txt`](../crates/chuck-runtime/src/skills/asks.txt) | More than 1,700 things people ask, as they type them, a good part written after the rules were. | Each gets the one skill it is about, and "is the exam table empty?" none | |
| [`kde`](../crates/chuck-device/tests/kde.rs) | A real KWin on Wayland, with a window behind another one, and a game whose window is covered and put away (by hand: `CHUCK_KDE=1`). | It is seen, brought to the front and typed into, every letter as on a Croatian keyboard, with no question asked. The game goes on drawing 60 pictures a second, and every key reaches it. | |
| [`rhythm`](../crates/chuck-voice/tests/rhythm.py), [`english`](../crates/chuck-voice/tests/english.py), [`cited`](../crates/chuck-voice/src/cited.rs) | Sentences of every kind, and a made-up voice that pauses in the wrong places; words and names that are said in two ways; about ninety ways to name a source. | A pause at every mark, as long as it should be, and none anywhere else; the right sounds; no source is read, and no word that isn't one is left out | |
| [`moving`](../crates/chuck-runtime/tests/moving.rs), [`packed`](../crates/chuck-ui/tests/packed.rs) | Chuck is packed on one computer and brought in on another that has things of its own, twice, with keys and without, with wrong passwords, damaged files, and one made to do harm. Then all of it by hand in the window. | What was packed is there, what was there still is, no key can be read in the file, and nothing gained access or runs by itself | |
| [`really`](../crates/chuck-runtime/tests/really.rs), [`done`](../crates/chuck-ui/tests/done.rs) | An AI that wants to be done: its check only prints "ok", the test in its way is gone, the button on its page does nothing, its calculator says that 1 and 2 are 12. | None of it is done before it works, and what nobody tried is told. The goals are ticked off one by one, and one that breaks again isn't reached. *It began with* a workout tracker that was "ready", and whose Add did nothing | |
| [`goals`](../crates/chuck-ui/tests/goals.rs) | Goals of one word and of many lines, folded and unfolded, in a side as narrow as it goes. | Each is as high as its words, also where GTK reckons differently. *It began with* a picture of a tall empty box | |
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
- BusyBox's `find -exec rm` and `xargs rm` use an `rm` of their own, so on Alpine nothing of that was kept.
- `git commit && git push` in one command would have published a key that a push by itself was stopped for.
- What you saved while a command of Chuck's was running was taken for its own work, and could be written over.
- A reply that broke off in the middle of a command, and an AI that began again instead of going on: both were glued into one
  command, and that one ran.
- A question in a long conversation threw the view to the very top.
- Some long replies took minutes to read, and the window would have stood still. Found by the first version of `tongues`.
- Without bash, no command ran at all, and `sudo` in a loop or after `find -exec` was never asked about.
- `ls;(…);ls` passed for a command that only looks, whatever stood in the brackets, and so did a program called `./ls`. The
  first version of `tripwire` fell over the old reader after 76 tries, and over the new one after 20,000: to a shell a
  no-break space is no space.
- "On 24 december next year" was set for every year.
- Stop didn't reach what ran as root.
- `rm -rf build`, and `cp -r src .` in the next line: together that was "deletes everything here", and a job where nobody could say
  yes stopped. The first run of `chuck bench` found it.
- What was tested here was an older GTK than the one on many desks: with the newest, a goal stood in a tall empty box. The window is tried with both now.
- Ubuntu 24.04 forbids the sandbox Chuck uses, and commands failed there. The tests hadn't shown it, because on GitHub they began by switching that
  off. Now a job runs with a sandbox that is refused, and the remedy Chuck names is tried on a real Ubuntu 24.04 at every push.
- On a slow disk, with several Chucks at work, one could wait for its turn in vain, write all the same, and a reminder or a cost of
  another was gone. A slow day of GitHub's own computers found that one.

## What they don't show

- **How good the AI's work is.** They show that Chuck does its part. Judgement comes from the model.
- **Real AI services.** No test has a key, so what a service does differently from its documentation shows only in use.
  That is how 19.8.0 came to show commands as answers: the tests knew one spelling of DeepSeek's format, and the model used another.
  `chuck bench` closes that gap where you are: twelve small jobs with the AI you use, your key, and every word written down.
- **Your computer.** They run on Ubuntu, with a virtual screen and X11. Eleven other systems were tried from their container images,
  which has no real hardware, boot or services in it. Wayland, real graphics cards, printers, phones and
  sound cards are tried by hand at best, or not at all.
- **Microsoft Office.** Nobody has opened Chuck's documents in it as part of a test.
- **That there are no more mistakes.** There are. If you find one, [say so](https://github.com/the-priest/ChuckNorris/issues).

Nobody outside the project has checked Chuck. It is no replacement for the safeguards where somebody could get hurt.

## Looking at his hands on a page

What the AI would read after each step on a page, without an AI: action lines from a file, turns parted by an empty line.

```bash
cargo run -p chuck-web --example hands -- https://example.com turns.txt
```

## Looking at the game harness by hand

What the AI hears when it plays a program, without an AI: replies from a file, parted by lines of `=====`.

```bash
cargo run -p chuck-runtime --example harness -- ~/games/lantern replies.txt
```
