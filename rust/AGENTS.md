# Rust rules

Adapted from the core rules of cliento
(https://github.com/sgrumo/cliento/blob/main/core/AGENTS.md), without the parts about its own
crates, vendored code, async and mail.

## Principles

- The format is defined in `../SPEC.md`. A change in behaviour changes the specification, the
  shared tests in `../tests/` and this crate together.
- Write efficient code: pick the right algorithm and data structure first, avoid needless
  allocations and copies.
- Write only the code the task needs. No speculative abstractions, no dead code.
- When a small, well-maintained crate removes a lot of code, use it. Ask before adding a large one.
- Prefer clarity over cleverness.

## Style

- `rustfmt` formats everything. Line length 100, four spaces.
- Imports are grouped: standard library, external crates, then this crate. No wildcard imports,
  except `use super::*` in test modules.
- No emoji in code, comments or output.
- The reader knows TypeScript well. Add a short comment when Rust behaves in a way a TypeScript
  developer would not expect. Skip comments that repeat what the code says.

## Documentation

- Every public item has a doc comment: what it does, what it returns, and an `# Errors` section
  when it returns `Result`.
- Add an `# Examples` section when the call shape is not obvious.

## Types and errors

- Use newtypes for values with meaning, not bare `String` or numbers.
- Use `Option<T>`, never sentinel values.
- Define errors with `thiserror`, and propagate them with `?`.
- Never call `.unwrap()` outside tests. Use `.expect("why this cannot fail")` only for real
  invariants.
- Match enums exhaustively. Avoid `_` arms on enums this crate owns.

## Functions and types

- One responsibility per function and per type. At most five parameters.
- Borrow (`&T`, `&str`) unless the function needs ownership.
- Return early instead of nesting.
- Keep struct fields out of the public API. Expose accessors.
- No `unsafe`.

## Tests

- Every new function and type gets unit tests in a `#[cfg(test)] mod tests` block next to it.
- Follow Arrange, Act, Assert.
- Behaviour that every implementation must share is tested in `../tests/canonical.yaml` (parsing),
  `../tests/progression.yaml` (next loads), `../tests/total-load.yaml` (total loads) and
  `../tests/trends.yaml` (trends).

## Lints

Lints live in `Cargo.toml`, for all crates of the workspace, and in `clippy.toml`. Every warning
blocks. Fix the cause of a lint. When an exception is truly needed, use
`#[expect(lint, reason = "...")]` on the smallest item.

## Before handing back

All of these must pass. `task ci` runs them, with the same options as GitHub, and then the tests of
the web app in `../web`, which uses this crate through `wasm`:

```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
```
