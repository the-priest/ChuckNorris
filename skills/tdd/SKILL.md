---
name: tdd
description: Build a feature or fix a bug test first, one small slice at a time. Use when the user wants tests written first or asks for red-green-refactor.
license: MIT
metadata:
  title: Test first (TDD)
  group: code
  credit: Matt Pocock (tdd) and Jesse Vincent (test-driven-development)
  when: tdd, test first, tests first, red green refactor, write tests for, unit tests for, improve test coverage, raise test coverage, write tests/unit tests/more tests/need tests/tests for, have no tests/no tests at all/without tests, coverage + raise/increase/improve/module/test, test + driven, zero tests/no tests/without a single test/untested/not a single test/hardly any tests
---

# Test first

A test written after the code shows what the code does. A test written before it shows what it should do, and you have seen it fail, so you know it can.

## Before the first test

Say where you will test: the public way in that callers use (a function, an endpoint, a command, a page). Prefer the outermost one that is still fast and gives the same answer each time. Look at how this project tests already (runner, names, folders, helpers) and do it that way.

List the behaviours that matter, the most important first. Not every combination: the main path, the edges that people hit, the mistakes that would cost something.

## The loop: one behaviour at a time

1. **Red.** Write one test for one behaviour. Run it. It must fail, and for the reason you expect: "not there yet", not a typo. A test that passes at once tests nothing new: change it or drop it.
2. **Green.** Write the least code that makes it pass. Nothing for later.
3. Run all the tests of this part, not only the new one.
4. Next behaviour. What you learned decides which one.

Don't write all tests first and then all code: tests written in bulk test what you imagined, not what you found out.

**Tidy up** only when everything is green: names, doubled code, a function that does two things. Run the tests after each step. Behaviour stays the same.

## What a good test is

- It reads like a sentence about the thing: `an expired coupon is refused`.
- It checks what a caller can see, never private functions or how often something was called. It survives a rewrite of the insides.
- Its expected value comes from somewhere else than the code: a hand-worked example, the spec. `expect(add(a, b)).toBe(a + b)` repeats the code and proves nothing.
- It fakes only what is outside: network, clock, chance, payment. Your own modules run for real.
- One reason to fail, and a failure message that says what's wrong.

## A bug

First the test that shows the bug, failing. Then the fix. Then take the fix out for a moment to see the test go red again, and put it back.

## Never

- Change a test so that wrong code passes. If the test is wrong, say so and why.
- Skip, comment out or loosen a test to get to green.
- Say it works without having run it. Quote the last line of the run: how many passed, how many failed.
