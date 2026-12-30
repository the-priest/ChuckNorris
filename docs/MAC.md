# Chuck on Mac

Chuck for a Mac's Terminal, to try out. Chuck is made for Linux; this is an extra on a branch of its own, `chuck-on-mac`,
and nobody uses it every day. There is no window, only `chuck` in the Terminal.

```bash
curl -fsSL https://raw.githubusercontent.com/the-priest/ChuckNorris/chuck-on-mac/install-mac.sh | sh
```

`chuck update` brings a newer one, and `chuck` says in its chat when there is one. Each is tested on a real Mac before it is
put out, and its checksum is looked at before it takes the old one's place.

Or built from the source, with [Rust](https://rustup.rs) and Apple's command-line tools (then `chuck update` puts the ready-made one in its place):

```bash
cargo install --git https://github.com/the-priest/ChuckNorris --branch chuck-on-mac chuck --no-default-features --locked
```

Then `chuck setup`, and `chuck chat`. It wants git, which comes with Apple's command-line tools.

What is missing here:

- **No sandbox.** Nothing keeps a command inside of its folder, or away from your keys. `chuck access ask` makes him ask before anything is changed, and is the better choice on a Mac.
- **Nothing as root.** Where `sudo` is needed, he gives you the command.
- **No mail and no calendar.** He can write the mail for you, and you put it into your program.
- **No hands on the desktop**, no computer of his own to try programs on, and no `chuck watch` that starts by itself.
- **`rm` in a command can't be undone.** What he changes in a project can, as everywhere: `chuck rewind`.
