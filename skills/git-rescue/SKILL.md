---
name: git-rescue
description: "Undo a git accident without losing work: wrong branch, hard reset, lost commits, a secret pushed, a broken rebase. Use when git did something the user didn't want."
license: MIT
metadata:
  title: Getting out of a git mess
  group: code
  credit: Chuck
  hint: undo git accidents
  errors: you are in 'detached head' state, refusing to merge unrelated histories
  when: committed to the wrong branch/wrong branch, hard reset/reset hard/lost commit/lost commits/detached head/reflog/lost my stash/dropped my stash, undo + commit/merge/rebase/push/last commit, pushed + password/key/secret/token/by mistake/wrong/.env/env file, git + mess/lost/undo/work is gone/@broken/messed up/revert/went wrong/deleted branch, force pushed, revert + commit/merge, committed/pushed/commit + to main instead/on main instead/to the wrong branch/on the wrong branch/by mistake/by accident/wrong email/too early/a password/a secret/a big file
---

# Out of a git mess

**Nothing committed is lost for weeks.** First make a way back, then try:

```bash
git status; git log --oneline -8 --graph --all; git reflog -20 --date=relative; git stash list
git branch rescue-$(date +%H%M)      # where we are now, whatever happens next
```

A copy of the whole folder (`cp -a repo repo.bak`) costs nothing and saves nerves when files aren't committed.

| What happened | What to do |
|---|---|
| Committed to the wrong branch, not pushed | `git branch right-one`, then `git reset --keep HEAD~1` here, `git switch right-one` |
| … it belongs on a branch that exists | there `git cherry-pick <commit>`, here `git reset --keep HEAD~1` |
| Undo the last commit, keep the changes | `git reset --soft HEAD~1` |
| Message or a file forgotten, not pushed | `git commit --amend` |
| Undo something that is **pushed** | `git revert <commit>` (a merge: `-m 1`), no rewriting |
| Hard reset, commits gone | `git reflog`, `git branch back <hash>` |
| Hard reset, **uncommitted** work gone | was it ever `git add`ed? `git fsck --lost-found`, look through `.git/lost-found/other`. Else the editor's local history, ```undo``` |
| Branch deleted | reflog, `git branch name <hash>` |
| Stash dropped | `git fsck --unreachable --no-reflog`, look for "WIP on" with `git show` |
| Rebase or merge went wrong | in the middle of it: `--abort`; afterwards: `git reset --keep ORIG_HEAD` |
| "Detached HEAD" with commits in it | `git switch -c new-name` |
| Pulled, everything mixed up | `git reset --keep HEAD@{1}` |
| A single file as it was | `git restore --source=<commit> -- path` |

`--keep` stops before it destroys changed files; `--hard` doesn't. Use `--hard` only when `git status` is clean.

## A secret was pushed

1. **It's burnt. Make a new one and switch the old one off, now.** Everything else comes after. Bots find keys on GitHub within minutes, and forks and caches keep them.
2. Out of the code, into the environment; the file into `.gitignore`; `git rm --cached`.
3. Only then, if wanted, out of the history: `git filter-repo --path .env --invert-paths` or `--replace-text`. That rewrites everybody's history: agree on it with them, all have to clone anew.
4. Look at the service's log: was it used?

## Force push

Only on one's own branch, and as `--force-with-lease`. Never on `main` or a branch others work on without their yes. Somebody else overwrote yours? Their reflog, your reflog, or GitHub's activity page (`/activity`) still have it.

At the end show `git log --oneline --graph -10`, check that their files are there, and tell them how to delete the rescue branch later.
