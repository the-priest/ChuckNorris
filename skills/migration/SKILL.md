---
name: migration
description: Upgrade a framework, language or library, or replace an old system, without breaking what works. Use when moving to a new major version or away from something that has had its day.
license: MIT
metadata:
  title: Upgrades and moves
  group: code
  credit: Addy Osmani (deprecation-and-migration)
  hint: upgrades and rewrites without breakage
  when: upgrade to version, migrate to, migrate from, migration guide, convert the project to, upgrade the project to, port this to, switch the project to, the deprecated, upgrade/update/migrate/move/port/convert/switch + python 2/python 3/to react/react 18/react 19/angular/vue 3/django/rails/laravel/spring boot 3/node 20/node 22/tailwind 4/next 15/next 16/major version/newest version of the framework/new api, port + javascript to typescript/js to ts/from python to/to rust/to go/to python, move + project from/from python 2, from javascript to typescript, migrate + to/from/database/away, breaking changes, upgrade/update/migrate/move/port + project/app/code/codebase/service/repo + from + to
---

# Migration

## 1. What are you in for?

- Which version is there, which is wanted, what lies between? Read the real migration guide and changelog of **each** major version on the way with ```search``` and ```fetch```: what you remember is probably old.
- Which of the breaking changes hit *this* project? Search the code for each and write a list: what, where, how often.
- What depends on it: other libraries that must move too (`npm ls`, `cargo tree`, `pip show`), runtime version, build, server.
- Is there a tool that does it (`codemod`, `cargo fix --edition`, `ng update`, `2to3`, `rector`)?

Tell the user in a few lines: how big, how risky, in which order. If the way is long, show the ```plan``` first.

## 2. A floor to stand on

Clean `git status`, a branch if they work with branches, all tests green *before* you begin (write down those that weren't). No tests for the parts you're going to change? Then a few first that record what it does today.

## 3. In steps that each work

- One major version at a time. First the last version of the old line, with all its warnings fixed: that is most of the work, done safely.
- One kind of change at a time: tool first, then the rest by hand, then look at the diff of the tool.
- After each step build, tests, start it, commit.
- No improvements on the way. Moved and improved at once, nobody can find the mistake.

## 4. Replacing a system that is in use

New beside old: both run, a switch decides, first for a few. Compare answers of both on real input. Data: write to both, copy the old, check counts and samples, read from the new, and only then stop writing the old. The way back stays open until the end.

Before you remove the old one, prove nobody uses it: logs, metrics, a text search over everything that could call it.

## 5. Finish it

A half-done migration is worse than none. Everything moved, old packages, settings, polyfills and workarounds gone, docs and CI on the new version. Run the program for real, not only the tests. Tell the user what changed for them, what behaves differently now, and what you left and why.
