---
name: sql
description: "Write, explain and speed up SQL queries: joins, groups, windows, dates and why a query is slow or returns wrong numbers. Use for questions to a database, reports and slow queries."
license: MIT
metadata:
  title: SQL queries
  group: code
  credit: Chuck
  files: "*.sql"
  when: "sql query/sql queries/sql statement/window function/left join/inner join/group by/subquery/explain analyze, query + slow/sql/postgres/mysql/sqlite/database/table/tables/join/wrong numbers/duplicates, write/fix/optimize/explain/help me with + sql/a query, sql + question/homework/report/count/sum/select, sql + join/rows/returns/duplicates/statement/count/slow"
---

# SQL

Structure, migrations and which database: ```skill databases```. This is about asking.

## Look before you ask

The tables themselves (`\d name`, `.schema`, `DESCRIBE`), three rows of each, how many rows, which column is unique, where NULL stands. A query against guessed names is worth nothing.

**Only read, until something else was asked for.** Before `UPDATE`/`DELETE`: the same condition as a `SELECT COUNT(*)` first, then in a transaction, with a backup.

## Write

1. One sentence: "for each customer the sum of the last 90 days". *For each* is the `GROUP BY`; decide what one row of the result is.
2. In steps with `WITH`, one after the other, each looked at by itself.
3. Name columns, never `*` in what stays. Dates as `>= '2027-01-01' AND < '2027-02-01'`, never `BETWEEN` with times.

```sql
WITH paid AS (
  SELECT customer_id, date_trunc('month', paid_at) AS month, SUM(amount) AS total
  FROM invoices WHERE paid_at >= '2027-01-01' GROUP BY 1, 2
)
SELECT c.name, p.month, p.total,
       p.total - LAG(p.total) OVER (PARTITION BY c.id ORDER BY p.month) AS change
FROM paid p JOIN customers c ON c.id = p.customer_id
ORDER BY c.name, p.month;
```

Window functions: the newest of each (`ROW_NUMBER() … = 1`), running sum, share of all, comparison with the row before.

## Wrong numbers

- **Too much**: a join to several rows multiplies. `COUNT(*)` before and after the join. Sum first, join afterwards; `DISTINCT` only hides it.
- **Too little**: `JOIN` instead of `LEFT JOIN`, or a condition on the right table in `WHERE` (belongs into `ON`).
- NULL: `NOT IN (…, NULL)` returns nothing at all: use `NOT EXISTS`. `AVG` leaves NULL out, `COUNT(col)` too. `x <> 'a'` doesn't bring the empty ones.
- Money as `NUMERIC`, never as float. Whole numbers divided give whole numbers: `1.0 * a / b`.
- Time zones: which day is 23:30 UTC?

Check one row by hand, and the sum over everything against another way.

## Slow

`EXPLAIN (ANALYZE, BUFFERS)` (Postgres; executes it!), `EXPLAIN QUERY PLAN` (SQLite). Read from the inside: where does it read many rows and throw most away?

- An index on what is filtered and joined; the one with `=` first, then the range. A function around the column (`lower(x)`, `date(x)`) uses no index: turn it round, or an index on the expression.
- Many small queries in a loop of the program: one with a join.
- `OFFSET 100000`: go on from the last value instead.
- Statistics old: `ANALYZE`.

From a program: values always as parameters, never put together as text.
