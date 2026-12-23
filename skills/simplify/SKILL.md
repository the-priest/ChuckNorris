---
name: simplify
description: Make working code shorter and clearer without changing what it does. Use when the user finds code too long, too clever or hard to follow, or after a feature was hacked together.
license: MIT
metadata:
  title: Simpler code
  group: code
  credit: Addy Osmani (code-simplification)
  when: simplify this code, simplify the code, simplify my code, hard to read code, make it readable, clean up this code, clean up my code, cleaner code, function/code/class/method/script/module + simpler/simplify/shorter/easier to read/more readable/less complicated/cleaner/readable, this function/this code/this class/this method/my code/the code/my function + too complicated
---

# Simpler code, same behaviour

## Before you touch it

- Know why it is as it is: `git blame`, `git log -p` on the odd lines, ```refs``` for who uses it. Code that looks pointless may be holding something up. If you can't say what it's for, don't delete it.
- Are there tests for what it does? Run them. If there are none, write a few that record today's behaviour, odd cases too.
- Learn the project's own style. Simple means simple here, not in your favourite style.

## What to look for

- Nesting three deep: leave early instead.
- A function that does several things: split it where a name comes easily.
- A condition nobody can read: give it a name. Nested ternaries: `if` or a table.
- Names like `data`, `tmp`, `handle`, `flag`: say what it is.
- The same thing three times: one function. Twice is often fine.
- Wrappers that only pass on; settings nobody sets; parameters that always have the same value; an interface with one user "for later".
- Comments that repeat the code: gone. Comments that say why: stay.
- Dead code: nobody calls it, checked with ```refs``` and a text search (it may be called by name).
- Something hand-made that the language or a library already in the project does.

## What isn't simpler

Fewer lines at any price, a chain of seven calls in one expression, a general solution for two cases, handling of errors removed "because it never happens", a well-known optimisation taken out without measuring.

## How

One kind of change at a time, tests after each, a commit each. Never together with a new feature or a fix. Stay in the code you were asked about. If you find a bug on the way, don't fix it quietly: say so.

At the end look at the diff as someone who sees it for the first time: is it really easier to follow? Take back what isn't. Tell the user what got simpler and how you know that behaviour stayed the same.
