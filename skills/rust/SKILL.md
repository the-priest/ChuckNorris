---
name: rust
description: "Write and repair Rust the way experienced people do: ownership, errors, borrow checker, async, clippy, speed. Use for Rust code, cargo trouble or compiler errors that go in circles."
license: MIT
metadata:
  title: Rust
  group: code
  credit: Chuck
  files: cargo.toml
  errors: error[e0
  when: rust/cargo/borrow checker/clippy/lifetime/lifetimes/tokio/rustc + @make/@broken/code/idiomatic/let me/error/slow/program/crate/async/function, borrow checker/borrowed value/moved value + fight/@broken/error/let me, rust + lifetimes/lifetime/borrow/trait/traits/struct/async/ownership/macro/unwrap/crate/clippy/tokio
---

# Rust

`cargo check --message-format=short` first, `rustc --explain E0502` for the ones you aren't sure of. **Read the compiler's whole message**: its `help:` is right most of the time, but it solves the line, not the design.

## The borrow checker says no

It nearly always points at an unclear owner. Ask: who owns this, how long, who may change it? Then, in this order:

1. Make the borrow shorter: take out what you need (`let n = self.items.len();`) before you change something. An own block.
2. Borrow fields, not all of `self`: destructure, or make the function take `&mut self.cache` instead of `&mut self`.
3. Take it out, change it, put it back: `std::mem::take`, `Option::take`, `drain(..)`.
4. Two elements of a list: `split_at_mut`, or keep **indexes** instead of references. For graphs and trees: a `Vec` and indexes, or `slotmap`.
5. `clone()` where it's small or rare is fine. In a hot loop it isn't.
6. `Rc<RefCell>` / `Arc<Mutex>` only for what is truly shared. Not to make an error go away.

Lifetimes in a struct: usually it should own its data (`String`, not `&str`). `'static` in an error from `spawn`: move owned data in.

## Good style

- Functions take `&str`, `&[T]`, `impl AsRef<Path>`; return owned.
- **Errors**: `thiserror` in libraries, `anyhow` with `.context("reading the config")` in programs. `unwrap` only in tests or with an `expect` that says why it can't fail. `?` everywhere else.
- Enums for states, newtypes for ids (`struct UserId(u64)`), `#[must_use]`, `match` without `_ =>` where a new case should be noticed.
- Iterators where they read well, a loop where they don't.
- `as` cuts numbers silently: `try_from`. Text: `&s[..n]` panics in the middle of a letter: `char_indices`, `get(..n)`.
- `unsafe` with a `// SAFETY:` that gives reasons, tested by `cargo +nightly miri test`.

## Async

Only when many things wait at once. Don't hold a `std::sync::Mutex` over an `.await`; nothing blocking in it (`spawn_blocking`); `select!` drops the other branch in the middle of its work: is it safe to cancel? "future is not Send": something like `Rc` or a guard lives across an `.await`: close it in a block before.

## Slow

Is it `--release`? Then `cargo flamegraph` or `samply`. Usual finds: allocations in the loop (`with_capacity`, `clear` and reuse), `HashMap` with the slow default hash, `collect` in between, `println!` without a lock or buffer. `lto = "thin"`, `codegen-units = 1` for the final build.

Builds slow: `cargo build --timings`, features nobody needs off, `mold` as linker, small crates.

## Done

`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, docs with a working example, the features each on their own. An `#[allow]` with its reason, or not at all. `Cargo.lock` in git; the versions as low as they really work.
