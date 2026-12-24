# Chuck 19.14: it moves

**The window is alive now.** Send your first message and the box you typed it in glides down to its place. Go to another conversation and
one melts into the other, while the mark in the list slides to the one you chose. Menus open softly, buttons give a little under the
finger, Stop slides in when there is something to stop, and a light passes over the line that is being worked on. Change from dark to
light and the colours melt.

It is quick, and it never makes you wait: whatever you click is in its new place at once, and only the picture follows. If you switched
animations off on your desktop, nothing moves here either.

**Finer to look at.** Buttons and cards have a thin edge of light, lists fade out where they go on, Send is quiet until there is something to
send, and "Done" gets its tick a moment after the card is there.

**Steadier on slow computers.** What you open in a conversation now stays under your hand, however long the computer needs to paint it. Before,
a slow one could be taken to the end of the conversation half a second later.

**Quicker with a lot of code.** Writing down a huge code base takes up to a third less of Chuck's own time.

**Two that kept something from working at all.** With a user name of 15 letters or more, other computers couldn't be reached over ssh, and where
temporary files are kept in a folder with a long name, the browser didn't start. Both work now.

**Undo knows which repository it was.** When one in your project had been deleted and cloned anew at the same place, going back could give the
old files the new one's history. It gives back the right one now.

**A job that was cut off goes on where you see it.** If Chuck was killed in the middle, or the computer went off, open the conversation:
it says so, and "Keep going" carries on from the last step. The terminal version also remembers later what you told it while it
worked.

Everything is in the [changelog](https://github.com/the-priest/ChuckNorris/blob/main/CHANGELOG.md). What came just before, thinking effort,
fifty thousand lines in one go, pictures full screen and pasted screenshots, is on the
[page of 19.13](https://github.com/the-priest/ChuckNorris/releases/tag/v19.13.2).

Install or update:

```bash
curl -fsSL https://raw.githubusercontent.com/the-priest/ChuckNorris/main/install.sh | sh
```

If you have Chuck already, `chuck update` does the same. Settings, keys, conversations and memory stay.

## Good to know

- The movement was looked at picture by picture, and without a graphics card. On a computer that paints few pictures a second it moves in
  fewer steps, and still ends where it should.
- An AI does the thinking, and it can be wrong. Look over anything that matters, and keep backups.
