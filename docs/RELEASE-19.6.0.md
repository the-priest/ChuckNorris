# Chuck 19.6: skills, and nothing gets lost

**Skills.** 55 how-tos are built in, about the computer (no sound, no Wi-Fi, won't start, a full disk …), code, thinking
something through, writing, and everyday things. Chuck reads the one that fits by itself. You start one with `/` and its
name: `/debugging the login test fails`. Many rest on the most used skills there are, rewritten for Chuck;
[NOTICE.md](https://github.com/the-priest/ChuckNorris/blob/main/skills/NOTICE.md) says whose work.

It is the open format that Claude Code, Codex and Cursor use. What you have there works here at once, and more come from
GitHub: `chuck skills add obra/superpowers`, or Settings › Skills. A stranger's skill is looked at first, and Chuck warns
of what shouldn't be in one.

**Type `/`** and every command and skill comes up in a list.

**Nothing gets lost.** What a job deletes or writes over outside a project is kept for 30 days: **Bring back** on the
right, or `chuck kept`. Undo gives a project back byte for byte, with links, rights and the git repositories in it.
Before a database, a container's data or a force push, Chuck asks.

**Your spending limits hold for every model**, also for one whose price Chuck doesn't know.

**Tested harder.** Files destroyed in every way we could think of and brought back, a terminal with a full disk and no
home, a window used at random, by nobody who knows how it is meant. What that found is fixed, and
[docs/TESTING.md](https://github.com/the-priest/ChuckNorris/blob/main/docs/TESTING.md) says what it was, and what tests can't show.

Install or update:

```bash
curl -fsSL https://raw.githubusercontent.com/the-priest/ChuckNorris/main/install.sh | bash
```

If you have Chuck already, `chuck update` does the same. Settings, keys, conversations and memory stay.

## Good to know

- An AI does the thinking, and it can be wrong. Look over anything that matters, and keep backups.
- Chuck starts with full access to your computer and asks before what can't be taken back. One click makes it ask
  before every change.
- The warnings about a stranger's skill know patterns. A clever text gets past them, so read what you let in.

Everything that changed is in the [changelog](https://github.com/the-priest/ChuckNorris/blob/main/CHANGELOG.md).
