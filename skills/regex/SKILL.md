---
name: regex
description: "Write, explain and repair regular expressions, tried on real lines, for code, grep, sed and editors. Use when text is to be searched, checked, cut or replaced by a pattern."
license: MIT
metadata:
  title: Regular expressions
  group: code
  credit: Chuck
  when: "regex/regexp/regular expression/regular expressions, pattern + match/matches/extract + text/string/lines/email addresses/phone numbers/dates"
---

# Regular expressions

A pattern is right when it has been tried on **real lines, also on those it must not hit**. So collect first: five that fit, five that nearly fit.

## Which kind?

They differ: `grep -E` (no `\d`), `grep -P` and PCRE (everything), `sed -E`, JavaScript, Python `re`, Rust and Go (no looking back, no `\1`, therefore never slow). Ask or look which one it is for before you write.

## Write

1. In words: "at the start a date, then a space, then everything up to the comma".
2. Piece by piece, trying each one. Not `.*`, but what may stand there: `[^,]*` up to the comma.
3. Anchor it: `^…$` for checking, `\b` for words. Without them `cat` is in "concatenate".
4. Name the groups: `(?P<year>\d{4})` (JS: `(?<year>…)`); `(?:…)` where nothing is taken out.
5. Long ones with `x` over several lines and a note at each.

```python
import re
R = re.compile(r"""^(?P<day>\d{4}-\d\d-\d\d) \s+ (?P<level>ERROR|WARN) \s+ (?P<text>.+)$""", re.X)
yes = ["2027-01-05  ERROR disk full"]; no = ["2027-01-05 INFO ok", "x 2027-01-05 ERROR a"]
assert all(R.match(t) for t in yes) and not any(R.match(t) for t in no)
```

The two lists go into the project as a test.

## Traps

- **Greedy**: `<.*>` takes from the first to the *last* bracket. `<[^>]*>` or `.*?`.
- **Catastrophe**: `(a+)+$`, `(\w+\s?)*`: two ways to share the same letters, and a wrong line takes minutes. Dangerous for input from strangers.
- `.` doesn't hit a line break; `$` may stand before the last one (Python: `\Z`, `fullmatch`).
- A dot in "example.com" needs `\.`. In program text use raw strings (`r"…"`), in the shell single quotes.
- `\w` and umlauts: Python yes, JavaScript only with `u` and `\p{L}`.
- Replacing: `\1` or `$1`; `sed -i` only after a run without `-i`.

## When not

HTML, JSON, CSV with quotes, nested brackets, code: take a real reader (`json`, `csv`, an HTML parser, tree-sitter). Mail addresses: something, an @, something with a dot; the rest is told by a mail that arrives. Dates: match roughly, then let a date function decide.

When you explain one: take it apart from left to right, one line for each piece, and an example of what it hits and one of what it doesn't.
