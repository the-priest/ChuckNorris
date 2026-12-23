---
name: cli-tool
description: Design a command line program that is pleasant for people and dependable in scripts. Use when building or improving a CLI, its options, help text, output or errors.
license: MIT
metadata:
  title: Command line programs
  group: code
  credit: Chuck
  hint: options, help and output of a CLI
  when: command line tool/command line program/command line app/cli tool/cli app/cli program/terminal program/terminal app/terminal tool/tui, cli + @make/@better/subcommands/help text/options/flags/for my/nice
---

# Command line programs

Somebody will use it by hand at eleven at night, and somebody will put it into a script and forget it. Both have to be happy.

## The surface

- Write the **help text first**, as if it were finished. If a line is hard to explain, the option is wrong.
- `tool verb thing --option`. The usual words: `list, add, remove, show`. The usual letters: `-h -v -q -o -f -n --version --dry-run --yes --json`.
- The most common use needs no option. Good defaults, said in the help.
- At most one or two arguments by position; everything else has a name. `-` means stdin or stdout. `--` ends the options.
- `tool` alone shows short help with two examples; `tool --help` all. Examples are read first: put them on top.
- Wrong word: "there is no `isntall`; did you mean `install`?"

Take the library the language has: `clap`, `typer`/`argparse`, `cobra`, `commander`. It brings completion for bash, zsh and fish, too.

## What it says

- **Results to stdout, everything else to stderr.** So `tool | jq` works.
- On a terminal: colours, tables, progress. Into a pipe or file: plain, whole, one thing per line. Ask `isatty`, heed `NO_COLOR`, `TERM=dumb`, `COLUMNS`.
- `--json` with stable names for scripts. It's a promise: add, don't rename.
- Longer than a second: say what is going on. Done: one line with what happened and what's next.
- Exit code 0 only when it worked; 2 for wrong use; others written down.

## Errors

What went wrong, with what, what to do now:

`can't read config.toml: line 4: expected a number, found "ten". Fix it, or start with --no-config.`

No stack trace for mistakes of the user (`--verbose` shows it). Before something is lost, a question that can be answered with `--yes`; **without a terminal don't ask but stop**, or a script hangs for ever.

## Dependable

- Ctrl+C ends it at once and leaves nothing half done: write to a temporary file, then rename.
- A closed pipe (`tool | head`) isn't a crash. Input of gigabytes is read bit by bit.
- A second run doesn't break anything.
- Settings: option › environment (`TOOL_X`) › project file › `~/.config/tool/` (XDG). `tool config` shows what counts and where it comes from.
- Passwords never as an option (everyone sees them in `ps`): file, environment, prompt without echo.
- Quick to start: under 100 ms. Load big things late.

## Test

As it is used: start the program, compare stdout, stderr and exit code. Cases: no arguments, `--help`, wrong option, missing file, no rights, spaces and umlauts, stdin, into a pipe, a narrow terminal, full disk (`/dev/full`), Ctrl+C in the middle.

Hand it over so that it can be installed: one binary, `uvx`, `npx`, Homebrew. README with the three lines people copy.
