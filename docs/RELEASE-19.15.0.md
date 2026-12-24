# Chuck 19.15: see what it changed

**`chuck diff` shows what a job did to a folder**, line by line and in colour: what went, what came, which files are new. In `chuck chat` it is
`/diff`, as it already was in the window; the terminal could only put everything back unseen. Written to a file it is a patch that `git apply` takes.

**A menu can't crash the window any more.** With a right-click menu open, pressing the button beside it and letting go outside the window
left GTK with a pointer to a menu that was gone, and the window closed at its next change. Nothing you had written was lost, but it
should never have happened. If your window ever vanished after a right click, that was it.

**Tested with a real hand.** That one came out when a program was given a real mouse and a real keyboard and let loose on the window: clicks, drags,
the wheel, keys and sudden changes of size, thousands of them, at random. It's one of Chuck's own tests now, and every version has to stand it.

It also found that in every conversation but the first the keyboard could stay in the right side after you had put that away, and
that the left side was squeezed to a few pixels for a moment when the window got narrow in one go. Both are put right.

Everything is in the [changelog](https://github.com/the-priest/ChuckNorris/blob/main/CHANGELOG.md). What came just before, a window that moves,
is on the [page of 19.14](https://github.com/the-priest/ChuckNorris/releases/tag/v19.14.1).

Install or update:

```bash
curl -fsSL https://raw.githubusercontent.com/the-priest/ChuckNorris/main/install.sh | sh
```

If you have Chuck already, `chuck update` does the same. Settings, keys, conversations and memory stay.
