---
name: terminal
description: "Make the command line pleasant: shell, prompt, history, aliases, good modern tools, and what a command does. Use to set up zsh or fish, learn the terminal, or explain and find commands."
license: MIT
metadata:
  title: A better terminal
  group: computer
  credit: Chuck
  when: "zsh/oh my zsh/ohmyzsh/zshrc/bashrc/fish shell/starship/powerlevel10k/tmux/zellij/shell prompt/terminal prompt/fzf/alacritty/kitty terminal, terminal/shell/command line + customize/customise/learn/pretty/ugly/better/nicer/colors/colours/prompt/plugins/setup, alias/aliases + shell/terminal/bash/command/permanent, what does + this command, explain + this command/shell command"
---

# The terminal

## Explain a command

Piece by piece in the order it works, what each letter means, **what it would change or delete**, and a safe way to try it (`--dry-run`, `echo` in front, `ls` with the same pattern). Look up options with `--help` or `man`, don't guess: they differ from system to system.

## Learn it

With the user's own files, one thing at a time, they type themselves. The ten that are enough for months: `ls cd cp mv rm mkdir less grep find man`, then Tab, ↑, Ctrl+R, Ctrl+C, `|`, `>`. `rm` has no bin: teach that first. Lessons: ```skill teach-me```.

## Set it up

First look at what is there (`echo $SHELL`, `~/.zshrc`, `~/.config/fish`), copy it, then add to it. Never replace a grown file.

- **fish**: good without any settings (suggestions, colours). Not Bourne: scripts stay `#!/bin/bash`, `export X=1` is `set -gx X 1`.
- **zsh**: with `zsh-autosuggestions`, `zsh-syntax-highlighting` (last line), `starship` as the prompt. Whole frameworks make each start slow: `time zsh -i -c exit` under 0.1 s.
- **bash**: `bash-completion`, `HISTSIZE=100000`, `HISTCONTROL=ignoreboth`, `shopt -s histappend`, `fzf` for Ctrl+R.

Changing the shell: `chsh -s "$(command -v fish)"` as the user; leave root's alone. Keep one window open until a new one starts properly.

## Tools worth it

`fzf` (find anything), `ripgrep` `rg`, `fd`, `bat`, `eza`, `zoxide` (`z proj`), `btop`, `ncdu` or `dust`, `tldr` (examples instead of manuals), `jq`, `tmux` or `zellij` (goes on when the window closes). Three at first, the rest when they are missed. On Debian some have other names (`batcat`, `fdfind`).

Aliases for what one types daily (`alias gs='git status'`). Don't cover `rm` or `cp` by something else: on another computer that habit gets dangerous.

Symbols in the prompt are boxes: a *Nerd Font* installed **and** chosen in the terminal. Colours pale: `TERM`, `COLORTERM=truecolor`.

Something from a web page: read it before pasting it; `curl … | sudo bash` is trust in a stranger.

Settings in several places: a git folder `~/dotfiles` with links (`stow`). No keys and tokens in it.
