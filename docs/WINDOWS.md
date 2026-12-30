# Chuck on Windows, natively

**Not ready: there is nothing to install from this branch yet.** Until there is, Chuck runs on Windows through WSL, with one line:
[how](https://github.com/the-priest/ChuckNorris#windows).

This is to become a version of its own for Windows 10 and 11, without WSL: `Chuck.exe` with his window, his voice, and his hands on
the mouse and the keyboard. It is only on the branch `chuck-on-windows`, is built, tested, published and updated apart from the
others, and no Linux and no Mac ever gets it. (The other way round as well: this one never takes theirs.)

## How far it is

| | |
|:--|:--|
| What Windows does another way (files, programs, memory, clocks): `crates/chuck-win` | made |
| The core, the connection to the AI, documents (`chuck-core`, `chuck-model`, `chuck-office`) | builds |
| Running commands, searching, changing files (`chuck-tools`) | works, with a few loose ends |
| Undo and memory, the web and the browser, code, mail, tool servers | builds, being tested |
| Schedules, reminders and messages with the window closed; making a voice | builds, being tested |
| Other devices, the work itself | next |
| His window | to do |
| Seeing the screen, mouse and keyboard | to do |
| The loudspeaker and the microphone | to do |
| Keeping commands in the project's folder (a sandbox) | to do |
| The installer, the Start menu, updates of its own | to do |

## How it is done

- Commands stay commands of `bash`: the one that comes with Git for Windows, which Chuck needs for his Undo anyway, so what the AI knows holds here too. PowerShell is there for what is Windows' own.
- What belongs together ends together: a *job object* does what a session of processes does on Linux.
- Everything that isn't the same goes through `chuck-win`, and what Windows can't do is written down there rather than left out in silence.
