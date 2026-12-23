---
name: spreadsheets
description: Turn messy data into a clean table, honest numbers and a chart, or build a spreadsheet that does the sums. Use for CSV and Excel files, budgets, analysis and reports.
license: MIT
metadata:
  title: Data and spreadsheets
  group: work
  credit: Chuck
  when: analyze this data, analyse this data, analyze the data, clean this csv, messy data, excel file, pivot table, household budget, data analysis, make a chart, a spreadsheet, this spreadsheet, my spreadsheet, my budget, plan my budget, excel/spreadsheet/csv/xlsx/google sheets/libreoffice calc + @make/clean/clean up/formula/table/of my/merge/sort/fix/analyse/analyze/turn/into/sum/compare/list, table + expenses/of my/budget/costs/income/hours + @make/excel, formula + add/sums/sum/excel/column/cell, data/numbers + tell me/analyse/analyze/clean/clean up/evaluate/what does this/statistics, xlsx/xls/ods/column/columns/rows/excel list/excel lists/excel table/excel tables + add up/sum/total/per month/formula/merge/sort/filter/duplicates/compare/pivot/vlookup/average/one/into one/match
---

# Data and spreadsheets

## Look at it before you reckon

```read``` the file, all its sheets. Then count: rows, columns, empty cells, kinds, smallest and largest value, doubles, dates from when to when. `python3` with `csv`/`pandas`, or `sqlite3 :memory: '.import --csv file.csv t'`.

Usual traps: numbers as text, comma or point (`1.234,56`), dates the other way round (03/04), units mixed, spaces and three spellings of the same name, totals in between the rows, hidden rows, leading zeros gone (postcodes), long numbers cut off, a wrong character set (`Ã¼`).

## Clean

- The original stays as it is. Work on a copy, best with a small script that can be run again.
- One row is one thing, one column one property, one heading.
- **Don't guess.** What isn't clear is marked and asked about, not quietly put right. Write down how many rows you changed and dropped, and why.

## Reckon

- What was the question? Answer that one first.
- The middle value (median) beside the mean when a few are huge. Shares with their base: "12 of 40", not only "30 %".
- Compare like with like: same length of time, same number of days, per head.
- Check with a second way: does the sum of the parts equal the whole? Take three rows and do them by hand.
- That two things go together doesn't mean that one causes the other. Few data: say so.

## A sheet to go on working with

```write report.xlsx```: inputs in one place with a heading, **formulas** instead of finished numbers, nothing typed twice, units in the heading, a short sheet "Notes": where from, when, what was assumed. Sheets: Overview, Data, Notes. You're told what each formula comes to: look for `#REF!`, `#DIV/0!` and sums that can't be.

## Charts

Over time a line; comparing a bar, sorted, from zero; parts of a whole a few bars rather than a pie with eight slices; two numbers against each other as dots. One message per chart, and its title says it: "Sales fall since March". Never two different axes. No 3D.

## Answer

The most important in a sentence, with the number. Then two to four more things, the chart, what you cleaned, what the data can't say. The file last.
