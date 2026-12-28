---
name: data-analysis
description: "Turn a file of data into answers: load, clean, look, compare and chart with Python, honestly. Use for CSV exports, logs, measurements or survey data when the question is what is in there."
license: MIT
metadata:
  title: Analyse data
  group: code
  credit: Chuck
  files: "*.ipynb, *.parquet"
  when: "data analysis/analyze data/analyse data/analyze this data/pandas/dataframe/polars/jupyter/jupyter notebook/exploratory, analyze/analyse/evaluate/insights/trends/patterns/correlation/outliers + data/dataset/csv/measurements/export/numbers/survey results/log data/sales data, this data/the data/these numbers/these measurements + say/tell/show/mean"
---

# From data to an answer

**What is to be decided with it?** One question in a sentence, before the first line. "Look what's in there" becomes three questions that you propose.

A list to keep or hand on: ```skill spreadsheets```. Is a difference real: ```skill statistics```.

## 1. Look

```python
import pandas as pd
d = pd.read_csv("export.csv", sep=None, engine="python", dtype=str)     # everything as text at first
print(d.shape); print(d.head(3).T); print(d.isna().mean().sort_values()); print(d.nunique())
```

What is **one row**? Is there a key, is it unique (`d.duplicated("id").sum()`)? Which time does it cover, are days missing? As text first, because `00123` and `1,5` are ruined when guessed.

## 2. Clean, and write down what

- Numbers: thousands and decimal signs (`1.234,56`), units, "n/a". Dates with a named format, not guessed: is 03/04 March or April?
- Same thing written in three ways: `value_counts()` and a table for it.
- Empty isn't 0. Say what you did with it and how many rows it was.
- The original stays as it is; all steps in one script that can run again.
- After each merge: rows before and after. `validate="one_to_one"`.

## 3. Look again, as a picture

A histogram for each number that matters, the course over time, the two that should belong together. The middle (median) and the spread rather than the average: incomes, times and prices lie to one side. Look at the ten largest and smallest: mistakes or the most interesting part?

## 4. Answer

- Compare like with like: per head, per day, same month last year.
- Does it hold in each part? A trend in the whole can turn round in every group.
- Together isn't *because of*. Name two other explanations.
- Few rows: say how many, and don't make a percentage of 7.
- Try to knock down your own finding before you show it.

## 5. Say it

The answer first, one sentence, with the number and its size ("Returns fell by a third since May, from 9 % to 6 %, mostly in shoes"). Then a chart (```skill charts```), two or three supporting numbers, and **what one can't tell from this data**. The script beside it, so that next month takes a minute.

Personal data: only the columns needed, names out; nothing of it to a service on the net without asking.
