---
name: shell-scripts
description: Write shell scripts that survive spaces in names, errors halfway and a second run, and make existing ones safe. Use for bash, sh or zsh scripts.
license: MIT
metadata:
  title: Shell scripts
  group: code
  credit: Chuck
  hint: bash that doesn't bite
  files: "*.sh, *.bash"
  when: bash/shell/zsh/sh + script/scripts/one liner/@make/safer/@check/fix/@broken/command that, shellcheck, script + bash/backs up/shell/terminal
---

# Shell scripts

Over about 100 lines, or with JSON, dates and nested data: Python. Say so.

## The frame

```bash
#!/usr/bin/env bash
# What it does, in one line.   Usage: backup.sh SOURCE TARGET
set -euo pipefail
die() { printf '%s\n' "$*" >&2; exit 1; }
[ $# -eq 2 ] || die "usage: ${0##*/} SOURCE TARGET"
src=$1 dst=$2
[ -d "$src" ] || die "there is no folder $src"
tmp=$(mktemp -d); trap 'rm -rf -- "$tmp"' EXIT
main() { …; }
main
```

`set -e` has holes: it doesn't see failures in `if`, `&&`, `||`, or in `local x=$(cmd)` (two lines instead). Where it matters, check by hand.

## What bites

- **Quotes round every variable**: `"$f"`, `"$@"`, `"${a[@]}"`. A file called `my file (1).txt` will come.
- **Nothing to be deleted through a variable that may be empty**: `rm -rf -- "${dir:?}/cache"`. Look at what it would hit first.
- File lists: `for f in ./*.jpg; do [ -e "$f" ] || continue`, or `find … -print0 | while IFS= read -r -d '' f`. Never `for f in $(ls)`. Names with a leading dash: `--` or `./`.
- A loop behind a pipe runs in a shell of its own; its variables are gone after it: `while …; done < <(cmd)`. Something inside that reads stdin (`ssh`, `ffmpeg`) eats the list: `</dev/null`.
- `cd "$d" || exit`; numbers with a leading zero are octal (`$((10#$n))`); `[[ ]]` in bash, `[ ]` in sh; `$(…)`, not backticks; `printf`, not `echo -e`.
- GNU and BSD (Mac) differ: `sed -i`, `date -d`, `readlink -f`, `grep -P`. Mac's bash is 3.2: no `mapfile`, no `declare -A`.
- `#!/bin/sh` means: no arrays, no `[[`, no `pipefail`.

## Safe to run

- **A second run does no harm**: `mkdir -p`, `ln -sfn`, look before adding a line to a file (`grep -qxF`).
- Write to a temporary file beside the target, then `mv`: nobody ever sees half of it.
- `--dry-run` that prints what would be done, for anything that deletes or moves.
- Only once at a time: `exec 9>"$lock"; flock -n 9 || die "it runs already"`.
- `curl -fsSL --retry 3 --max-time 60`: without `-f` an error page counts as success.
- Passwords from a file or the environment, never as an argument (`ps` shows them), never `set -x` near them.
- What came from outside never into `eval`, `sh -c "…$x"` or an unquoted `ssh host "…"`.

## Check

`shellcheck -x script.sh` until it's quiet (an exception with its reason). `bash -n`. Then try it in a folder of its own: with spaces, umlauts and a leading dash in names, an empty folder, a missing argument, no rights, full stop in the middle (Ctrl+C), and twice in a row. Tests that stay: `bats`.

Messages to stderr, results to stdout, exit code not 0 when something failed, and a message that says what to do.
