# Chuck 19.13: think harder, write longer, look closer

**You decide how hard it thinks.** Auto, Off, Low, Medium, High or Max, at the new button beside the model's name. Auto thinks where it
pays. High and Max think before every single step: slower, dearer, and better at hard work. `/effort max`, `chuck effort` and
`chuck run --effort max` do the same.

**It writes as much as the job needs.** Fifty thousand lines in one file, or a whole code base in one go. An AI's reply has a limit; Chuck
saves what there is and has it go on from the very next line, as often as it takes. No file counts as done while half of it is missing.

**Pictures, the way you'd expect.** Copy a screenshot, press Ctrl+V anywhere in the window, send it. Click any picture in a conversation and it
fills the window: go nearer, move it, go to the next, copy it, save it. Screenshots that are too big for the AI are made smaller for it;
before, they were dropped without a word.

**Calmer and smoother.** The goals on the right say in plain words what is reached and what is checked once more. Whatever opens slides
open. The keys you know from other programs work. And there is only one Chuck in the title bar, on KDE as well.

Also new since 19.11, in versions that never got a page of their own (each failed one of its tests on GitHub's machine, and was put right):

- The other mouse button over an answer: open or copy a link, copy a table for a spreadsheet, read it aloud, change your message and send it again.
- What you open on the right stays open while a command runs. Settings opens at once.
- Letters that arrive damaged from the AI's service don't stay in your files unnoticed.
- A voice set-up that was cut short repairs itself, and closing the window ends everything it started.

Everything is in the [changelog](https://github.com/the-priest/ChuckNorris/blob/main/CHANGELOG.md).

Install or update:

```bash
curl -fsSL https://raw.githubusercontent.com/the-priest/ChuckNorris/main/install.sh | sh
```

If you have Chuck already, `chuck update` does the same. Settings, keys, conversations and memory stay.

## Good to know

- More thinking costs more and takes longer. DeepSeek itself knows three depths (low, high, max), so there Medium is sent as high; it only
  thinks less often.
- The tests write their 50,000 lines with a stand-in for the AI. They have no key for a real service, so how good such a file is depends on
  the model you use.
- An AI does the thinking, and it can be wrong. Look over anything that matters, and keep backups.
