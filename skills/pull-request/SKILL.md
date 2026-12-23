---
name: pull-request
description: Turn work into clean commits and a pull request that's quick to review. Use when the user wants to commit, split up changes, write a commit message or open a PR.
license: MIT
metadata:
  title: Commits and pull requests
  group: code
  credit: Matt Pocock (pr) and Addy Osmani (git-workflow-and-versioning)
  hint: commits and pull requests
  when: open a pr, create a pr, split the commits, squash the commits, clean up the history, write a commit message, a commit message, make a pull request, create a pull request, open a pull request, write the pull request, commit message + @better/write/good/suggest/for this, pr/pull request/merge request + open/make/create/write/prepare/submit/description, commits + clean up/squash/tidy up/split up/reorder/rewrite, commit history, a pr/a pull request/a merge request/the pr/the pull request + open/make/create/for this branch/title/template
---

# Commits and pull requests

## Look first

`git status`, `git diff`, `git diff --staged`, `git log --oneline -15` (how do they write messages here?), the branch, a template in `.github/`. The project's way wins over this one.

Never commit: secrets, `.env`, build output, big files, debug lines, someone else's unfinished changes. Name the files you add instead of `git add -A`. If something is in the way, ask.

## Commits

- One thought each, and after each one it builds and the tests pass. Moving and changing are two commits, so is tidying up and a feature.
- The first line says what it does, under ~70 characters, in the form the project uses: `fix: refuse expired coupons`. Then an empty line and *why*: what was wrong, why this way. The diff shows the what.
- `git add -p` takes parts of a file (give it the answers through a patch: `git apply --cached part.diff`).
- Rewriting history that others have (`push --force`, rebase of a shared branch) only when the user says so, and then `--force-with-lease`.

## Before it goes out

Get up to date with the main branch, run the tests, linter and build, and read your own diff from top to bottom as a stranger would. Over ~400 lines, think about splitting it: preparation first, then the change.

## The pull request

```
What it does, in one or two sentences, and why (link the issue).

How: only what a reader wouldn't see in the diff: the decision, and what you didn't do.

Tested: what you ran and what came out. A picture before/after for anything visible.

Look at: where you aren't sure, what could go wrong, how to go back.
```

Short and true. Don't claim tests you didn't run. No list of every file.

With `gh`: `gh pr create --title … --body-file …`. Push and open it only if the user asked for that; else show them the text. Afterwards look at the checks and tell the user what they say.

## After a review

Answer each point: changed (which commit), or why not. Check whether the point is right before you follow it. Put changes into new commits while the review goes on.
