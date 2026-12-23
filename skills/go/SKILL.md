---
name: go
description: Write and repair Go that is simple, handles errors and ends its goroutines. Use for Go services, races, leaks, module trouble or making Go code idiomatic.
license: MIT
metadata:
  title: Go
  group: code
  credit: Chuck
  hint: the programming language
  files: go.mod
  errors: "go: cannot find module, warning: data race"
  when: golang/goroutine/goroutines/gofmt/go module/go mod/go.mod, go + program/code/service/project/server/test/channel/channels/struct/interface/package/error handling + leaks/@make/@broken/idiomatic/@better/race/in go, in go + write/rewrite/service/server/implement, go/golang + service/context/channel/channels/goroutine/goroutines/interface/module/modules/mod/struct/handler/test/tests/package + add/this/fix/in/my/write/error
---

# Go

Clear is better than clever. A bit of repetition beats a wrong abstraction. Look at the standard library first: `net/http` (with patterns in the mux), `log/slog`, `slices`, `maps`, `errors`, `testing` do more than most frameworks.

## Errors

- Handle or return, never both, never `_`. Return with what was tried: `fmt.Errorf("reading config %s: %w", path, err)`; no "failed to" at each level.
- `errors.Is` / `errors.As`, no comparing of texts. Own errors only where a caller decides by them.
- `panic` only for programming mistakes. `defer f.Close()` right after the check; on files that were **written** the error of `Close` counts.
- A nil pointer in an interface isn't `nil`: return `nil` literally, not `var e *MyErr; return e`.

## Goroutines

**Never start one without knowing how it ends.** Whoever starts it waits for it.

- `context.Context` as first parameter, passed on everywhere, checked in loops, `defer cancel()`.
- `errgroup.WithContext` with `SetLimit(n)` for "do these many things at once". Channels to hand over, mutex to protect; the **sender** closes.
- Leaks: `curl localhost:6060/debug/pprof/goroutine?debug=1` shows thousands standing at the same line. Mostly a send to a channel nobody reads any more: buffer of 1, or `select` with `ctx.Done()`. In tests: `goleak`.
- HTTP: `http.Client` with `Timeout` (the default waits for ever), **read the body to its end and close it**, server with `ReadHeaderTimeout`. `time.After` in a loop piles up timers in old versions.
- `go test -race ./...` always, also in CI.

## Shape

- Small packages named after what they provide; no `utils`, no `models`. `internal/` for what others shouldn't use. `cmd/x/main.go` thin.
- **Accept interfaces, return structs.** The interface stands where it is *used*, with one or two methods. None "in case".
- The zero value should be useful. Options as a struct, or functional options when they really grow.
- Pointer or value receivers: one kind per type; pointers when it changes or holds a lock (`go vet` finds copied locks).
- Slices share their memory: `append` to a part of one may write into the original: `slices.Clone` or `s[:n:n]`.
- Generics for containers and helpers, not for business rules.

## Tests

Tables with `t.Run(tc.name, …)`, `t.Helper()`, `t.TempDir()`, `t.Context()`, `httptest`. `testing/synctest` for time. Compare with `go-cmp`. Fuzz what parses. Fakes by hand instead of mocks by a tool.

## Modules

`go mod tidy`, `go mod why -m X`, `go get X@v1.2.3`. "ambiguous import": an old and a new path of the same thing. Private ones: `GOPRIVATE`. Several modules beside each other: `go.work`, not in git.

Slow: `go test -bench . -benchmem`, `pprof`; allocations first (`-gcflags=-m`), `strings.Builder`, `make([]T, 0, n)`.

Done: `gofmt -l .` empty, `go vet`, `staticcheck` or `golangci-lint`, `go test -race ./...`, `govulncheck ./...`.
