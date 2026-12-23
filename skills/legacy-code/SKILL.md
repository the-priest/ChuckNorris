---
name: legacy-code
description: "Change old code nobody understands any more without breaking it: pin down what it does, find a seam, go in small steps. Use for untested, inherited or outdated code."
license: MIT
metadata:
  title: Changing old code safely
  group: code
  credit: Chuck
  hint: old, untested code
  when: legacy/legacy code/old code/inherited code/inherited project/15 year old/20 year old/10 year old/ancient code/cobol + change/without breaking/@broken/refactor/understand/understands/project/php/safely/modernize/modernise/@better, nobody understands/nobody knows how + code/works/this, refactor/change/clean up/touch/rewrite + old + without breaking/file/code/class/script/module/php/perl/vb6, lines/years old/old + class/file/function/module/code + nobody/dares/scared to touch/afraid to touch/without tests/untouched/monster/spaghetti
---

# Changing old code

It has earned money for years. Behind the ugly line there's often a reason: a customer, a printer, a bug in something that has long been gone. **Respect first, taste later.** Rewriting from scratch is nearly always the wrong answer: it takes three times as long, and all the old bugs were fixes.

## Before

1. What exactly is to change, and what must stay as it is? Who uses it, how would anyone notice that it's broken?
2. Get it running exactly as in production: the same version of language, database, data. Write that down as a script or a container.
3. In git? If not: put it in as it is, unchanged, as the first commit. Is what runs in production really this source? Compare.

## Pin down what it does

Not what it *should* do. **Characterisation tests**: put in real inputs, take what comes out as the expected result, mistakes included.

- Whole outputs as files that are compared (golden master): pages, invoices, exports. A hundred real cases from the logs, names made anonymous.
- What changes each time (date, random numbers, ids) is fixed or masked.
- Coverage of the places you'll touch; then break something on purpose: do the tests notice?

## Find a seam

A place where you can put something else in without changing the inside: a parameter, a subclass, a wrapper round the database, an environment variable, a proxy in front.

- **Sprout**: write the new thing as a function of its own, tested, and call it from the old in one line.
- **Wrap**: the old one stays, renamed; a new one of the same name does something before or after it.
- **Strangle**: new requests go to the new part, route by route, the old one gets smaller. Let both run side by side for a while and compare the results.

## In small steps

1. Refactoring and changing behaviour never in one commit.
2. Only moves a tool can do or that are obviously the same: rename, take a function out, move. Tests after each. Commit after each.
3. Leave the camp a bit cleaner where you are; don't clean the whole forest.
4. **Bugs you find: don't fix silently.** Somebody may rely on it. Note, ask, own commit.
5. Odd line? `git log -S`, `git blame -w -C -C`, old tickets, the people who were there. No answer: leave it, with a comment that you asked.
6. "Unused"? Not until a log line in production has been silent for a month (or a year: the annual closing).

Versions (PHP 5 to 8, Python 2 to 3): one after the other, with the tool made for it (Rector, 2to3, OpenRewrite), tests in between: ```skill migration```.

## Out

Behind a switch, a few users first, with a way back that was tried. Watch: errors, numbers, runtimes against before.

Tell the user: what was changed, what you left alone on purpose, what you found that is wrong but old, and which three places are the riskiest.
