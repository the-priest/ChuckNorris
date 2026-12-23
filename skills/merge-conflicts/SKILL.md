---
name: merge-conflicts
description: Resolve conflicts in a merge, rebase or cherry-pick so that both sides' intentions survive. Use when git reports conflicts or a branch has drifted far from main.
license: MIT
metadata:
  title: Merge conflicts
  group: code
  credit: Chuck
  hint: solve conflicts, keep both intentions
  errors: automatic merge failed, conflict (content), could not apply, fix conflicts and then
  when: merge conflict/merge conflicts/conflict/conflicts + git/fix/solve/resolve/merge/rebase/branch/in/pull/what now, rebase + stops/conflict/conflicts/onto/stuck, branch + far behind/diverged/out of date/drifted, automatic merge failed, both modified/both changed/both added/unmerged paths/needs merge
---

# Merge conflicts

A conflict is two intentions in one place. You can only solve it when you know both. Taking "ours" or "theirs" blindly is how work disappears.

## Understand

```bash
git status --short | grep -E '^(UU|AA|DU|UD|AU|UA|DD)'; git log --oneline --left-right --merge | head -20
git config merge.conflictStyle zdiff3; git checkout --conflict=zdiff3 -- FILE     # shows what both started from
```

(`checkout --conflict` puts the markers back and throws away what was solved in that file: only before you begin.)

For each file: what did **they** want to change (`git log -p main -- FILE`), what did **we**? Read the commit messages and the pull request, not only the lines. In a **rebase** the names are swapped: "ours" is the branch you go onto, "theirs" is your own commit.

## Solve

- Both changed different things that happen to be neighbours: keep both.
- Both changed the same: write the version that does both. The part in the middle (base) tells who changed what.
- One side moved or renamed it, the other changed it: make the change at the new place. Look for the function's new home: `git log -S'name' --oneline`.
- One side deleted it: why? If it's gone for good, does our change belong somewhere else now?
- **Lock files** (`package-lock.json`, `Cargo.lock`, `poetry.lock`): never by hand. Take theirs, then let the tool make it anew (`npm install`, `cargo update -w`).
- Generated files, snapshots: make them anew. Migrations with the same number: renumber ours, never one that has already run somewhere.
- Pictures and other binaries: ask which one.

Unsure what somebody meant, and it matters? Ask them, or the user, with both versions in one sentence each.

## The dangerous ones make no conflict

Git only sees lines. One side renames a function, the other adds a call to the old name: no conflict, broken program. So after solving:

1. `git diff --check` and `grep -rnE '^(<{7}|={7}|>{7})( |$)'`: no markers left.
2. Build, types, **all** tests, not only those of the files in conflict.
3. `git diff main...HEAD`: is every change of ours still in there, and nothing of theirs undone?

## Long rebases

The same conflict at every commit: `git rebase --abort`, squash one's own commits first (`git rebase -i $(git merge-base main HEAD)`), then rebase once. Or merge: a merge commit is no shame. `git config rerere.enabled true` remembers solutions.

Then `git rebase --continue` or `git commit`. Tell the user in a line per file what you decided where both had wanted something different. To avoid it next time: small branches, `main` brought in every day or two.
