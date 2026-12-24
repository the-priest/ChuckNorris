# Chuck 19.9: it runs what the AI means

**Commands shown instead of run: fixed.** With DeepSeek V4.1 Flash, 19.8 could answer with something like
`<｜｜DSML｜｜ invoke name="bash">`, or with a few code blocks, and then stop. Those were commands, written in a way Chuck
didn't know. It had nothing to do with your folder or your Linux.

- Chuck now reads 56 ways of writing a command, those of every well-known model among them, also when they come out damaged.
- A way nobody has seen yet isn't taken for an answer either. The AI hears that nothing ran, and you don't see it.
- An AI that keeps getting it wrong is stopped. Its broken replies are thrown out and it is told in plain words how it is
  done. If that doesn't help, the job ends and says why.
- "I've restarted it", when nothing was restarted, goes back to the AI. So do empty replies and promises.
- An old conversation that has such an answer in it goes on well.

Install or update:

```bash
curl -fsSL https://raw.githubusercontent.com/the-priest/ChuckNorris/main/install.sh | sh
```

If you have Chuck already, `chuck update` does the same. Settings, keys, conversations and memory stay.

## Good to know

- An AI does the thinking, and it can be wrong. Look over anything that matters, and keep backups.
- The tests have no key for a real AI service. They play all these ways of writing back to Chuck, the two that were
  reported word for word. If you see a command where an answer should be, please
  [say so](https://github.com/the-priest/ChuckNorris/issues).
