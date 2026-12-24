# Chuck 19.10: it looks before it leaps

Five things a careful person would do before letting an AI loose on a computer. Chuck does them now by itself.

- **What you changed stays.** Edit a file while Chuck works on it, or between two jobs: it sees what you changed, goes on from there, and
  never writes over it unread.
- **A web page can't talk it into sending your things away.** After Chuck has read what strangers wrote, anything that would send something
  from your computer to a place you never mentioned waits for your yes, and names the place.
- **No made-up packages.** AIs invent package names, and somebody registers them with a program in them. Chuck asks PyPI, npm, crates.io or
  RubyGems first. What doesn't exist is never installed. What is days old, or one letter off a well-known name, waits for your yes.
- **No keys in public.** A push that would publish a key, a password or an `.env` waits for your yes, and says what it found.
- **Half a command is never run.** A connection can break in the middle of a reply, and half of `rm -rf ~/old/cache` is `rm -rf ~/old`. What
  arrived of it is thrown away, and the AI writes it again, whole.

"No limits" still means no questions. And if you use Chuck at home for ordinary things, you will hardly ever see one of these.

Also new: replies that a server hands out in an odd shape are read now, where Chuck saw nothing before. A bad connection doesn't end a job.
The installer closes only the window of the Chuck it replaces. New versions reach you sooner, because they are tested in less time.

Install or update:

```bash
curl -fsSL https://raw.githubusercontent.com/the-priest/ChuckNorris/main/install.sh | sh
```

If you have Chuck already, `chuck update` does the same. Settings, keys, conversations and memory stay.

## Good to know

- These guards read commands and scripts. They aren't a wall: a program can hide what it does. What stands in the way of what, and where it
  ends, is in [SECURITY.md](https://github.com/the-priest/ChuckNorris/blob/main/SECURITY.md).
- An AI does the thinking, and it can be wrong. Look over anything that matters, and keep backups.
- The tests have no key for a real AI service.
