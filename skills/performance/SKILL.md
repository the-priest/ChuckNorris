---
name: performance
description: Make a slow program, page, query or build fast by measuring first. Use when software takes too long, eats memory or can't handle the load.
license: MIT
metadata:
  title: Performance
  group: code
  credit: Addy Osmani (performance-optimization)
  hint: makes slow code fast
  when: make it faster, slow query, slow website, slow page, page speed, core web vitals, optimize performance, uses too much memory, page is too slow, query is too slow, app is too slow, api is too slow, lighthouse score, query/page/site/website/program/app/loop/script/code/function/build/api/endpoint + takes 10 seconds/seconds/loads forever/speed it up/speed up/make it faster/too slow/so slow/is slow/faster/bottleneck/eats/gb of ram/memory usage/uses too much memory/optimize/optimise/profile, speed it up, bottleneck, homepage/page/site/website/app/query/endpoint/function/loop/script/build/startup + takes + seconds/minutes/ms/too long/forever/so long, dashboard/list/table/app/page/site/import/export/search + really slow/very slow/got slow/slow with/crawls/laggy + rows/users/items/records/requests/since
---

# Performance

Measure, find the one thing that takes the time, fix that, measure again. Speed-ups by feeling mostly make code worse and nothing faster.

## 1. A number and a goal

What is slow, for whom, with how much data, and how fast must it be? Make one command that measures it (`hyperfine`, a script with a timer, `curl -w '%{time_total}\n' -o /dev/null -s`, `EXPLAIN ANALYZE`). Run it several times, take the middle one, write it down. Use data of real size: with ten rows everything is fast.

## 2. Where does the time go?

Waiting or working? `time` shows it: real much longer than user + sys means waiting (network, disk, locks, a database).

| It is | Look with |
|---|---|
| Python | `py-spy record -o p.svg -- python x.py`, `cProfile`, `tracemalloc` |
| Node | `node --cpu-prof`, `--heap-prof`, clinic |
| Rust, C, C++ | `perf record -g`, `samply`, `heaptrack` |
| Go | `pprof` |
| JVM | `async-profiler`, JFR |
| Database | `EXPLAIN (ANALYZE, BUFFERS)`, the slow query log |
| Page | ```browse``` with the performance entries, Lighthouse, the network list |
| Build | `cargo build --timings`, `--profile` of the bundler |

## 3. The usual ones

- **One query per row (N+1)**: count the queries of one request. One with a join or `IN (…)`.
- **No index** on what is filtered, joined or sorted by; an index that a function around the column makes useless; `SELECT *` with big columns; `OFFSET 100000` (go on from the last id instead).
- **One after the other** what could happen at the same time.
- **The same work again**: cache it. Say how it gets stale and what clears it, or don't cache.
- **Everything at once** in memory: stream it, page it.
- **A loop in a loop**: a map or set.
- **Pages**: big images (right size, AVIF/WebP), too much JavaScript, fonts and scripts that block, things that jump. Goals: LCP under 2.5 s, INP under 200 ms, CLS under 0.1.
- **Memory that only grows**: listeners and timers never removed, caches without a limit, a list that everything is added to.

## 4. One change, one measurement

Change one thing. Measure with the same command. Keep it only if the gain is clearly bigger than the noise, otherwise take it back out. Run the tests: fast and wrong is wrong.

## 5. Tell and guard

A small table: before, after, what did it. Name what you tried and took out, too. If it matters, leave a guard: a benchmark, a limit on bundle size, a test that counts the queries.
