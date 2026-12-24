**The voice reads like a person now.** It no longer reads sources: `(Reuters, BBC)`, `[1]`, "Source: …" and web addresses stay on the screen. It pauses where a person does, and as long:
a little at a comma, longer at a full stop, longest between two paragraphs. Hundreds of words it said wrong are right ("skies" was "skeez"). On computers with Python 3.14, such as Arch,
none of the earlier work on this had ever arrived, because an older voice engine was installed there without a word. It works the same everywhere now.

**A call reads the whole answer**, not only what stands above the first line across. Small tables, too. Say something, and it stops to listen.

**Take Chuck with you.** Settings › About › Another computer: settings, conversations, memory, how-tos, devices and schedules in one file, for another computer or as a backup. API keys go
along only if you want, and then the file is closed with a password.

**The big empty box under Goals** is gone. Only the newest GTK drew it, and Chuck was tested with an older one. It is tested with both now.

**On Ubuntu 24.04 and what is built on it** (Mint 22, Pop!_OS, Zorin OS 18) commands failed when Chuck was set to ask or to stay in its folder, because the system forbids the sandbox it uses.
They run now, and `chuck doctor` names the one line that allows the sandbox.

**Times are understood as you mean them.** "On 24 december next year" was set for every year, "in a month" for every month, "monday, wednesday and friday at 18" only once. All of that is right now, and "in 2
weeks at 9", "a week from friday" or "christmas eve at 18:00" work, too.

**Safer.** Some oddly written commands passed for ones that only look, and ran without a question. That is closed, and a new test throws tens of thousands of random ones at it, in five shells.

A folder somebody sent you can have git start a program as soon as anybody looks at it: Chuck asks first.

**An answer could stay unseen** when the AI wrote it only into the note that ends a job. It is there now.

(19.22.0 and 19.22.1 never came out: one of the tests was too impatient for GitHub's slow machine.)

What it can't promise: the voice was measured, and a program that writes down what it hears understood it almost word for word, but no jury of people listened to it. It is best in English.

In a terminal: `chuck export`, `chuck export --keys`, `chuck import FILE`.

Everything is in the [changelog](https://github.com/the-priest/ChuckNorris/blob/main/CHANGELOG.md).

Install or update:

```bash
curl -fsSL https://raw.githubusercontent.com/the-priest/ChuckNorris/main/install.sh | sh
```

If you have Chuck already, `chuck update` does the same. Settings, keys, conversations and memory stay.
