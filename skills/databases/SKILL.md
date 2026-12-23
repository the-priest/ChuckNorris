---
name: databases
description: Design tables, write correct and fast SQL, add indexes, and change a live database without an accident. Use for PostgreSQL, MySQL, SQLite, schemas, queries and migrations of data.
license: MIT
metadata:
  title: Databases and SQL
  group: code
  credit: Chuck
  hint: SQL, tables, indexes, migrations
  files: "*.sql, schema.prisma, migrations/*"
  errors: deadlock detected, too many connections, database is locked
  when: sql/query/queries/postgres/postgresql/mysql/mariadb/sqlite/database/db/schema/mongodb/redis + write/@make/index/fast/top/join/too many connections/normalize/for a/gives me/@broken/connections/migrate/migration/locked/backup/orm, sql query, foreign key, table/tables + rows/sql/index/locked/normalize/migration/partition/orm/postgres/mysql, add an index, table scan/full table scan/seq scan/query plan/execution plan/explain analyze/slow query log, tables/database/schema + design/model + for a/for my/for our/for the/app
---

# Databases

## Tables

- One fact in one place. A list in a column ("tags: a,b,c") is a second table. Doubling something for speed comes later, on purpose, with a number that proves it.
- **Let the database keep the rules**: `NOT NULL` as the normal case, foreign keys, `UNIQUE`, `CHECK (price >= 0)`. The program has bugs; what the table forbids can't happen.
- Types: money as `numeric` or whole cents, never float. Times as `timestamptz` (UTC). Keys `bigint` identity or UUIDv7. Text as `text`. JSON only for what is really open.
- Ask what will be asked of it: "all orders of a customer in March" decides indexes and keys.
- What happens on delete: `RESTRICT`, `CASCADE`, or only marked? Decide per relation.

## Queries

Build them in steps and count after each: joins that multiply rows are the most common mistake (`SUM` too high? aggregate **before** joining). `NULL` isn't equal to anything: `NOT IN (…NULL…)` gives nothing, use `NOT EXISTS`. A condition on the right table in `WHERE` turns a `LEFT JOIN` into an inner one: it belongs in `ON`. "The newest per customer": `DISTINCT ON` or `row_number() OVER (PARTITION BY …)`. Months: half-open (`>= '2026-03-01' AND < '2026-04-01'`), never `BETWEEN` with times.

Check the result against something you know: one customer by hand, the total from the bookkeeping.

**Values are always parameters** (`$1`, `?`), never put into the text. Names of columns from outside: only from a fixed list.

## Slow

`EXPLAIN (ANALYZE, BUFFERS)` on real amounts of data. Look for: sequential scan with few rows kept, estimated and real rows far apart (`ANALYZE`), loops × thousands. Then:

1. An index for *this* query: equality columns first, then range or sort. Partial (`WHERE deleted_at IS NULL`) and covering (`INCLUDE`) ones are often the best.
2. No function around the column (`lower(email) = …` needs an index on `lower(email)`; `date(x) = …` becomes a range).
3. A hundred small queries in a loop (N+1): one with a join or `= ANY($1)`.
4. `OFFSET 100000`: go on from the last key instead.

Every index slows down writing. `pg_stat_user_indexes` shows those nobody uses.

## Changing a live one

**Backup first, and tried.** Then ```sql``` with `BEGIN; UPDATE …; SELECT …; ` look, `COMMIT` or `ROLLBACK`. An `UPDATE` or `DELETE` begins as `SELECT count(*)` with the same `WHERE`.

Without standing still: add the column empty › program writes both › fill in portions of 5000 › switch reading over › only much later remove the old one. `CREATE INDEX CONCURRENTLY`; `SET lock_timeout = '3s'` before every `ALTER`; constraints `NOT VALID`, then `VALIDATE`. In MySQL look whether it's `ALGORITHM=INSTANT`.

"Too many connections": a pool (PgBouncer), not a higher limit. SQLite: `PRAGMA journal_mode=WAL; busy_timeout=5000; foreign_keys=ON`.
