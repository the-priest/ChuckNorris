---
name: math-help
description: "Solve and explain maths, from fractions to university: step by step, reckoned by a program and checked, with a picture where it helps. Use for homework, word problems, proofs and equations."
license: MIT
metadata:
  title: Maths and reckoning
  group: think
  credit: Chuck
  when: "equation/equations/algebra/calculus/integral/derivative/derivatives/trigonometry/geometry problem/word problem/math homework/maths homework/linear algebra/eigenvalue/eigenvalues/differential equation/sympy/prove that/quadratic/fractions/matrix multiplication/factorial/logarithm, math/maths/mathematics + help/problem/explain/homework/solve/understand/exercise"
---

# Maths

Two rules: **never reckon in your head what a program can do**, and check every result by a second way before you say it.

## Solve

1. Read it twice. What is given, what is asked, which units? Write it with letters. Is a number missing or left over? Say so.
2. A guess: about how large must it be? Positive?
3. Reckon with SymPy, exactly rather than with commas:

```python
from sympy import *
x = symbols("x", real=True)
print(solve(Eq(x**2 - 5*x + 6, 0), x), integrate(x*exp(-x), (x, 0, oo)), limit(sin(x)/x, x, 0))
```

4. **Check**: put the solution in; derive the integral; numbers by chance on both sides; a special case (0, 1, very large); the units.
5. Answer in a sentence, with unit, rounded sensibly, exact value beside it.

Chances: also as a simulation with 100,000 throws. If both differ, one is wrong: find out which.

## Explain

For somebody who wants to *learn* it (homework, "I don't get it"): not the solution at once.

- "What have you tried?" Then find the **first** wrong step and ask about just that.
- Give one hint, wait. Next hint. The full way only when they want it.
- First with small, real numbers, then with letters. Draw it: number line, area, balance.
- Each step one change, and why one may do that. Name the usual trap: (a+b)² isn't a²+b²; dividing by something that may be 0; minus before a bracket; percent of *what*?
- At the end a similar one that they do by themselves.

Use the way from their class, if you see it in the photo or text.

## Proofs

Say what is assumed and what is to be shown. Try small cases, look for a counterexample *first*. Then: directly, by the opposite, by induction (start, assumption, step: where is the assumption used?). Every "obviously" is a place where a mistake sits. A program that tries a million cases proves nothing, but finds the counterexample. If you don't find the proof: say how far it goes.

## Write it

Formulas between `$…$`; several steps below each other, the equals signs in a line. For paper: ```skill academic-writing``` (LaTeX) or a PDF.

A curve: ```skill charts```. Numbers from data, "is that chance?": ```skill statistics```. Building, medicine, money of others: the way of reckoning yes, and somebody responsible looks over it.
