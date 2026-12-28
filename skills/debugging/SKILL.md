---
name: debugging
description: Find the cause of a hard bug, a failing or flaky test or a slowdown, then fix it for good. Use when something in code is broken, throws, fails sometimes or got slow.
license: MIT
metadata:
  title: Debugging
  group: code
  credit: Matt Pocock (diagnosing-bugs) and Jesse Vincent (systematic-debugging)
  when: debug this, flaky test, heisenbug, stack trace, works on my machine, fails sometimes, only fails sometimes, track down this bug, find the bug, hard bug, find the memory leak, find the race condition, the segfault, a segfault, bug/bugs + fix/find/login/there/theres/weird/strange/track/somewhere/cause/debug/why, sometimes returns/sometimes fails/fails sometimes/wrong result/sometimes wrong/random failures, tests pass here/tests pass locally/pass locally/pass here + fail/fails, null pointer/exception/traceback/segfault/panic/stack trace + why/dont know/get/fix/find/debug/from, why/find out why/figure out why + app crashes/program crashes/code crashes/it crashes/crashes when/test fails/tests fail, dont know why + fails/error/exception/crashes, only happens + sometimes/in production/on the server, debug + it/app/function/script/code/program/test, fails/failing/breaks/broken/errors/crashes + only on/only in/on github/randomly/in ci/on the server/now and then/on windows/intermittently + test/tests/build/app/it/this/program, index out of range/stack overflow/key error/type error/typeerror/valueerror/keyerror/indexerror/out of bounds/undefined is not/cannot read properties/assertion failed + get/error/why/only/when/with/fix/in
---

# Debugging

No fix before the cause is known. A fix that is a guess hides the bug and makes the next one harder to find.

## 1. Make it fail on demand

This is most of the work. You need one command that goes red on *this* bug, and green when it's gone:

1. a failing test at whatever level reaches it, or else
2. a request with `curl`, a call of the program with a fixed input, a small script that calls the one function,
3. ```browse``` steps for something on a page, ```try start <command>``` for a game or a program with a window (```try again``` does the same inputs once more),
4. a recorded request, log or file played back,
5. the old version against the new one with the same input; `git bisect run <command>` when it used to work,
6. a loop with random input, for "sometimes wrong".

Read the whole error first, all of the stack trace: the answer is often in it. Then make the command:
- **right**: it checks the symptom the user described, not one that happens to be near it,
- **sure**: the same verdict each time (fix the clock, the random seed, the order; for a race, run it 100 times, add load, narrow the window until it fails often),
- **quick**: seconds. Skip set-up that has nothing to do with it.

Can't make one? Say so, say what you tried, and ask for what is missing (their log, their file, access). Don't go on by guessing.

## 2. Make it small

Take away input, config, steps and callers one at a time, running the command after each. Stop when everything left is needed for it to fail.

## 3. What could it be

- What changed: `git log -p` of the files involved, new versions of dependencies, config, the machine.
- Follow the wrong value back: where was it last right? Who handed it on? Go up until you're at its source.
- With several parts (page, server, database, queue), log what goes in and comes out at each border, run once, and see between which two it goes wrong.
- Find code like it in this project that works, and list every difference.

Write down 3 to 5 causes, the likeliest first, each with what would prove it wrong: "if it's X, then changing Y makes it go away".

## 4. Test them, one change at a time

The cheapest test that tells two causes apart comes first. A debugger or one well-placed log beats ten. Mark every line you add for this (`DEBUG-7f3`), so one grep finds them all again. For slowness measure instead: a profiler, a query plan, a timer around the halves.

Three fixes that didn't help mean that you're wrong about how it works, not unlucky. Go back to step 1, or say that the design is the problem and what you would change.

## 5. Fix it where it starts

1. Turn the small case into a test. See it fail.
2. Fix the source, not the place where it shows. One change, nothing "while I'm here".
3. See the test pass, then your command from step 1 on the case they had, then all the tests.
4. Look for the same mistake elsewhere: grep for the pattern.
5. Take out every DEBUG line and everything you made only for this.

Tell the user the cause in one sentence, how you know it, and what changed.
