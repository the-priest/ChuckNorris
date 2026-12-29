**Chuck was put beside another agent with the same AI, on tests of real work. What he lacked is built in.**

- **After a crash he goes on where he was**, and does nothing twice: `chuck continue "go on"`.
- **Yesterday's work can be taken back, too.** "Put it all back as it was" works in a new conversation, file by file.
- **`chuck continue "and now in blue"`** goes on with the last conversation in a folder.
- **`chuck run` in a script gives the answer and nothing else.**
- **He begins sooner**, and "the fish is 15.50 from now on" is done, not only remembered.
- **On web pages** he marks exactly the words you mean, takes several of a list at once, and types where pasting is forbidden.

**[A benchmark for every agent](https://github.com/the-priest/ChuckNorris/blob/main/benchmark/README.md).** 152 tests from real work, 54 of them brutal: a service that goes down after a deployment, a password that has to vanish from a history, a PIN pad whose keys change places. One command, a dashboard, and a page to share that shows what an agent can do, what it broke, and what it is missing.

Everything is in the [changelog](https://github.com/the-priest/ChuckNorris/blob/main/CHANGELOG.md).

Install or update:

```bash
curl -fsSL https://raw.githubusercontent.com/the-priest/ChuckNorris/main/install.sh | sh
```

If you have Chuck already, `chuck update` does the same. Settings, keys, conversations and memory stay.
