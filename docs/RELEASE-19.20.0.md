# Chuck 19.20: your services, as tools

**Notion, Todoist, Canva, Calendly, GitLab, Stripe** and many others have tools made for AIs (the open standard is called MCP). Chuck can use them now, and it
takes three clicks: Settings › Tools › Choose, then sign in with your browser. You do that at the service itself, so Chuck never sees your password. Any other
server goes in by its address or its command, and what Claude, Cursor or VS Code already know here can be taken over.

Until now this took a file written by hand, and servers on the web didn't work at all.

**You see what each one can do**, and which of its tools only read, which may change things and which say they destroy something. With Full access you are
asked before the last kind, with Asks first before every change.

**It looks after itself.** A server that ended or couldn't be reached is started again with the next job, and a sign-in is renewed by itself. Pictures that a tool
gives back are really looked at.

**And it asks before more of what nothing brings back**: restarting the computer while things are open, deleting backups, syncing in a way that deletes on the other side,
a saved Wi-Fi network, emptying the trash. Updates on Debian and Ubuntu no longer break off half way at a settings file you had changed: yours stays.

In a terminal: `chuck mcp add notion`, `chuck mcp services`, `chuck mcp`.

What it can't promise: a tool says itself whether it only reads or destroys something, and Chuck can't check that. It was tried with Google's real servers as far as one
gets without an account, and otherwise with stand-ins. The addresses of the well-known ones come from a public list and weren't each signed in to. If one doesn't
work for you, please [say so](https://github.com/the-priest/ChuckNorris/issues).

Everything is in the [changelog](https://github.com/the-priest/ChuckNorris/blob/main/CHANGELOG.md).

Install or update:

```bash
curl -fsSL https://raw.githubusercontent.com/the-priest/ChuckNorris/main/install.sh | sh
```

If you have Chuck already, `chuck update` does the same. Settings, keys, conversations and memory stay.
