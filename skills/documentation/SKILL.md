---
name: documentation
description: Write a README, guide, reference or decision record that people really use. Use when the user asks for docs, a README, a changelog, or how something works to be written down.
license: MIT
metadata:
  title: Documentation
  group: code
  credit: Addy Osmani (documentation-and-adrs)
  when: write a readme, write the readme, better readme, readme for, write documentation, write docs, document this, decision record, write a changelog, write the changelog, write a user guide, readme + @make/better/for/update/improve, document + function/functions/api/code/class/module/project, docs/documentation + outdated/@make/up to date/missing/improve/for, changelog + write/update/keep, docstring/docstrings/jsdoc, no/without/missing/needs/lacks/write/bad + readme/documentation/docs/docstrings/comments
---

# Documentation

## Who reads it, to do what?

Four kinds, and each wants to be alone:
- **Tutorial**: a beginner gets something running, step by step.
- **How-to**: someone who knows it gets one task done.
- **Reference**: looked up, complete, dry, the same shape everywhere.
- **Explanation**: why it is the way it is.

Decide which one it is. Then find out what is true: read the code, run the program, try every command. Nothing from memory.

## README

In this order, and stop when there's nothing left worth saying:
1. Name, and one sentence that says what it does and for whom. Not what it's built with.
2. A picture or a short example of it in use.
3. Install and first use: commands to copy that work on a fresh machine.
4. The three to five things people do most, each with an example.
5. Settings, limits, what it can't do (be honest: it saves both sides time).
6. How to get help and join in, licence.

No badges for their own sake, no "blazingly fast", no list of features with a rocket on each. A claim comes with a number or an example.

## Decisions (ADR)

For a choice that would be expensive to turn round and that someone will ask about: `docs/decisions/0007-postgres.md`, half a page:

> **What we decided**, when. **Why it came up.** **What else we looked at**, and why not. **What it costs us.**

Old ones aren't changed; a new one replaces them and says so.

## Comments and API docs

Say why, not what. What surprises: units, limits, order, what happens on failure, a link to the bug it works around. An example beats three sentences. Remove commented-out code and notes that are done.

## Changelog

For users, newest first: what they can do now, what was fixed ("Exports no longer lose the last row"), what they must change. Not commit messages.

## Check

- Run every command and example from the docs in an empty folder.
- Every link and path is there.
- Read it as someone new: does each sentence help them do something? Out with those that don't.
- Say it like a person: ```skill humanizer``` for longer texts.
