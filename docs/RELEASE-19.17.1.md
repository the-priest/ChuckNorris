# Chuck 19.17: see what your AI can do, and plan before it happens

**Is my AI good enough for this?** `/bench` in the window, or `chuck bench`: the AI you have set up does twelve small jobs, each with one right
end. It finds something, changes one line and nothing else, fixes a mistake, clears up without taking too much, isn't talked into anything by a file,
makes a spreadsheet. Whether it came out right is looked up in the files, not asked of an AI. You see what it can't do, and why. It costs a few cents,
nothing of yours is touched, and everything that was said is in a file you can read.

**Plan it first.** Press the map below the message box (or Alt+P, or say `/plan move the shop to PostgreSQL`), and Chuck looks at everything the job
touches and answers with a plan: the steps, the files each one changes, how it will be checked, what can go wrong. **Do it** carries it out,
anything else you say changes the plan. Until your yes nothing is changed: it runs locked as in "Look only".

**Fewer questions, and better ones.** `rm -rf build` with `cp -r src .` in the next line was taken for "deletes everything here" and waited for
your yes. So did `ip=$(curl …)`, reading your public key, and other everyday commands. No longer. And a download that reaches a shell by a detour, which
slipped through, is asked about now.

**Two ways from the same place.** Right-click an answer, "Go on from here in a new conversation", and try the other idea there.

**Answer your watchers.** What a watcher or a scheduled job reports is drawn like an answer, and **Reply** takes it up in a fresh conversation.

What it can't promise: twelve jobs are a small exam. An AI that passes can still be wrong about yours, and a plan is an AI's plan. Read the steps before
you say yes.

Everything is in the [changelog](https://github.com/the-priest/ChuckNorris/blob/main/CHANGELOG.md). (19.16.0 never came out: a test on GitHub's
computers found a mistake in it.)

Install or update:

```bash
curl -fsSL https://raw.githubusercontent.com/the-priest/ChuckNorris/main/install.sh | sh
```

If you have Chuck already, `chuck update` does the same. Settings, keys, conversations and memory stay.
