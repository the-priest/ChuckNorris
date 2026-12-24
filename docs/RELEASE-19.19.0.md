# Chuck 19.19: name a file, and it's there

**Type `@`** in the message box and the files of the folder you work in come up, the last changed ones first. A few letters are enough. What is in the
file goes along with your words, so Chuck starts with it read. `@src/app.py:40-80` for some lines, `@src/` for a folder, `@shot.png` for a picture,
`@~/notes.txt` for something elsewhere. It works while Chuck is busy, too, and in a terminal (Tab finishes the name). Files with logins in them never go
along.

**"Ask Chuck" on the right mouse button** of a file or folder, in Dolphin, Files (Nautilus), Nemo, Caja, Thunar and PCManFM. The window opens in the project
they belong to, with their names in the message box. In a terminal: `chuck .`, or `chuck report.pdf data.csv`.

**What an edit broke is told at once.** When a change leaves a file that can't be read any more (a bracket too few, a comma too many, in 15 kinds of
files), the AI hears it with the result of that very edit, with the line, and not many steps later. A job can't end with a file it broke like that.

**Ctrl+D in a terminal while Chuck works** used to do nothing. Now Chuck leaves when the job is done.

What it can't promise: "can be read" isn't "is right". Whether a program does what it should, only its tests show, and Chuck runs those as before.

Everything is in the [changelog](https://github.com/the-priest/ChuckNorris/blob/main/CHANGELOG.md).

Install or update:

```bash
curl -fsSL https://raw.githubusercontent.com/the-priest/ChuckNorris/main/install.sh | sh
```

If you have Chuck already, `chuck update` does the same. Settings, keys, conversations and memory stay.
