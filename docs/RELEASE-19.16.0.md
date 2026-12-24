# Chuck 19.16: plan it first

**See it before it happens.** Press the map below the message box (or Alt+P, or say `/plan move the shop to PostgreSQL`), and Chuck looks at
everything the job touches and answers with a plan: what it found, the steps with the files each one changes, how it will be checked, and what
can go wrong. **Do it** carries it out. Anything else you say changes the plan.

Until your yes nothing is changed, and that isn't left to the AI's good will: while it plans, it runs locked as in "Look only". The tests give this
to an AI that can't wait, one that writes files and stops services anyway. In the terminal it is `chuck --plan "…"`.

**Two ways from the same place.** Right-click an answer, "Go on from here in a new conversation", and try the other idea there. The first
conversation stays as it is.

**Answer your watchers.** What a watcher or a scheduled job reports is drawn like an answer now, and **Reply** takes it up in a fresh conversation:
"yes, delete those logs".

Also in here, since 19.15: a terminal window may change its size while Chuck works and nothing is left behind on the screen; keys and other
endless words no longer freeze the window; Settings, menus and cards give their memory back when they close; and a damaged conversation keeps the name you gave it.

What it can't promise: a plan is an AI's plan. It has looked, but it can still be wrong about your project, so read the steps before you say yes.

Everything is in the [changelog](https://github.com/the-priest/ChuckNorris/blob/main/CHANGELOG.md).

Install or update:

```bash
curl -fsSL https://raw.githubusercontent.com/the-priest/ChuckNorris/main/install.sh | sh
```

If you have Chuck already, `chuck update` does the same. Settings, keys, conversations and memory stay.
