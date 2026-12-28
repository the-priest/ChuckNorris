---
name: release-notes
description: "Turn commits and tickets into release notes people read: what's new for them, what they have to do, version numbers and changelogs. Use at a release or for \"what's new\" texts."
license: MIT
metadata:
  title: Release notes, changelogs
  group: write
  credit: Chuck
  files: "changelog.md, changes.md, history.md"
  when: "release notes/changelog/change log/whats new page/patch notes/semver/semantic versioning, write/draft/update + release notes/changelog/patch notes/update notes"
---

# What's new

## Gather

`git log --oneline --no-merges v1.4..HEAD`, merged pull requests, closed tickets. Leave out what nobody outside notices (tidying, tests, dependencies without effect). Not sure what a change does? Look at the diff, or try it.

## Turn it round

From what *we* did to what *they* can do now:

- ✗ "Refactored export service, added async queue" → ✓ "**Large exports no longer freeze the window.** They go on in the background, and you get a message."
- ✗ "Fix NPE in DateParser" → ✓ "Dates before 1970 can be entered again."

## Order

1. **You have to do something** (changed setting, something gone), with the exact step. At the top, always.
2. The one or two things that people will like, with a picture.
3. Smaller new things.
4. Repaired: most frequent first. One line each.
5. Security: what, who is affected, how bad, thanks to the finder. Not the way to misuse it.

One screenful. Whoever wants everything gets a link to the comparison.

## Changelog file

Newest on top, `## 1.5.0 — 2027-01-15`, headings *Added, Changed, Fixed, Removed, Security*. Follow the style that is there. An `Unreleased` part that is filled with every change saves the work at the end.

Numbers: breaks something for others → first; new → second; repaired → third. Under 1.0 the second one may break. If you're not sure whether it breaks anything: say so in the text.

## Tone

Plain, in the present, no "we're excited". Honest about what isn't good yet. For players a bit of wit; for administrators none. Every claim tried out once: does the button really have that name?

Then for elsewhere: a short version for the shop (500 characters), a post (```skill social-posts```), a mail to those affected by 1.
