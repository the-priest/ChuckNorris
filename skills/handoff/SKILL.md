---
name: handoff
description: Write a note with which someone else, or a new conversation, can carry on the work at once. Use when the user wants to hand over, pause or move work.
license: MIT
metadata:
  title: Handoff
  group: think
  credit: Matt Pocock (handoff)
  hint: notes for whoever goes on
  when: hand this over, pick this up later, write a handoff, handoff document, handover document, handover notes, hand this off, write down where we are/where we left off/go on tomorrow/continue tomorrow/pick up tomorrow, takes over/take over/taking over + colleague/project/know/write/from me/my job, hand over/handover + @make/colleague/notes/project
---

# Handoff

Whoever reads it was not there. After two minutes they should know what to do next.

Look at how things really are before you write (`git status`, the branch, tests, what is running), not only at the conversation.

```
# <The work>, as of <date and time>
True when it was written: check branches, servers and tickets before you rely on them.

## Goal
What it's for, and when it is done. In the user's words.

## Where it stands
Done and checked (how): …
Done, not checked: …
Half done: … (file, what is missing)

## Next
1. The very next step, exactly: file, command
2. …

## Good to know
Decided, and why: …
Tried, and why it didn't work: …     <- saves the next one hours
Surprises: …
Wishes of the user: …

## Where things are
Folder, branch, last commit, address, spec, tickets. How to start and test it.

## Open
Questions, and who can answer them.
```

- Point at specs, commits and tickets, don't copy them.
- No passwords, keys or private details. Say where they are kept.
- Honest: "the tests are red" is worth more than "nearly finished".
- One page. If the user said what the next one will do, write for that.

Save it where they want it; otherwise beside the work as `HANDOFF.md` (not committed unless they say so), and tell them the path and the first sentence to say to whoever takes over.
