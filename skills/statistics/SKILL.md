---
name: statistics
description: "Judge numbers: is a difference real or chance, how many are needed, which test, A/B tests, and what headlines leave out. Use for experiments, surveys and claims with percentages."
license: MIT
metadata:
  title: Is that a real difference?
  group: think
  credit: Chuck
  when: "statistics/statistical/p-value/p value/statistically significant/significance/confidence interval/t-test/chi-square/chi square/anova/linear regression/regression analysis/standard deviation/sample size/ab test/ab testing/split test/bayesian/hypothesis test, is + this difference/the difference + real/chance/random, significant + difference/result/test/data"
---

# Is it real?

A number alone says nothing. Always three questions: **how large, how sure, how was it measured?** The third is the most important, and no formula answers it.

## How was it measured?

- Who isn't in it (only those who answered, only those who stayed)?
- By chance divided into groups, or did they choose themselves? Without that it's a connection, not a cause.
- Was one thing measured, or twenty and the best one told? Of twenty tests one is "significant" by chance.
- Was it stopped when it looked good?

## Which way

| | |
|---|---|
| Two groups, a number (time, weight) | difference of the means with interval; Welch's t-test; crooked data: Mann-Whitney or bootstrap |
| The same people before and after | paired |
| Shares (clicks, yes/no) | two proportions; small numbers: Fisher |
| Several groups | ANOVA, then pairs with correction |
| Two numbers together | **look at the picture**, then Spearman or a regression |
| Counts in a table | chi-square |

Always works, and can be explained:

```python
import numpy as np
r = np.random.default_rng(1)
d = [r.choice(b, len(b)).mean() - r.choice(a, len(a)).mean() for _ in range(10_000)]
print(np.mean(b) - np.mean(a), np.percentile(d, [2.5, 97.5]))      # difference and its interval
```

## Say it

"Version B sold 0.8 points more (95 % interval 0.1 to 1.5; 4,200 visitors each). Probably better, but how much is open." Not "p = 0.03, so it's proven". Is 0 in the interval: "we can't tell", **not** "no difference".

Is it large enough to matter? With a million rows everything is significant.

## A/B test

Before: *one* number that counts, the smallest difference that would be worth it, from that the size. For a share p and a difference d per group about `16 · p(1−p) / d²` (5 % → 6 %: about 7,600). Full weeks, end fixed, don't peek. Do the groups have the sizes they should? If not, something is broken.

## In headlines

- "Doubles the risk": from 1 to 2 in 10,000. Always say **both** numbers.
- Mean against median (incomes). Percent against percentage points. Axis that doesn't begin at 0.
- Rare illness, good test: of 10,000 with 10 ill and a 99 % test about 110 are positive, only 10 of them truly. Reckon in **people**, not in percent.
- Extreme values are followed by more ordinary ones, also without treatment.

Charts: ```skill charts```. Checking a claim: ```skill fact-check```. For medicine and approvals a statistician plans it, *beforehand*.
