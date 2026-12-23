---
name: code-review
description: Review a diff, branch or pull request for real bugs, security holes and gaps against what was asked. Use when the user wants changes reviewed before they go in.
license: MIT
metadata:
  title: Code review
  group: code
  credit: Matt Pocock (code-review) and Addy Osmani (code-review-and-quality)
  when: code review, review my code, review this code, review the code, review my changes, review this branch, review the diff, review this pr, review this pull request, look over my code, code/changes/diff/branch/pull request/pr/commit/merge + review/look over/any good/check my/mistakes/feedback/look over my, review + before i merge/branch/changes, look at/have a look/look over/check/read + my changes/my diff/my branch/this diff/my commit/my commits/my patch/my code, before i merge/before i commit/before i push/before merging + look/check/changes/read, pull request/pr/diff/commit/changes/branch + any problems/problems with/anything wrong/ok to merge/good to merge/ready to merge/safe to merge/what do you think/feedback, diff/changes/code + tear + apart/this/my
---

# Code review

Find what would hurt if it went in. Ten true findings beat fifty opinions; none is a fine result.

## 1. What is being reviewed

- Fix the start: `git merge-base HEAD origin/main` (or what the user names), then `git diff <start>...HEAD --stat`, `git log --oneline <start>..HEAD`. Include what isn't committed yet if they mean "my changes".
- Read what was asked for: the issue, the spec, the pull request's text, the commit messages. Without it you can judge how it is built, not whether it is the right thing.
- Read the project's own rules (AGENTS.md, CONTRIBUTING, linter settings).

## 2. Read it twice, for two different things

**Is it right?** For every changed function, open the whole file, not only the diff, and ```refs``` for its callers:
- What input breaks it: empty, zero, negative, huge, missing, twice, out of order, two at once?
- What happens when the call to the network, disk or database fails halfway? Is something left half done?
- Are all callers right with the new behaviour? Was something removed that was still needed?
- Off by one, wrong comparison, wrong variable copied, a promise not awaited, an error swallowed, a resource not closed.
- Security: input that reaches SQL, a shell, a path, HTML; a check of who may do this that is missing; secrets in code or logs.
- Do the tests test the change? Would they fail without it? Try it.

**Is it what was asked?** Go through the request point by point: done, partly, missing. Then the other way round: what is in the diff that nobody asked for?

**Is it well built?** Only where it will cost something: a name that misleads, the same logic a third time, a function that needs five others to be understood, a class that only passes things on, a special case that could be dropped.

## 3. Prove it

Before you report a bug, show that it is one: a test, a small script, the exact input and what comes out. If you can't run it, follow the path line by line and say that you didn't run it. Drop what doesn't hold. Leave to the linter what a linter finds.

## 4. Report

The worst first. For each:

> **Bug** `src/cart.ts:84`: a coupon used twice at the same moment is counted twice. `applyCoupon` reads `used` and writes it in two steps. Fix: one `UPDATE … WHERE used = false`.

- **Bug**: wrong or unsafe, has to change. **Worth it**: costs later. **Taste**: at most three, and marked as such.
- Then what of the request is missing, and what is extra.
- Last: one sentence with your verdict: go, go after the bugs, or not this way.

Don't change the code unless you were asked to. Don't praise to fill space.
