# Chuck 19.7: on every Linux

**It runs on whatever Linux you have.** Alpine, Void, CentOS 7, Rocky, Debian 11, Ubuntu 20.04, openSUSE Leap: where the
system is too old for the window, or lacks what it needs, the window brings its own (40 MB, fetched once). For 32-bit PCs,
every Raspberry Pi and RISC-V boards there is `chuck` in the terminal, one file that needs nothing installed. The installer is
plain `sh`, knows 19 package managers, and says in one sentence what went wrong when something does. bash, systemd and `sudo`
aren't needed: `doas` or root's password will do.

**The conversation stays where it is when Chuck asks you something.** In a long one, a question or the field for a password
threw it to the very top. Now it doesn't move by a pixel. When you are reading further up, the button at the bottom says
"Chuck asks you something" and takes you there, ready to type.

**Being root is sturdier.** `sudo` in a loop, a pipe or `find -exec` is seen, and you're asked once. A wrong password is
asked for again. Stop reaches what runs as root. Removing what the system needs to start (the kernel, the C library, the
bootloader …) waits for your yes, with any package manager.

**A new README** that says in everyday words what Chuck is good for, and
[a guide](https://github.com/the-priest/ChuckNorris/blob/main/docs/GUIDE.md) with everything else.

Install or update:

```bash
curl -fsSL https://raw.githubusercontent.com/the-priest/ChuckNorris/main/install.sh | sh
```

If you have Chuck already, `chuck update` does the same. Settings, keys, conversations and memory stay.

## Good to know

- An AI does the thinking, and it can be wrong. Look over anything that matters, and keep backups.
- Chuck starts with full access to your computer and asks before what can't be taken back. One click makes it ask
  before every change.
- The distributions were tried from their container images, and ARMv6, ARMv7 and RISC-V in an emulator, not on real devices.
  If yours gives trouble, [say so](https://github.com/the-priest/ChuckNorris/issues).

Everything that changed is in the [changelog](https://github.com/the-priest/ChuckNorris/blob/main/CHANGELOG.md).
