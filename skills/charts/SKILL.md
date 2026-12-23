---
name: charts
description: "Turn numbers into a chart that's understood at a glance and doesn't mislead: right kind, clear title, few colours. Use for graphs in reports, slides, websites or from a CSV."
license: MIT
metadata:
  title: Charts
  group: write
  credit: Chuck
  hint: the right graph, honestly drawn
  when: chart/graph/diagram/bar chart/line chart/pie chart/plot/histogram/infographic/data visualization/data visualisation/dashboard of + @make/of/from/show/these numbers/csv/data/nice/numbers/sales/excel/better, show + as a chart/as a diagram/as a graph/as a nice diagram/visually, visualize/visualise + data/numbers/this/results
---

# Charts

## What should one see?

One sentence, **before** you choose: "Sales have doubled since May, but only online." That becomes the title. No such sentence? Then look into the data first (```skill spreadsheets```), or it's better as a table. Two numbers are a sentence, not a chart.

| It's about | Take |
|---|---|
| Comparing amounts | bars, lying when names are long, **sorted by size** |
| Over time | line (many points), columns (few) |
| Parts of a whole | one stacked bar; a pie with at most 3 or 4 slices |
| Two things together | dots |
| How it's spread | histogram, box, dots; never only the average |
| Before and after | lines between two points |
| Places | a map only if the place matters; else bars |

Many lines like spaghetti: a small chart for each, same axes. Two axes with different units: never; two charts below each other.

## Honest

- **Bars start at zero.** Lines may start elsewhere, but it has to be visible.
- Equal gaps in time are equal gaps on paper. Missing months are a hole, not zero.
- Not only the piece that fits. Per head, per day, adjusted for inflation where that is the fair comparison.
- Uncertainty, small numbers, estimates: show or say it. Source and date below.

## Beautiful

- Away with it: frame, 3D, shadows, background, thick grid, too many ticks, legend where a label at the line will do.
- **Grey for everything, one colour for what matters.** Several series: at most five, distinguishable also for the colour-blind (blue and orange, not red and green), always the same colour for the same thing.
- Numbers right at the bars, then the axis can go. Rounded: `1.2 M`, not `1,214,883.00`. Units in the title or at the axis.
- Text readable without turning the head. Notes at the place where something happened: "price rise".

## Make it

- **In a document**: a line `chart: bar | Title` above the table in .docx, .pptx, .pdf; in .xlsx `chart: line | Title | A1:C9`. Then it's a real chart that can be changed later. The first choice.
- As a picture or something special: matplotlib (`figsize`, `dpi=200`, spines off, `constrained_layout`), as SVG for web and print.
- On a page, to click on: Chart.js, ECharts, Observable Plot; with a table below it for those who can't see it.

## Look at it

```look``` at the result, at the size it will have: does something overlap, is a label cut off, a legend over the data? Then as a stranger: what do I see first? Is it the sentence from the top? Read three values off and compare with the data.

Give the chart, the sentence, and the numbers as a file. If the data doesn't show what they hoped, say so.
