# Chuck on Windows, natively

Chuck for Windows 10 and 11 itself, without WSL: his window, his voice, and his hands on the mouse and the keyboard. An early one: he
works, and parts are still to come. In PowerShell or Terminal:

```powershell
irm https://raw.githubusercontent.com/the-priest/ChuckNorris/chuck-on-windows/install-windows.ps1 | iex
```

It lives on the branch `chuck-on-windows`, is built, tested, published and updated apart from the others, and no Linux and no Mac ever gets it.
(The other way round as well: this one never takes theirs.) The well-worn way for Windows is still [Chuck in WSL](https://github.com/the-priest/ChuckNorris#windows).

## How far it is

Each of these is tried on a real Windows at GitHub, at every change:

| | |
|:--|:--|
| His window, opened on a Windows that has nothing else | works |
| Whole jobs from what is asked to what is there in the end: code, documents, the web, a browser, mail, undo | work: the tests of them pass, but for a handful that is being looked at |
| `chuck` in the terminal | works |
| Seeing the screen, reading what stands on it, mouse and keyboard | work |
| His voices, his own one too, and Windows' own until they are set up | work. How it sounds from your loudspeaker, and the microphone, nobody has tried yet: the computers at GitHub have neither |
| The installer, the Start menu, "Ask Chuck" on the right mouse button, updates | work |
| Trying out a program on a screen of its own | not yet: it opens on your desktop, and your mouse moves while he plays |
| Keeping commands in the project's folder (a sandbox) | not yet: until then he asks before what reaches outside, and a command could read what you can read |

If something is off, [tell us](https://github.com/the-priest/ChuckNorris/issues): `chuck doctor` says what he can see himself.

## How it is done

- Commands stay commands of `bash`: the one that comes with Git for Windows, which Chuck needs for his Undo anyway, so what the AI knows holds here too. PowerShell is there for what is Windows' own.
- What belongs together ends together: a *job object* does what a session of processes does on Linux.
- Everything that isn't the same goes through `chuck-win`, and what Windows can't do is written down there rather than left out in silence.
