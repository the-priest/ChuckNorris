---
name: estimate
description: "Estimate time, effort, cost or quantities from little: break it down, ranges instead of one number, learn from what similar things took. Use for \"how long will this take\" and rough sums."
license: MIT
metadata:
  title: How long, how much
  group: think
  credit: Chuck
  when: "fermi/ballpark/story points/how long will it take/how long would it take/how much effort/how much work is, cost estimate/time estimate/effort estimate/rough estimate, how long/how much + will this project/would it cost to build/to build this/to develop/does it take to build, estimate + time/effort/cost/costs/for me/this project/the work/how long/how much/hours/budget"
---

# Estimating

One number is a promise. Give three: *if all goes well – probably – if it goes badly*, and say what it hangs on.

## In this order

1. **What exactly?** With tests, moving, approval, talking to people? What is "done"? Most wrong estimates are for another thing.
2. **What did similar things take?** The best source there is: old invoices, `git log`, the last move, ```search```. "The last three took 5, 9 and 6 weeks" beats every reckoning. Start there, then correct for what is different.
3. **Take it apart** into pieces under two days (or of one kind). What can't be taken apart is the risk: put a trial of two hours before it.
4. Per piece best *b*, usual *u*, worst *w*: middle `(b + 4u + w) / 6`. Sum of the middles; the spread adds up like `√(Σ((w−b)/6)²)`.
5. **What's always forgotten**: setting up, waiting for others, questions, mistakes, second round after the first look, holidays, handing over. People have 4 to 5 good hours a day.
6. Against the number from 2. Far apart: something was overlooked.

Software: what "works on my machine" is about half.

## What to say

> 3 weeks probably, 2 if the old interface does what the paper says, 5 if not. After two days with it I can say it to within half a week. Not in it: moving the old data.

Someone wants a fixed date: the probable one *with* reserve, never the good one. "Can't it be quicker?" → what can go, not the same with more hope. Don't let yourself be asked for a number in the lift: "I'll tell you tomorrow at ten".

## From nothing (Fermi)

"How many piano tuners in Chicago?" People → households → pianos → tunings a year → what one manages. Each step a rounded number with a source or a reason, reckon in powers of ten, then from a second side. Same order of size: good. Say which step is the most uncertain: that's where looking up is worth it.

Costs: hours × rate, material + 10 % waste, delivery, taxes, fees, *each year* (upkeep, subscriptions), reserve 10 to 20 % (old house: 30). Offers from three.

## Afterwards

Write down estimate and truth, side by side. After ten you know your own factor (nearly everybody: 1.5 to 2), and then your estimates are good. ```remember``` it.
