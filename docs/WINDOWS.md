# Chuck on Windows, natively

**Not ready: there is nothing to install from this branch yet.** Until there is, Chuck runs on Windows through WSL, with one line:
[how](https://github.com/the-priest/ChuckNorris#windows).

This is to become a version of its own for Windows 10 and 11, without WSL: `Chuck.exe` with his window, his voice, and his hands on
the mouse and the keyboard. It is only on the branch `chuck-on-windows`, is built, tested, published and updated apart from the
others, and no Linux and no Mac ever gets it. (The other way round as well: this one never takes theirs.)

## How far it is

| | |
|:--|:--|
| All of his parts, the window included | build |
| The core, the connection to the AI, documents, running commands, undo, the web, code, mail | tested on Windows, nearly all of it passes |
| Knowing which paths a command reaches, and where Windows and its programs keep passwords | tested on Windows |
| Schedules, the voice's engine, other devices, the work itself, `chuck` in the terminal | being tested |
| Seeing the screen, mouse and keyboard | being tested |
| His window | being tried out |
| The loudspeaker and the microphone | to do |
| Keeping commands in the project's folder (a sandbox): until then he asks | to do |
| The installer, the Start menu, updates of its own | to do |

## How it is done

- Commands stay commands of `bash`: the one that comes with Git for Windows, which Chuck needs for his Undo anyway, so what the AI knows holds here too. PowerShell is there for what is Windows' own.
- What belongs together ends together: a *job object* does what a session of processes does on Linux.
- Everything that isn't the same goes through `chuck-win`, and what Windows can't do is written down there rather than left out in silence.
