---
name: services
description: "Let a program or script start by itself, start again after a crash, and run at set times with systemd: units, timers, logs and why a service fails. Use when something should always run in the background."
license: MIT
metadata:
  title: Programs as services
  group: computer
  credit: Chuck
  files: "*.service, *.timer"
  errors: "failed with result 'exit-code', start request repeated too quickly, unit not found"
  when: "systemd service/systemd unit/systemd timer/systemctl/service file/unit file/journalctl, run/start/keep + script/program/server/bot/app + at boot/on boot/in the background/on startup/as a service/automatically at start/running forever/running after, service + failed/fails/wont start/keeps restarting/exited"
---

# Services with systemd

(One time or every day, and Chuck is to do it: ```routine``` or ```remind```. When the user signs in and it has a window: autostart, ```skill desktop```.)

## One for the user, or for the machine?

Own things: **user service**, no root, in `~/.config/systemd/user/`. It runs while they're signed in; `loginctl enable-linger` also without. For the whole computer, ports under 1024, before sign-in: `/etc/systemd/system/`, with a user of its own.

```
# ~/.config/systemd/user/bot.service
[Unit]
Description=My Discord bot
After=network-online.target

[Service]
WorkingDirectory=%h/bots/hello
ExecStart=%h/bots/hello/.venv/bin/python -u bot.py
EnvironmentFile=%h/.config/bot.env
Restart=on-failure
RestartSec=5

[Install]
WantedBy=default.target
```

`systemd-analyze --user verify bot.service`, `systemctl --user daemon-reload`, `systemctl --user enable --now bot`, `systemctl --user status bot`.

- Always whole paths; `~`, `|`, `>` and `$PATH` of your shell don't exist there. More than one command: a script.
- Secrets into a file with `chmod 600`, not into the unit.
- System service: `User=`, `DynamicUser=yes`, `ProtectSystem=strict`, `ReadWritePaths=`, `NoNewPrivileges=yes`; `WantedBy=multi-user.target`.
- `Type=oneshot` for what does its work and ends; `notify` or `simple` for what stays; `forking` only for old ones.

## At set times

A `.timer` of the same name:

```
[Timer]
OnCalendar=Mon..Fri 07:30
Persistent=true
[Install]
WantedBy=timers.target
```

`Persistent` catches up what was missed while the PC was off. Try the time: `systemd-analyze calendar "Mon..Fri 07:30"`. `systemctl --user list-timers`. Enable the *timer*, not the service.

## It fails

1. `journalctl --user -u bot -b -n 50 --no-pager`: the reason is mostly there, just above "Failed".
2. The code: `203/EXEC` file not there, not executable or no `#!` line; `200/CHDIR` folder; `217/USER` user missing; `1` the program itself: start the same line by hand, with an empty environment (`env -i HOME=$HOME /bin/sh -c '…'`).
3. *start request repeated too quickly*: it dies at once each time. Put it right, then `systemctl --user reset-failed bot`.
4. Works by hand only: PATH, folder, variables, rights, SELinux.
5. Nothing in the log: Python without `-u`; output goes into a file.

Changed the program: `systemctl --user restart`. Changed the unit: `daemon-reload` before. Try it for real: kill it (does it come back?) and start the computer again.
