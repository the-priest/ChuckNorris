---
name: concurrency
description: Make code run at the same time safely, and find races and deadlocks in any language. Use for threads, async, locks, queues, "use all cores" and bugs that only show under load.
license: MIT
metadata:
  title: Threads, races, deadlocks
  group: code
  credit: Chuck
  hint: threads, locks, async, all cores
  when: deadlock/deadlocks/race condition/race conditions/data race/thread safe/thread safety/multithreaded/multithreading/multi threaded/mutex/parallelize/parallelise, threads/thread/processes/workers + two/same file/lock/write the same/at the same time/safely/@broken/pool, run/make + in parallel/on all cores/all cores/multiple cores/concurrently, all cores, threads/thread/goroutines/tasks/processes/workers + same + write/list/file/time/variable/at once/update/breaks
---

# At the same time

## Is it needed?

Measure first. **Waiting** (network, disk): async or a few threads. **Computing**: processes or threads on the cores (in Python processes, or numpy; Node: worker threads). Neither: leave it. A better algorithm is often worth more than eight cores. What can't be split sets the limit: 20 % serial work is at most five times faster, with any number of cores.

## Safe by design, in this order

1. **Nothing shared**: each gets its own piece, results are put together at the end (`map`/`reduce`, Rayon, `ProcessPoolExecutor`, a query per page).
2. **Hand over instead of sharing**: a queue with a limit, one owner of the state. Full means the producer waits.
3. **Shared, but unchangeable.**
4. **A lock**: next to the data it protects, held briefly, no I/O, no foreign code, no waiting inside. If the language allows, the data *lives in* the lock.
5. Atomics only for counters and flags. Lock-free structures from a library, not by hand.

"Look, then act" is the usual hole: `if not exists: create`, read balance then write. Make it one step: `INSERT … ON CONFLICT`, `UPDATE … SET n = n - 1 WHERE n > 0`, `open(…, O_EXCL)`, compare-and-swap, `SELECT … FOR UPDATE`. Between processes and machines a mutex helps nothing: the database, `flock`, or a lock with an end date **and** a rising number that the target checks.

## Rules that save nights

- Always the same order for several locks (by id). That alone excludes most deadlocks.
- Everything that waits has a limit in time and can be stopped.
- Whoever starts a thread or task waits for it and hears its error.
- As many at once as the other side can bear (semaphore, pool), not one per entry.
- `volatile` in C and C++ isn't for threads. `sleep` isn't a way to wait for something: wait for the thing itself (condition, event), in a loop.
- `async`: don't block the loop; after every `await` the world may have changed.

## Finding it

**It hangs** (deadlock): stacks of all threads at that moment: `py-spy dump --pid`, `jcmd <pid> Thread.print`, `gdb -p <pid> -batch -ex 'thread apply all bt'`, Go: SIGQUIT, Node: `--inspect`. Who holds what, who waits for what? Draw the circle. Databases: `pg_locks`, `SHOW ENGINE INNODB STATUS`.

**Sometimes wrong** (race): the tools see it even when it goes well: ThreadSanitizer, `go test -race`, `loom` or `shuttle` (Rust), `jcstress`. Then make it frequent: many threads, few items, `stress-ng` beside it, a barrier so that all start at once, small sleeps at the suspicious spot, a thousand runs. It has to fail reliably **before** you fix it, or you'll never know.

Then think it through on paper: these two lines, in any order, and switched after each. What's the worst?

## Done when

The failing test runs a thousand times clean with the detector on; there's a comment at the lock saying what it protects; the speed was measured with 1, 2, 4, 8 at once, and is really better; and it ends cleanly in the middle of work (Ctrl+C).
