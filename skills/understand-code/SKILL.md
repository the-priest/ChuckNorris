---
name: understand-code
description: "Find your way in an unfamiliar codebase and explain it: how it's built, where something happens, where to start. Use for onboarding, \"how does this work\" and \"where is X done\"."
license: MIT
metadata:
  title: Getting to know a codebase
  group: code
  credit: Chuck
  hint: explain an unfamiliar project
  when: explain/understand/walk me through/give me an overview/overview + project/codebase/repo/repository/code works/this code/how this/the code, new here/im new/just joined/onboarding + repo/project/code/start/codebase, where in the code/where in the repo/where in this project/where is it decided/which file does, how does + project work/this project/this repo/this code/codebase, where do i start
---

# Getting to know a codebase

**From the outside in, and only as deep as the question needs.** Nothing is changed.

## Ten minutes

1. README, CONTRIBUTING, `docs/`, AGENTS.md, then the file that names the dependencies: they say what it is made of (web server? queue? which database?).
2. ```map```, then the folders with the most code: `git ls-files | awk -F/ '{print $1"/"$2}' | sort | uniq -c | sort -rn | head -20`.
3. **The way in**: `main`, `cmd/`, `app/`, routes, the `scripts` in package.json, Dockerfile, CI (it shows how it's really built and tested).
4. **Get it running**, and run the tests. What doesn't work is the first thing worth telling.
5. What is alive: `git log --since='6 months ago' --name-only --format= | sort | uniq -c | sort -rn | head -20`. Files that change most are the heart. `git shortlog -sn --since='1 year ago'` says whom to ask.

## Follow one thing through

Take one real case (a request, a click, a command) and follow it from the entrance to the database and back. That explains more than ten diagrams. ```def```, ```refs```, ```grep``` for the text seen on the screen, for the route, the table, the error message. When reading gets long: a breakpoint or a log line, run it, read the stack.

Tests are the best documentation: they show how it's meant to be used. `git log -S'someName' --oneline` and `git blame -w -C` say *why* a strange line is there; often there's a pull request with the reason.

**What you say you have seen.** Quote file and line (`src/price.rs:88`). What you only infer, say so. Names lie: `getUser` may write.

## Tell it

For somebody new:

- One sentence what it does, for whom.
- The five to ten parts and what each is responsible for, with their folder. A small drawing when there are more than four:

```text
browser ─→ api (src/api) ─→ jobs (src/worker) ─→ postgres
```

- The one case, step by step, with places.
- Words the project uses in its own sense.
- How to run it, test it, and a **first small task** that touches a bit of everything.
- Traps: what looks unused but isn't, what is made by a tool, what one doesn't touch without asking.

For a question ("where is the price worked out?"): the answer first, with file and line, then how one gets there, then what else has an influence on it. Not a tour.

As deep as they need: ask yourself whether they're a developer or the owner who wants to know what they bought. For the latter no file names, but what it can do, what state it's in, what is risky.

If it's worth keeping, offer it as `ARCHITECTURE.md` or a page (```skill documentation```).
