---
name: architecture
description: Find where a codebase fights back and make its modules deeper, easier to test and change. Use when the user asks for architecture advice, refactoring or cleaning up a messy project.
license: MIT
metadata:
  title: Architecture
  group: code
  credit: Matt Pocock (improve-codebase-architecture, codebase-design)
  when: refactor the project, refactor this project, refactoring plan, clean up the codebase, spaghetti code, messy codebase, tech debt, technical debt, improve the architecture, review the architecture, restructure the project, restructure the code, codebase/project/code/repo/repository + mess/structured/structure/restructure/reorganize/reorganise/architecture/monolith/untangle/spaghetti, split + giant file/huge file/big file/into modules/modules/file into, microservices + @make/or/should/split, how should + be structured/be organized/be organised, monolith + split/break
---

# Better architecture

## Words to think with

- **Module**: anything with a way in and an inside: a function, a file, a package, a service.
- **Interface**: everything a caller has to know to use it: arguments, but also order, errors, settings, how slow it is.
- **Deep**: much behaviour behind a small interface. **Shallow**: the interface is about as big as the inside; it hides nothing.
- **Seam**: a place where behaviour can be swapped without editing there. One thing plugged in is a guess at a seam; two are a real one.

**The deletion test**: imagine the module gone. If the trouble is gone too, it was only passing things on. If the trouble turns up in ten callers, it earned its place.

## 1. Walk through it

```map``` first, then the files changed most often (`git log --format= --name-only | sort | uniq -c | sort -rn | head -30`): what changes often and hurts comes first. Read the docs, notes on decisions and the words the project uses. Follow two or three real requests from the way in to the end, and note where it hurts:

- to understand one thing you jump between many small files,
- things were pulled out "to test them", but the bugs are in how they are called,
- one change needs edits in five places,
- modules know each other's insides, or call in circles,
- it can hardly be tested without faking half of it,
- the same rule is written in two places, slightly differently.

## 2. Show candidates, change nothing yet

Three to six, best first. Each with:
- **Where**: the files.
- **What hurts**, with an example from the code.
- **Instead**, in plain words: what moves behind which interface.
- **What it brings**: which change gets easy, which test gets possible.
- **What it costs and could break**.

Say which one you would do first and why. Don't bring up again what a written decision already settled, unless it really hurts, and then say so. Ask which one it shall be, unless they already told you to go ahead.

## 3. The interface first

For the chosen one, sketch two really different interfaces (the smallest possible; the easiest for the most common caller) with an example call for each. Choose, say why. Keep apart: what is pure calculation, what is your own (test it for real), what is someone else's service (behind a seam, with a stand-in).

## 4. In small steps that always work

1. Tests at the new interface that hold today's behaviour. If there are none, they come first.
2. The new module beside the old one.
3. Move callers one by one, tests after each.
4. Take the old one away, together with the tests that only tested its insides.

No change of behaviour in the same step as a move. If the project keeps notes on decisions, add a short one: what, why, what else was considered.
