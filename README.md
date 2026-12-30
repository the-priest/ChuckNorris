<div align="center">

<a href="https://the-priest.github.io/ChuckNorris/"><picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/readme/banner-dark.webp">
  <img src="docs/readme/banner-light.webp" alt="Chuck. Say what you need. Your computer does it." width="100%">
</picture></a>

<br>

# Chuck on Mac

**An assistant that really uses your Mac, in the Terminal. Free and open source.**<br>
Say it in your own words. Chuck looks, does the work, tries it out, and tells you plainly what it did.

[![runs on](https://img.shields.io/badge/this_branch-Mac-B47B0F?style=for-the-badge&labelColor=161513)](#get-chuck-on-mac)
[![tests](https://img.shields.io/github/actions/workflow/status/the-priest/ChuckNorris/mac.yml?branch=chuck-on-mac&label=tested%20on%20a%20Mac&style=for-the-badge&labelColor=161513&color=B47B0F)](https://github.com/the-priest/ChuckNorris/actions/workflows/mac.yml)
[![licence](https://img.shields.io/badge/free-MIT-B47B0F?style=for-the-badge&labelColor=161513)](LICENSE)

</div>

> [!IMPORTANT]
> **This branch is only for Macs.** For Linux and Windows, go to [the main page](https://github.com/the-priest/ChuckNorris). The two are built, tested,
> published and updated apart from each other: no Mac ever gets the one for Linux, and no Linux the one for Macs.

## Get Chuck on Mac

**1.** Open **Terminal** (press Cmd+Space, type *Terminal*), and paste this. It takes the one for your Mac, with an Apple or an Intel processor:

```bash
curl -fsSL https://raw.githubusercontent.com/the-priest/ChuckNorris/chuck-on-mac/install-mac.sh | sh
```

**2.** Open a new Terminal window, and give him an AI to think with. You need a key from one of the services it lists; [SiliconFlow](https://siliconflow.com) with DeepSeek V4.1 Flash is what he is tuned for:

```bash
chuck setup
```

**3.** Tell him what you need, or talk with him:

```bash
chuck "sort the pictures in my Downloads by year"
```

```bash
chuck chat
```

`chuck update` brings the newest version for Macs. `chuck help` shows the rest.

> [!NOTE]
> The first version is being tested on a real Mac right now. Until that has passed, step 1 says that there is nothing to download yet.

## What he does on a Mac

- **Files and documents**: Word, Excel, PowerPoint and PDF, made, changed and read; tidying folders, turning files into others.
- **Code**: finds his way in a project, changes it, runs the tests, and opens in a browser what he built.
- **The web**: searches, reads the pages, and answers with links and dates.
- **Other machines**: Linux PCs and servers, over SSH.
- **Undo**: `chuck rewind` takes back what he changed in a project.

## What is missing

It is young, and has less in it than the one for Linux. There is **no window**, only the Terminal; **no sandbox**, so `chuck access ask` is the better choice here: he
asks before he changes anything; **no `sudo`**: where it is needed he gives you the command; and **no hands on the desktop**. [All of it](docs/MAC.md).

Something is wrong? `chuck doctor` looks, and [here you can say so](https://github.com/the-priest/ChuckNorris/issues).

---

[Chuck on Mac, in full](docs/MAC.md) &nbsp;·&nbsp; [The guide](docs/GUIDE.md) &nbsp;·&nbsp; [What's new](CHANGELOG.md) &nbsp;·&nbsp; [Security](SECURITY.md) &nbsp;·&nbsp; [Chuck for Linux and Windows](https://github.com/the-priest/ChuckNorris)
