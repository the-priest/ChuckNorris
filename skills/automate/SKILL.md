---
name: automate
description: "Turn a chore into something that happens by itself: a script, a watched folder, a schedule, a hotkey. Use when the user does the same steps again and again or wants something done regularly."
license: MIT
metadata:
  title: Let the computer do it
  group: computer
  credit: Chuck
  hint: chores that do themselves
  when: automate, every day/every morning/every evening/every night/every week/every hour/every monday/each day/daily/weekly + by itself/automatically/do this/same steps/same thing, by itself/automatically/on its own + when i/whenever/every/drop in/new file, drop + in a folder/into a folder, same steps/same thing/by hand + every/again and again/every time/each time, watch + folder/this folder, macro, whenever/when/as soon as/each time/every time + new file/new pdf/new photo/new files/download/file + folder/lands/arrives/appears/drops, every friday/every monday/every sunday/every day at/every night/every hour/every morning/each night/each week/every month/once a day/once a week + zip/copy/send/download/run/upload/delete/clean/backup/put it/make/check
---

# Automating a chore

## Is it worth it?

Let them show or tell you the steps once, exactly. How often, how long, what goes wrong at times, who notices? Something done twice a year needs a checklist, not a program. Something that needs judgement ("which of these mails matter") is a ```routine``` that Chuck does; something that is always the same is a script. Often it's both.

## What starts it?

- **A time**: ```routine every sunday at 19:00: …``` when it takes thinking. For a script a systemd user timer, which catches up after the computer was off (`Persistent=true`); cron forgets.
- **A file that arrives**: ```daemon when ~/x changes: …```, or for a script a systemd `.path` unit, or `inotifywait -m -e close_write,moved_to`. **`close_write`, not `create`**: or you grab half a file.
- **A device**: a udev rule that starts a service. **A key**: a shortcut in the desktop's settings that runs the script. **Login, network up, before sleep**: systemd again.
- **A right click on files**: a script in `~/.local/share/nautilus/scripts/`, a service menu in KDE.

## The script

Do it by hand once with one real case, then write down what you did. Then make it safe:

- It may run twice, or in the middle of the last run, without harm: `flock -n`, look whether the result is there already, write to a temporary name and `mv` at the end.
- It never writes over or deletes the original. Done files go to `done/`, what failed to `failed/` with the reason.
- Fixed paths, not "where I happen to be". Under cron and systemd there is hardly a `PATH`, no screen, no password prompt.
- It says something **only when it matters**: `notify-send`, a mail, an ```daemon``` in the Inbox. Silence must mean "went well", so it has to report failure: `OnFailure=` in the unit.
- Keys in a file only they can read, never in the script.

As a systemd user unit: `~/.config/systemd/user/x.service` with `ExecStart=`, `x.timer` with `OnCalendar=`; `systemd-analyze calendar "Mon *-*-* 08:00"` shows when that is; `systemctl --user enable --now x.timer`; for running without anybody logged in `loginctl enable-linger`.

Clicking through a program's window by ```screen``` is the last resort: it breaks with the next update. Look first for a command, an export, an API.

## Prove it

Run it as it will really run: `systemctl --user start x.service`, a real file dropped into the folder, then with rubbish (empty file, name with spaces and umlauts, no network). Read `journalctl --user -u x`. Then wait for the first real run, or set the time to in two minutes.

Leave a note of five lines: what it does, where it is, how it's switched off, where it writes what it did.
