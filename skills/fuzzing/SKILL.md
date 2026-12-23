---
name: fuzzing
description: "Let the machine find the inputs nobody thought of: fuzzing, property-based tests, comparing two versions. Use for parsers, formats, calculations and anything that eats strangers' data."
license: MIT
metadata:
  title: Fuzz and property tests
  group: code
  credit: Chuck
  hint: random inputs that break things
  when: fuzz/fuzzing/fuzzer/property based/property test/property tests/hypothesis tests/proptest/quickcheck, random input/random inputs/random data/garbage input + breaks/throw/test/see if it/crash, random/garbage/malformed/weird/crazy/strange + input/inputs/data/garbage/files/strings + parser/decoder/api/function/breaks/crashes/throw/until it/holds, inputs/input + that crash/crash this/crashes this/break this/that breaks/that break + parser/find/function/decoder
---

# Fuzzing and property tests

Examples check what you thought of. Here you say **what must always hold**, and the machine looks for a counter-example.

## What must always hold?

- **There and back**: `decode(encode(x)) == x`; parse, print, parse again: the same.
- **Never crashes**, never hangs, never eats all memory, whatever comes in: an error is fine, a crash isn't.
- **Twice is like once**: format, normalise, sort, clean up.
- **An easy, slow version says the same** as the fast one; the old one the same as the new one; another library the same.
- **Something is kept**: sorting keeps all elements; a transfer keeps the sum; the total is the sum of its lines.
- **More in, never less out**; order doesn't matter; adding zero changes nothing.
- **A series of actions** against a simple model: random `put, get, delete`, compared with a plain dictionary. It finds what nobody finds by hand.

No property comes to mind? Start with "never crashes" and "there and back".

## Tools

- Property tests: Hypothesis (Python), fast-check (JS/TS), proptest or quickcheck (Rust), `testing/quick`, `rapid` (Go), jqwik (Java). They shrink the find to its smallest form by themselves.
- Fuzzers, guided by coverage: `go test -fuzz=FuzzX`, `cargo fuzz run x`, Atheris (Python), Jazzer (Java, JS), libFuzzer or AFL++ (C, C++).

```python
from hypothesis import given, settings, strategies as st
@settings(max_examples=2000)
@given(st.lists(st.text() | st.integers() | st.none()))
def test_round_trip(x): assert loads(dumps(x)) == x
```

## Do it well

- **Build with sanitizers and assertions** (`-fsanitize=address,undefined`, debug assertions on). Without them many mistakes stay silent.
- Good seeds: real files, one for each kind, small. A dictionary of the format's words (`"<!--"`, `\u`, `NaN`).
- Produce *structured* input when random bytes don't get past the first check (Arbitrary, a grammar); switch off checksums while fuzzing.
- No network, no clock, no random source of its own; the same input gives the same result. Quick: thousands per second.
- Limits for time (`-timeout=5`) and memory (`-rss_limit_mb=2048`): endless loops and giant allocations are finds, too. A length field in the input that is believed is the classic.
- Print the seed, so that it can be repeated.
- Does it still find new paths? Look at the coverage: which code did it never see, why?

Always in there: empty, one, very many; 0, -1, biggest number and one more; NaN, -0.0; `"\0"`, broken UTF-8, combined accents, right-to-left, emoji; Feb 29, summer time, year 0 and 10000; nested 10,000 deep; line ends CRLF; paths with `..`.

## A find

1. Shrink it, keep it as an ordinary test with a name, **before** you fix it.
2. Is the program wrong or the property? Think, don't just loosen the test.
3. Fix it at the root, look for relatives of the mistake.
4. Go on until an hour finds nothing. In CI: the old finds on every push, a few minutes of searching at night.

Say how long it ran, how many inputs, what it found, what it never reached. "Nothing found" isn't "nothing there".
