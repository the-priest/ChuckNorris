**Chuck in a Mac's Terminal, to try out.** Chuck is made for Linux, and nothing changes there. On a Mac this builds him:

```bash
cargo install --git https://github.com/the-priest/ChuckNorris chuck --no-default-features --locked
```

There is no window, no sandbox and no `sudo` on a Mac: [what there is and what isn't](https://github.com/the-priest/ChuckNorris/blob/main/docs/GUIDE.md#on-a-mac).

**On every system: what empties a Mac's disk is known as that**, also when Chuck looks after a Mac over SSH. `diskutil eraseDisk` and its like, `newfs_*`, `tmutil delete`, and deleting `/System`, `/Library`, `/Users` or `~/Library` wait for your yes.
